<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';

  type Info = {
    file:string; family:string; full_name:string; russian_count:number;
    missing_russian:string; coverage:[number,number][]; patched_family:string; adapted_coverage:[number,number][]|null
  };
  type Catalog = { fonts:Info[]; fallback_family:string|null; warnings:string[] };
  type Loaded = { info:Info; css:string; error?:string; adapted?:Loaded; adaptationError?:string };
  let { original='', translation='' }: { original?:string; translation?:string } = $props();
  const exampleEn = 'Welcome to the world of Pokémon!\nNew Game · Continue · Options\nThe quick brown fox jumps over the lazy dog.';
  const exampleRu = 'Добро пожаловать в мир покемонов!\nНовая игра · Продолжить · Настройки\nСъешь ещё этих мягких французских булок, да выпей чаю.';
  let en = $state(exampleEn);
  let ru = $state(exampleRu);
  let catalog:Catalog|null = $state(null);
  let rows:Loaded[] = $state([]);
  let loading = $state(true);
  let failure = $state('');
  let size = $state(24);
  let light = $state(true);
  let patched = $state(true);
  let onlyRussian = $state(false);
  let visible = $derived(rows.filter(row=>!onlyRussian||(row.info.russian_count===66||!!row.adapted)));
  const faces:FontFace[] = [];
  let disposed = false;
  let generation = 0;

  async function refresh() {
    const token=++generation;
    for(const face of faces.splice(0)) document.fonts.delete(face);
    rows=[];catalog=null;loading=true;failure='';
    try {
      const result=await invoke<Catalog>('list_fonts');
      if(disposed||token!==generation)return;
      catalog=result;
      const list:Loaded[]=[];
      for(const [i,info] of result.fonts.entries()) {
        const css='NovaPreview_'+token+'_'+i;
        try {
          const data=await invoke<ArrayBuffer>('read_font',{file:info.file});
          if(disposed||token!==generation)return;
          const face=new FontFace(css,data);
          await face.load();
          if(disposed||token!==generation)return;
          document.fonts.add(face);faces.push(face);
          const row:Loaded={info,css};
          if(info.adapted_coverage) {
            try {
              const adaptedCss=css+'_RU';
              const adaptedData=await invoke<ArrayBuffer>('read_font',{file:info.file,adapted:true});
              const adaptedFace=new FontFace(adaptedCss,adaptedData);
              await adaptedFace.load();
              if(disposed||token!==generation)return;
              document.fonts.add(adaptedFace);faces.push(adaptedFace);
              row.adapted={info:{...info,coverage:info.adapted_coverage,russian_count:66,missing_russian:''},css:adaptedCss};
            } catch(e) { row.adaptationError=String(e); }
          }
          list.push(row);
        } catch(e) {
          list.push({info,css,error:String(e)});
        }
        if(disposed||token!==generation)return;
        rows=[...list];
      }
    } catch(e) {
      if(!disposed&&token===generation)failure=String(e);
    } finally {
      if(!disposed&&token===generation)loading=false;
    }
  }
  function has(info:Info,char:string) {
    const cp=char.codePointAt(0)!;
    let lo=0,hi=info.coverage.length-1;
    while(lo<=hi) {
      const mid=(lo+hi)>>1, [start,end]=info.coverage[mid];
      if(cp<start)hi=mid-1;
      else if(cp>end)lo=mid+1;
      else return true;
    }
    return false;
  }
  function segments(text:string,info:Info) {
    const parts:{text:string;missing:boolean}[]=[];
    for(const char of text) {
      const missing=!/[\r\n\t]/.test(char)&&!has(info,char);
      const last=parts.at(-1);
      if(last?.missing===missing)last.text+=char;
      else parts.push({text:char,missing});
    }
    return parts;
  }
  function missingCount(text:string,info:Info) {
    return Array.from(text).filter(c=>!/[\r\n\t]/.test(c)&&!has(info,c)).length;
  }
  function effective(row:Loaded) {
    if(row.info.adapted_coverage)return row.adapted;
    if(row.info.patched_family===row.info.family)return row;
    return rows.find(r=>r.info.family===row.info.patched_family && r.info.russian_count===66 && !r.error);
  }
  function current() {
    en=original;
    ru=translation;
  }
  onMount(()=>{
    void refresh();
    return ()=>{disposed=true;generation++;for(const face of faces)document.fonts.delete(face);};
  });
