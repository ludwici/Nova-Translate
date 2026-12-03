use crate::{adaptation, compile, fonts as font_catalog, hash, Project, Result};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};

const MARKER: &str = "# Nova Translate Russian patch v1";
const SCRIPT: &[u8] = b"translation_patches.rb";
const PLUGINS: &str = "PluginScripts.rxdata";
const GAME: &str = "messages_russian_game.dat";
const CORE: &str = "messages_russian_core.dat";
const FILES: [&str;3] = [GAME, CORE, PLUGINS];

fn err(e: std::io::Error) -> String { e.to_string() }
pub fn atomic_write(path: &Path, contents: &[u8]) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Invalid destination")?).map_err(err)?;
    temp.write_all(contents).map_err(err)?;
    temp.as_file().sync_all().map_err(err)?;
    temp.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}
fn optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}",path.display())),
    }
}
fn read_length(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let lead = *bytes.get(at)?;
    match lead {
        0 => Some((0,at+1)),
        5..=127 => Some(((lead-5) as usize,at+1)),
        1..=4 => {
            let end = at+1+lead as usize;
            let mut n = 0usize;
            for (i,b) in bytes.get(at+1..end)?.iter().enumerate() { n |= (*b as usize) << (8*i); }
            Some((n,end))
        }
        _ => None,
    }
}
fn write_length(out: &mut Vec<u8>, n: usize) {
    if n == 0 { out.push(0); }
    else if n < 123 { out.push((n+5) as u8); }
    else {
        let bytes = (n as u32).to_le_bytes();
        let count = bytes.iter().rposition(|b| *b != 0).unwrap()+1;
        out.push(count as u8);
        out.extend_from_slice(&bytes[..count]);
    }
}
struct Script { prefix: usize, end: usize, source: String }
fn locate(bytes: &[u8]) -> Result<Script> {
    if !bytes.starts_with(&[4,8]) { return Err("Неизвестный формат PluginScripts.rxdata".into()); }
    let mut found = Vec::new();
    // PluginManager stores [filename, zlib-compressed Ruby]. Only replace the
    // known string object, leaving all other Marshal references unchanged.
    for (start, window) in bytes.windows(SCRIPT.len()).enumerate() {
        if window != SCRIPT { continue; }
        let after = start + SCRIPT.len();
        for prefix in after..(after+80).min(bytes.len()) {
            if bytes[prefix] != b'"' { continue; }
            let Some((length, data)) = read_length(bytes,prefix+1) else { continue; };
            let Some(end) = data.checked_add(length) else { continue; };
            let Some(z) = bytes.get(data..end) else { continue; };
            if z.first() != Some(&0x78) || z.len()<6 { continue; }
            let mut decoder = ZlibDecoder::new(z);
            let mut decoded = Vec::new();
            if decoder.by_ref().take(8*1024*1024+1).read_to_end(&mut decoded).is_err()
                || decoder.total_in()!=length as u64 || decoded.len()>8*1024*1024 { continue; }
            let Ok(source) = String::from_utf8(decoded) else { continue; };
            if source.contains("LANGUAGES") && source.contains("english") && source.contains("espanol") {
                found.push(Script{prefix,end,source});
            }
        }
    }
    if found.len()!=1 { return Err(format!("Ожидался один translation_patches.rb; найдено {}. Игра не изменена.",found.len())); }
    Ok(found.remove(0))
}
fn patch_script(original: &[u8], font: &str, aliases: &[String]) -> Result<Vec<u8>> {
    patch_script_with_default(original, font, aliases, font)
}
fn patch_script_with_default(original: &[u8], font: &str, aliases: &[String], default: &str) -> Result<Vec<u8>> {
    let script = locate(original)?;
    if script.source.contains(MARKER) || script.source.lines().any(|l| l.trim()=="__END__") {
        return Err("Скрипт уже изменён или имеет неизвестное окончание".into());
    }
    fn quote(s:&str)->Result<String> {
        if s.contains("#{") || s.chars().any(|c| c.is_control()) { return Err("Неподдерживаемое имя шрифта".into()); }
        serde_json::to_string(s).map_err(|e|e.to_string())
    }
    let default_expr=if default==font { "NovaTranslateRussian::FONT".to_owned() } else { quote(default)? };
    let font=quote(font)?;
    let aliases=aliases.iter().map(|s|quote(s)).collect::<Result<Vec<_>>>()?.join(", ");
    let extra=format!(r#"

{MARKER}
module NovaTranslateRussian
  FONT = {font}
  ALIASES = [{aliases}]
  def self.font(value)
    return value.map {{ |name| font(name) }} if value.is_a?(Array)
    return FONT if ALIASES.any? {{ |name| name.casecmp(value.to_s) == 0 }}
    value
  end
  module FontName
    def name=(value)
      super(NovaTranslateRussian.font(value))
    end
  end
  module DefaultFont
    def default_name=(value)
      super(NovaTranslateRussian.font(value))
    end
  end
  module Language
    def language
      0
    end
  end
  module Messages
    def load_message_files(*args, &block)
      super("russian", &block)
    end
  end
end
Settings.send(:remove_const, :LANGUAGES) if Settings.const_defined?(:LANGUAGES, false)
Settings.const_set(:LANGUAGES, [["Russian", "russian"]])
PokemonSystem.prepend(NovaTranslateRussian::Language)
Font.prepend(NovaTranslateRussian::FontName)
Font.singleton_class.prepend(NovaTranslateRussian::DefaultFont)
Font.default_name = {default_expr}
MessageTypes.singleton_class.prepend(NovaTranslateRussian::Messages)
MessageTypes.load_message_files("russian")
"#);
    let mut encoder=ZlibEncoder::new(Vec::new(),Compression::default());
    encoder.write_all(script.source.as_bytes()).map_err(err)?;
    encoder.write_all(extra.as_bytes()).map_err(err)?;
    let z=encoder.finish().map_err(err)?;
    let mut out=original[..script.prefix+1].to_vec();
    write_length(&mut out,z.len());
    out.extend_from_slice(&z);
    out.extend_from_slice(&original[script.end..]);
    if !locate(&out)?.source.contains(MARKER) { return Err("Проверка изменённого скрипта не пройдена".into()); }
    Ok(out)
}
pub(crate) fn fonts(root:&Path)->Result<(String,Vec<String>)> {
    let dir=fs::read_dir(root).map_err(err)?.filter_map(|e|e.ok())
        .find(|e|e.file_name().to_string_lossy().eq_ignore_ascii_case("fonts")&&e.path().is_dir())
        .ok_or("Не найдена папка Fonts")?.path();
    let mut candidates=Vec::new();
    let mut aliases:Vec<String>=["Power Green","Power Green Small","Power Green Narrow","Power Clear","Blok","Forced Square"].iter().map(|s|s.to_string()).collect();
    for entry in fs::read_dir(dir).map_err(err)? {
        let path=entry.map_err(err)?.path();
        if !path.is_file() || !path.extension().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("ttf")||s.eq_ignore_ascii_case("otf")) {continue;}
        let bytes=fs::read(&path).map_err(err)?;
        let Ok(face)=ttf_parser::Face::parse(&bytes,0) else {continue;};
        let russian=('А'..='я').chain(['Ё','ё']).all(|c|face.glyph_index(c).is_some_and(|g|g.0!=0));
        if russian {
            if let Some(family)=face.names().into_iter().filter(|n|n.name_id==1).find_map(|n|n.to_string()) {
                let file=path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                let priority=if file.contains("fusion"){0}else if file.contains("liberation"){1}else{2};
                candidates.push((priority,family));
            }
        } else {
            aliases.extend(face.names().into_iter().filter(|n|matches!(n.name_id,1|4|6|16)).filter_map(|n|n.to_string()));
            if let Some(stem)=path.file_stem().and_then(|s|s.to_str()){aliases.push(stem.to_owned());}
        }
    }
    candidates.sort();
    let font=candidates.into_iter().next().ok_or("Нет шрифта с полным русским алфавитом")?.1;
    aliases.sort(); aliases.dedup(); aliases.retain(|a|!a.is_empty()&&!a.eq_ignore_ascii_case(&font));
    Ok((font,aliases))
}
pub(crate) fn backup_dir(root:&Path, portable:&Path)->Result<PathBuf> {
    let absolute=fs::canonicalize(root).map_err(err)?;
    Ok(portable.join("backups").join(hash(&absolute.to_string_lossy())))
}
fn backup(data:&Path, dir:&Path,name:&str)->Result<()> {
    let saved=dir.join(name);
    let absent=dir.join(format!("{name}.absent"));
    if saved.exists()||absent.exists(){return Ok(());}
    match optional(&data.join(name))? {
        Some(v)=>atomic_write(&saved,&v),
        None=>atomic_write(&absent,b""),
    }
}
fn put(path:&Path,contents:Option<&[u8]>)->Result<()> {
    match contents {
        Some(v)=>atomic_write(path,v),
        None=>match fs::remove_file(path) {
            Ok(())=>Ok(()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
            Err(e)=>Err(e.to_string()),
        },
    }
}
fn transaction(data:&Path,files:&[(&str,Option<Vec<u8>>)]) -> Result<()> {
    let before=files.iter().map(|(n,_)|optional(&data.join(n))).collect::<Result<Vec<_>>>()?;
    for (i,(name,contents)) in files.iter().enumerate() {
        if let Err(e)=put(&data.join(name),contents.as_deref()) {
            let mut errors=Vec::new();
            for j in (0..i).rev() {
                if let Err(e)=put(&data.join(files[j].0),before[j].as_deref()){errors.push(e);}
            }
            return Err(format!("Ошибка патча {name}: {e}. {}",if errors.is_empty(){"Изменения отменены".into()}else{format!("Ошибка отката: {}",errors.join("; "))}));
        }
    }
    Ok(())
}
fn script_is_known(current:&[u8], original:&[u8], legacy:&[u8], patched:&[u8], dir:&Path)->Result<bool>{
    if current==original || current==legacy || current==patched {return Ok(true);}
    let recorded=optional(&dir.join("applied-plugin.sha256"))?;
    Ok(recorded.is_some_and(|v|v==adaptation::digest(current).as_bytes()))
}
fn planned_script(root:&Path, original:&[u8], adaptations:&[adaptation::Prepared])->Result<(Vec<u8>,Vec<u8>,String)> {
    let (font,mut aliases)=fonts(root)?;
    let legacy=patch_script(original,&font,&aliases)?;
    adaptation::filter_aliases(&mut aliases,adaptations);
    let default=if adaptations.iter().any(|f|f.aliases.iter().any(|n|n.eq_ignore_ascii_case("Power Green"))) {"Power Green"}else{&font};
    let patched=patch_script_with_default(original,&font,&aliases,default)?;
    Ok((legacy,patched,font))
}
pub fn apply(root:&Path,portable:&Path,project:&Project)->Result<String> {
    let data=root.join("Data");
    let dict=compile(&fs::read(data.join("messages_game.dat")).map_err(err)?,project)?;
    let core=fs::read(data.join("messages_core.dat")).map_err(err)?;
    let current=fs::read(data.join(PLUGINS)).map_err(err)?;
    let adaptations=adaptation::prepare(root,portable)?;
    let dir=backup_dir(root,portable)?;
    let saved=optional(&dir.join(PLUGINS))?;
    let original=saved.as_ref().unwrap_or(&current);
    let (legacy,patched,font)=planned_script(root,original,&adaptations)?;
    if !script_is_known(&current,original,&legacy,&patched,&dir)? {
        return Err("PluginScripts.rxdata изменён извне. Патч не установлен.".into());
    }
    fs::create_dir_all(&dir).map_err(err)?;
    for name in FILES {backup(&data,&dir,name)?;}
    for adapted in &adaptations {adaptation::save_backup(root,portable,adapted)?;}
    let font_dir=font_catalog::directory(root)?;
    let names:Vec<String>=adaptations.iter().map(|f|font_dir.join(&f.file).strip_prefix(root).map(|p|p.to_string_lossy().into_owned()).map_err(|_|"Invalid font path")).collect::<std::result::Result<_,_>>()?;
    let mut files:Vec<(&str,Option<Vec<u8>>)>=adaptations.iter().zip(&names).map(|(f,n)|(n.as_str(),Some(f.adapted.clone()))).collect();
    files.push(("Data/messages_russian_game.dat",Some(dict)));
    files.push(("Data/messages_russian_core.dat",Some(core)));
    let patched_hash=adaptation::digest(&patched);
    files.push(("Data/PluginScripts.rxdata",Some(patched)));
    transaction(root,&files)?;
    atomic_write(&dir.join("applied-plugin.sha256"),patched_hash.as_bytes())?;
    Ok(format!("Патч установлен. Адаптировано шрифтов: {}. Резервный шрифт: {font}. Запустите игру.",adaptations.len()))
}
pub fn restore(root:&Path,portable:&Path)->Result<()> {
    let data=root.join("Data");
    let dir=backup_dir(root,portable)?;
    let original=fs::read(dir.join(PLUGINS)).map_err(|_|"Резервная копия игры не найдена")?;
    let current=fs::read(data.join(PLUGINS)).map_err(err)?;
    let adaptations=adaptation::prepare(root,portable)?;
    let (legacy,patched,_)=planned_script(root,&original,&adaptations)?;
    if !script_is_known(&current,&original,&legacy,&patched,&dir)? {
        return Err("Скрипт изменён извне. Восстановление отменено.".into());
    }
    let mut files:Vec<(&str,Option<Vec<u8>>)>=Vec::new();
    for (name,relative) in [(PLUGINS,"Data/PluginScripts.rxdata"),(CORE,"Data/messages_russian_core.dat"),(GAME,"Data/messages_russian_game.dat")] {
        let value=if dir.join(name).exists(){Some(fs::read(dir.join(name)).map_err(err)?)}
        else if dir.join(format!("{name}.absent")).exists(){None}
        else{return Err(format!("Нет резервной копии {name}"));};
        files.push((relative,value));
    }
    let font_dir=font_catalog::directory(root)?;
    let names:Vec<String>=adaptations.iter().map(|f|font_dir.join(&f.file).strip_prefix(root).map(|p|p.to_string_lossy().into_owned()).map_err(|_|"Invalid font path")).collect::<std::result::Result<_,_>>()?;
    for (font,name) in adaptations.iter().zip(&names) {
        if dir.join("fonts").join(&font.file).exists() {
            files.push((name.as_str(),Some(font.original.clone())));
        }
    }
    transaction(root,&files)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patch_zlib_script() {
        let mut enc=ZlibEncoder::new(Vec::new(),Compression::default());
        enc.write_all(b"module Settings\n LANGUAGES = [[\"English\", \"english\"], [\"Spanish\", \"espanol\"]]\nend\n").unwrap();
        let z=enc.finish().unwrap();
        let mut input=vec![4,8,b'[',6,b'[',7,b'"'];
        write_length(&mut input,SCRIPT.len());input.extend_from_slice(SCRIPT);
        input.push(b'"');write_length(&mut input,z.len());input.extend(z);
        let patched=patch_script(&input,"Fusion Pixel",&["Power Green".into()]).unwrap();
        assert!(locate(&patched).unwrap().source.contains(MARKER));
        assert!(patch_script(&patched,"Fusion Pixel",&[]).is_err());
        assert!(patch_script(&[4,8,0],"Fusion Pixel",&[]).is_err());
    }
    #[test]
    fn backup_and_rollback() {
        let dir=tempfile::tempdir().unwrap();
        let data=dir.path().join("Data");
        let saved=dir.path().join("backup");
        fs::create_dir_all(&data).unwrap();fs::create_dir_all(&saved).unwrap();
        atomic_write(&data.join(GAME),b"original").unwrap();
        backup(&data,&saved,GAME).unwrap();
        transaction(&data,&[(GAME,Some(b"new".to_vec()))]).unwrap();
        backup(&data,&saved,GAME).unwrap();
        assert_eq!(fs::read(saved.join(GAME)).unwrap(),b"original");
        assert!(transaction(&data,&[(GAME,Some(b"again".to_vec())),("missing/dir",Some(vec![1]))]).is_err());
        assert_eq!(fs::read(data.join(GAME)).unwrap(),b"new");
    }
}
