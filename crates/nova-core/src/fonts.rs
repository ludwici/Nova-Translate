use crate::{adaptation, patch, Result};
use serde::Serialize;
use std::{collections::BTreeSet, fs, path::{Component, Path, PathBuf}};

const MAX_FONT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct FontInfo {
    pub file: String,
    pub family: String,
    pub full_name: String,
    pub russian_count: usize,
    pub missing_russian: String,
    pub coverage: Vec<[u32; 2]>,
    pub patched_family: String,
    pub adapted_coverage: Option<Vec<[u32; 2]>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FontCatalog {
    pub fonts: Vec<FontInfo>,
    pub fallback_family: Option<String>,
    pub warnings: Vec<String>,
}

pub(crate) fn directory(root: &Path) -> Result<PathBuf> {
    fs::read_dir(root).map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("fonts")
            && e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path()).ok_or("Не найдена папка Fonts".into())
}

fn is_font(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s|
        s.eq_ignore_ascii_case("ttf") || s.eq_ignore_ascii_case("otf"))
}

pub fn read(root: &Path, file: &str) -> Result<Vec<u8>> {
    let mut components = Path::new(file).components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some()
        || file.contains('/') || file.contains('\\') || file.contains(':') {
        return Err("Недопустимое имя файла шрифта".into());
    }
    let path = directory(root)?.join(file);
    if !is_font(&path) { return Err("Ожидался файл TTF/OTF".into()); }
    let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_FONT_BYTES {
        return Err("Недопустимый файл шрифта или размер более 32 МиБ".into());
    }
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    ttf_parser::Face::parse(&bytes, 0).map_err(|_| "Не удалось разобрать шрифт")?;
    Ok(bytes)
}

pub fn preview(root:&Path,portable:&Path,file:&str,adapted:bool)->Result<Vec<u8>> {
    // Validate filename and source before looking up a backup.
    let original=read(root,file)?;
    match adaptation::prepare_one(root,portable,file)? {
        Some(font)=>Ok(if adapted {font.adapted}else{font.original}),
        None if adapted=>Err("Для этого шрифта нет адаптации".into()),
        None=>Ok(original),
    }
}

fn ranges(points: BTreeSet<u32>) -> Vec<[u32; 2]> {
    let mut result: Vec<[u32; 2]> = Vec::new();
    for cp in points {
        if let Some(last) = result.last_mut() {
            if last[1] + 1 == cp {
                last[1] = cp;
                continue;
            }
        }
        result.push([cp, cp]);
    }
    result
}

fn inspect(file: String, bytes: &[u8], fallback: Option<&str>, aliases: &[String]) -> Result<FontInfo> {
    let face = ttf_parser::Face::parse(bytes, 0).map_err(|_| "Не удалось разобрать шрифт")?;
    let name = |id| face.names().into_iter().filter(|n| n.name_id == id)
        .find_map(|n| n.to_string()).filter(|s| !s.is_empty());
    let family = name(1).unwrap_or_else(|| file.clone());
    let full_name = name(4).unwrap_or_else(|| family.clone());
    let supported = |c| face.glyph_index(c).is_some_and(|g| g.0 != 0);
    let missing_russian: String = ('А'..='я').chain(['Ё','ё']).filter(|c| !supported(*c)).collect();
    let russian_count = 66 - missing_russian.chars().count();
    let mut points = BTreeSet::new();
    if let Some(cmap) = face.tables().cmap {
        for subtable in cmap.subtables {
            if subtable.is_unicode() {
                subtable.codepoints(|cp| {
                    if let Some(c) = char::from_u32(cp) {
                        if supported(c) { points.insert(cp); }
                    }
                });
            }
        }
    }
    let patched_family = match fallback {
        Some(f) if aliases.iter().any(|a| a.eq_ignore_ascii_case(&family)
            || a.eq_ignore_ascii_case(&full_name)) => f.to_owned(),
        _ => family.clone(),
    };
    Ok(FontInfo { file, family, full_name, russian_count, missing_russian,
        coverage: ranges(points), patched_family, adapted_coverage: None })
}

pub fn catalog(root: &Path, portable: &Path) -> Result<FontCatalog> {
    let dir = directory(root)?;
    let mut warnings = Vec::new();
    let (fallback_family, aliases) = match patch::fonts(root) {
        Ok((font, aliases)) => (Some(font), aliases),
        Err(e) => { warnings.push(format!("Автоподбор шрифта патча: {e}")); (None, Vec::new()) }
    };
    let mut fonts = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if !is_font(&entry.path()) { continue; }
        let file = entry.file_name().to_string_lossy().into_owned();
        match (|| -> Result<FontInfo> {
            if let Some(font)=adaptation::prepare_one(root,portable,&file)? {
                let mut info=inspect(file.clone(),&font.original,None,&[])?;
                let adapted=inspect(file.clone(),&font.adapted,None,&[])?;
                info.adapted_coverage=Some(adapted.coverage);
                return Ok(info);
            }
            let bytes=read(root,&file)?;
            inspect(file.clone(),&bytes,fallback_family.as_deref(),&aliases)
        })() {
            Ok(font) => fonts.push(font),
            Err(e) => warnings.push(format!("{file}: {e}")),
        }
    }
    fonts.sort_by(|a,b| a.family.to_lowercase().cmp(&b.family.to_lowercase()).then(a.file.cmp(&b.file)));
    Ok(FontCatalog { fonts, fallback_family, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compacts_unicode_coverage() {
        assert_eq!(ranges([65,66,67,70,1025,1040,1041].into_iter().collect()), vec![[65,67],[70,70],[1025,1025],[1040,1041]]);
    }
    #[test]
    fn rejects_paths_and_non_fonts() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("Fonts")).unwrap();
        for name in ["../secret.ttf","sub/font.ttf","sub\\font.ttf","C:secret.ttf","font.exe"] {
            assert!(read(root.path(), name).is_err());
        }
        fs::write(root.path().join("Fonts/broken.ttf"), b"not a font").unwrap();
        let result = catalog(root.path(),root.path()).unwrap();
        assert!(result.fonts.is_empty());
        assert!(!result.warnings.is_empty());
    }
}