</script>

{#snippet sample(row:Loaded|undefined,value:string,heading:string)}
  <section class="font-sample">
    <div class="font-sample-label">{heading}
      {#if row && !row.error && missingCount(value,row.info)>0}
        <small class="missing-label">Нет символов: {missingCount(value,row.info)}</small>
      {/if}
    </div>
    {#if !row || row.error}
      <div class="font-paper" class:light>Предпросмотр недоступен</div>
    {:else}
      <div class="font-paper" class:light style:font-family={'"'+row.css+'"'} style:font-size={size+'px'}>
        {#if value}
          {#each segments(value,row.info) as part}
            {#if part.missing}<span class="missing-glyph" title={'Нет глифа: '+part.text}>{'□'.repeat(Array.from(part.text).length)}</span>{:else}{part.text}{/if}
          {/each}
        {:else}<span class="font-placeholder">Нет текста</span>{/if}
      </div>
    {/if}
  </section>
{/snippet}

<section class="font-view">
  <div class="font-controls">
    <div class="font-inputs">
      <label>Оригинал (EN)<textarea bind:value={en} rows="3"></textarea></label>
      <label>Перевод (RU)<textarea bind:value={ru} rows="3"></textarea></label>
    </div>
    <div class="font-options">
      <button disabled={!original} onclick={current}>Текущая строка редактора</button>
      <button onclick={()=>{en=exampleEn;ru=exampleRu;}}>Пример текста</button>
      <button disabled={loading} onclick={refresh}>Обновить шрифты</button>
      <label>Размер <input type="range" min="12" max="48" step="1" bind:value={size}/> {size}px</label>
      <label><input type="checkbox" bind:checked={light}/> Светлый фон</label>
      <label><input type="checkbox" bind:checked={patched}/> Показать результат патча</label>
      <label><input type="checkbox" bind:checked={onlyRussian}/> Только 66/66</label>
    </div>
    <p>Шрифты из папки Fonts. Квадраты означают отсутствующие глифы, а не системную подмену. Предпросмотр WebView2 приблизительный: RPG Maker может рисовать текст иначе.</p>
    {#if catalog}<p>Резервный шрифт: <strong>{catalog.fallback_family??'не найдена'}</strong> · файлов: {catalog.fonts.length}</p>{/if}
    {#if failure}<p class="font-warning">{failure}</p>{/if}
    {#if catalog?.warnings.length}
      <details><summary>Предупреждения ({catalog.warnings.length})</summary>{#each catalog.warnings as warning}<p class="font-warning">{warning}</p>{/each}</details>
    {/if}
  </div>
  <div class="font-results">
    {#each visible as row (row.info.file)}
      <article class="font-card">
        <div class="font-title"><div><h2>{row.info.full_name}</h2><small>{row.info.file}</small></div>
          <span class:font-good={row.info.russian_count===66||!!row.adapted} class="font-coverage">{row.adapted?'Адаптация: 66/66':row.info.russian_count+'/66 букв'}</span></div>
        {#if row.info.missing_russian}<p class="font-warning">Отсутствуют: {row.info.missing_russian}</p>{/if}
        {#if row.error}<p class="font-warning">Ошибка загрузки: {row.error}</p>{/if}
        {#if row.adaptationError}<p class="font-warning">Ошибка адаптации: {row.adaptationError}</p>{/if}
        <div class="font-samples" class:with-patch={patched}>
          {@render sample(row,en,'Оригинал')}
          {@render sample(row,ru,'Русский · этот шрифт')}
          {#if patched}{@render sample(effective(row),ru,row.info.adapted_coverage?'Русский · адаптация оригинала':'Русский · '+row.info.patched_family)}{/if}
        </div>
      </article>
    {/each}
    {#if loading}<p class="empty">Загрузка шрифтов… {rows.length}/{catalog?.fonts.length??'?'}</p>
    {:else if !visible.length&&!failure}<p class="empty">Нет шрифтов для выбранного фильтра.</p>{/if}
  </div>
</section>
