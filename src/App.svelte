<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import FontPreview from './FontPreview.svelte';

  type Entry = {id:string;group:string;category:string;source:string;source_hash:string};
  type Saved = {source_hash:string;text:string;status:'translated'|'review'|'unchanged'};
  type Project = {schema_version:number;language:string;translations:Record<string,Saved>;last_entry:string|null;snapshot?:unknown};
  type Filter = 'pending'|'translated'|'review'|'unchanged'|'stale'|'all'|'untranslated';
  let tab: 'editor'|'fonts' = $state('editor');
  let entries: Entry[] = $state([]);
  let project: Project = $state({schema_version:1,language:'ru',translations:{},last_entry:null});
  let projectPath = $state('');
  let sourcePath = $state('');
  let group = $state('all');
  let filter:Filter = $state('pending');
  let query = $state('');
  let selected = $state('');
  let draft = $state('');
  let page = $state(0);
  let busy = $state('');
  let error = $state('');
  let notice = $state('');
  let dirty = $state(false);
  const pageSize = 100;
  const labels:Record<string,string> = {untranslated:'Не переведено',translated:'Переведено',review:'На проверке',unchanged:'Без перевода',stale:'Устарело',pending:'Требуют работы',all:'Все'};
  function status(e:Entry) {
    const t = project.translations[e.id];
    if (!t) return 'untranslated';
    if (t.source_hash !== e.source_hash) return 'stale';
    return t.status;
  }
  let stats = $derived.by(() => {
    const s = {untranslated:0,translated:0,review:0,unchanged:0,stale:0};
    for (const e of entries) s[status(e)]++;
    return s;
  });
  let categories = $derived.by(() => {
    const map = new Map<string,{name:string;total:number;pending:number}>();
    for (const e of entries) {
      let c = map.get(e.group) ?? {name:e.category,total:0,pending:0};
      c.total++;
      if (!['translated','unchanged'].includes(status(e))) c.pending++;
      map.set(e.group,c);
    }
    return [...map.entries()];
  });
  let filtered = $derived(entries.filter(e => {
    const s = status(e), q = query.trim().toLowerCase();
    return (group==='all'||e.group===group) &&
      (filter==='all'||filter===s||(filter==='pending'&&!['translated','unchanged'].includes(s))) &&
      (!q||e.source.toLowerCase().includes(q)||(project.translations[e.id]?.text??'').toLowerCase().includes(q));
  }));
  let active = $derived(entries.find(e=>e.id===selected));
  let orphaned = $derived.by(() => {
    if (!entries.length) return 0;
    const ids = new Set(entries.map(e=>e.id));
    return Object.keys(project.translations).filter(id=>!ids.has(id)).length;
  });
  let percent = $derived(entries.length ? (stats.translated+stats.unchanged)*100/entries.length : 0);
  function canLeave() { return !dirty || confirm('Несохранённый текст редактора будет потерян. Продолжить?'); }
  function choose(e:Entry, restoring=false) {
    if ((!restoring && busy) || !canLeave()) return;
    selected=e.id; draft=project.translations[e.id]?.text??''; dirty=false; error='';
  }
  function restore() {
    const e=entries.find(e=>e.id===project.last_entry);
    if(e) { filter='all';group='all';query='';page=Math.floor(entries.indexOf(e)/pageSize);choose(e,true); }
    else { selected='';draft='';dirty=false; }
  }
  async function task(label:string, action:()=>Promise<void>) {
    busy=label;error='';notice='';
    try { await action(); } catch(e) { error=String(e); } finally {busy='';}
  }
  async function selectFolder(path:string) {
    entries=await invoke<Entry[]>('import_game',{path});
    sourcePath=path;page=0;group='all';filter='pending';query='';dirty=false;
    await persist(project);
    restore();
    notice='Загружено '+entries.length.toLocaleString('ru-RU')+' записей';
  }
  async function importGame() {
    if(!canLeave())return;
    await task('Чтение словаря',async()=>{
      const path=await open({directory:true,multiple:false,title:'Выберите папку игры Nova',defaultPath:sourcePath||undefined});
      if(typeof path!=='string')return;
      await selectFolder(path);
    });
  }
  async function loadProject() {
    if(!canLeave())return;
    if(Object.keys(project.translations).length && !confirm('Импорт заменит локальный проект. Резервная копия сохранится. Продолжить?'))return;
    await task('Открытие проекта',async()=>{
      const path=await open({multiple:false,filters:[{name:'JSON',extensions:['json']}]});
      if(typeof path!=='string')return;
      project=await invoke<Project>('load_project',{path});dirty=false;restore();
      notice='Проект открыт';
    });
  }
  async function persist(next:Project) {
    project=await invoke<Project>('save_project',{project:next});
    dirty=false;return true;
  }
  async function exportProject() {
    await task('Экспорт проекта',async()=>{
      const path=await save({defaultPath:'project.ru.json',filters:[{name:'JSON',extensions:['json']}]});
      if(path){await invoke('export_project',{path,project});notice='Копия проекта сохранена';}
    });
  }
  async function saveEntry(kind:Saved['status']|'untranslated') {
    const e=active;if(!e)return;
    await task('Сохранение перевода',async()=>{
      if(kind==='translated') await invoke('validate_translation',{source:e.source,translation:draft});
      const next:Project={...project,translations:{...project.translations},last_entry:e.id};
      if(kind==='untranslated') delete next.translations[e.id];
      else next.translations[e.id]={source_hash:e.source_hash,text:kind==='unchanged'?'':draft,status:kind};
      if(await persist(next)) {
        if(kind==='unchanged'||kind==='untranslated')draft='';
        notice='Изменения сохранены';page=Math.min(page,Math.max(0,Math.ceil(filtered.length/pageSize)-1));
      }
    });
  }
  async function patchGame() {
    await task('Установка патча',async()=>{
      if(dirty && active) {
        await invoke('validate_translation',{source:active.source,translation:draft});
        const next:Project={...project,translations:{...project.translations,[active.id]:{source_hash:active.source_hash,text:draft,status:'translated'}},last_entry:active.id};
        await persist(next);
      }
      notice=await invoke<string>('patch_game',{project});
    });
  }
  async function restoreGame() {
    if(!confirm('Снять русский патч? Игра должна быть закрыта. Переводы в проекте сохранятся.'))return;
    await task('Восстановление игры',async()=>{await invoke('restore_game');notice='Оригинальные игровые файлы восстановлены';});
  }
  async function initialize() {
    await task('Загрузка проекта',async()=>{
      const initial=await invoke<{game_folder:string|null;project_path:string;project:Project}>('bootstrap');
      project=initial.project;projectPath=initial.project_path;
      if(initial.game_folder) {
        await selectFolder(initial.game_folder);
      } else {
        const path=await open({directory:true,multiple:false,title:'Выберите папку игры Nova'});
        if(typeof path==='string')await selectFolder(path);
      }
    });
  }
  onMount(()=>{
    void initialize();
    const handler=(event:BeforeUnloadEvent)=>{if(dirty){event.preventDefault();event.returnValue='';}};
    window.addEventListener('beforeunload',handler);
    return ()=>window.removeEventListener('beforeunload',handler);
  });
</script>

<header><div><h1>Nova Translate <small>0.4.1</small></h1><p>{sourcePath||'Выберите папку игры Nova'}</p></div><div class="toolbar">
  <button disabled={!!busy} onclick={importGame}>Папка игры</button>
  <button disabled={!!busy} onclick={loadProject}>Импорт JSON</button>
  <button disabled={!!busy||!entries.length||dirty} onclick={exportProject}>Экспорт JSON</button>
  <button disabled={!!busy||!entries.length} onclick={restoreGame}>Снять патч</button>
  <button class="primary" disabled={!!busy||!entries.length} onclick={patchGame}>Патч</button>
</div></header>
<nav class="workspace-tabs" aria-label="Разделы приложения">
  <button class:chosen={tab==='editor'} onclick={()=>tab='editor'}>Переводы</button>
  <button class:chosen={tab==='fonts'} disabled={!!busy||!sourcePath} onclick={()=>tab='fonts'}>Шрифты</button>
</nav>
{#if tab==='fonts'}
  {#key sourcePath}<FontPreview original={active?.source??''} translation={draft}/>{/key}
{:else}
<section class="summary">
  <div class="summary-line"><strong>Готово {percent.toFixed(1)}%</strong><span>{stats.translated.toLocaleString('ru-RU')} переведено · {stats.unchanged} без изменений · {entries.length.toLocaleString('ru-RU')} всего</span></div>
  <progress max="100" value={percent}></progress>
  <div class="metrics">
    {#each (['pending','untranslated','review','stale','translated','unchanged','all'] as Filter[]) as f}
      <button class:chosen={filter===f} disabled={!!busy} onclick={()=>{filter=f;page=0;}}>
        {labels[f]} <b>{(f==='all'?entries.length:f==='pending'?stats.untranslated+stats.review+stats.stale:stats[f]).toLocaleString('ru-RU')}</b>
      </button>
    {/each}
  </div>
</section>
<main>
  <aside>
    <h2>Категории</h2>
    <button class:chosen={group==='all'} onclick={()=>{group='all';page=0;}}>Все категории <small>{entries.length}</small></button>
    {#each categories as [id,c]}
      <button class:chosen={group===id} onclick={()=>{group=id;page=0;}}>{c.name}<small>{c.total-c.pending}/{c.total}</small></button>
    {/each}
  </aside>
  <section class="list">
    <input aria-label="Поиск" placeholder="Поиск по оригиналу и переводу" bind:value={query} oninput={()=>page=0}/>
    <div class="list-meta"><span>{filtered.length.toLocaleString('ru-RU')} записей</span><span><button disabled={page===0} onclick={()=>page--}>‹</button> {page+1}/{Math.max(1,Math.ceil(filtered.length/pageSize))} <button disabled={(page+1)*pageSize>=filtered.length} onclick={()=>page++}>›</button></span></div>
    <div class="scroll">
      {#each filtered.slice(page*pageSize,(page+1)*pageSize) as e (e.id)}
        <button class="entry" class:chosen={selected===e.id} onclick={()=>choose(e)}>
          <span class={'status '+status(e)}>{labels[status(e)]}</span><small>{e.category}</small>
          <span class="source">{e.source}</span>
          {#if project.translations[e.id]?.text}<span class="preview">{project.translations[e.id].text}</span>{/if}
        </button>
      {:else}<p class="empty">{entries.length?'Нет строк по этому фильтру':'Выберите корневую папку игры.'}</p>{/each}
    </div>
  </section>
  <section class="editor">
    {#if active}
      <h2>{active.category}</h2>
      <label for="source">Оригинал</label><textarea id="source" readonly value={active.source}></textarea>
      <label for="translation">Перевод {dirty?'· не сохранён':''}</label><textarea id="translation" bind:value={draft} oninput={()=>dirty=true} disabled={!!busy}></textarea>
      <div class="actions">
        <button class="primary" disabled={!!busy||!draft.trim()} onclick={()=>saveEntry('translated')}>Переведено</button>
        <button disabled={!!busy} onclick={()=>saveEntry('review')}>На проверку</button>
        <button disabled={!!busy} onclick={()=>saveEntry('unchanged')}>Оставить оригинал</button>
        <button disabled={!!busy} onclick={()=>saveEntry('untranslated')}>Сбросить</button>
      </div>
      <small class="id">{active.id}</small>
      <button disabled={!!busy} onclick={()=>tab='fonts'}>Предпросмотр шрифтов</button>
      <button disabled={!!busy} onclick={()=>{const index=filtered.findIndex(e=>e.id===selected);const next=filtered[index+1]??filtered[0];if(next){choose(next);if(selected===next.id)page=Math.floor(filtered.indexOf(next)/pageSize);}}}>Следующая строка →</button>
    {:else}<p class="empty">Выберите строку, чтобы открыть редактор.</p>{/if}
  </section>
</main>
{/if}
<footer><span>{busy||error||notice||'Готово'}</span><span title={sourcePath}>{projectPath||'Проект не выбран'}{orphaned?' · удалённых строк: '+orphaned:''}</span></footer>
