//! Version-locked deltas generated from authored Cyrillic pixel glyphs.
//! The original fonts are never shipped. Copy operations refer to the user's own file.
use crate::{fonts, patch, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::read::ZlibDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Read, path::{Path, PathBuf}, sync::OnceLock};

const LIMIT: usize = 2 * 1024 * 1024;
#[derive(Deserialize)]
struct Recipe {
    source: String,
    output: String,
    delta: String,
}
fn recipes() -> &'static BTreeMap<String, Recipe> {
    static RECIPES: OnceLock<BTreeMap<String, Recipe>> = OnceLock::new();
    RECIPES.get_or_init(|| {
        let mut recipes: BTreeMap<String, Recipe> =
            serde_json::from_str(include_str!("power_green_recipes.json")).expect("valid Power recipes");
        let additional: BTreeMap<String, Recipe> =
            serde_json::from_str(include_str!("additional_font_recipes.json")).expect("valid additional font recipes");
        for (name, recipe) in additional {
            assert!(recipes.insert(name, recipe).is_none(), "duplicate font recipe");
        }
        recipes
    })
}
pub(crate) fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn recipe(file: &str) -> Option<&'static Recipe> {
    recipes().get(&Path::new(file).file_stem()?.to_str()?.to_ascii_lowercase())
}
fn read_u32(data: &[u8], cursor: &mut usize) -> Result<usize> {
    let end = cursor.checked_add(4).ok_or("Invalid delta offset")?;
    let bytes: [u8;4] = data.get(*cursor..end).ok_or("Truncated delta")?.try_into().map_err(|_| "Invalid delta")?;
    *cursor = end;
    Ok(u32::from_le_bytes(bytes) as usize)
}
fn apply_ops(source: &[u8], ops: &[u8]) -> Result<Vec<u8>> {
    let mut cursor = 0;
    let mut output = Vec::new();
    while cursor < ops.len() {
        let tag = ops[cursor]; cursor += 1;
        let part = match tag {
            0 => {
                let start = read_u32(ops, &mut cursor)?;
                let length = read_u32(ops, &mut cursor)?;
                source.get(start..start.checked_add(length).ok_or("Invalid source range")?).ok_or("Invalid source range")?
            }
            1 => {
                let length = read_u32(ops, &mut cursor)?;
                let end = cursor.checked_add(length).ok_or("Invalid literal range")?;
                let part = ops.get(cursor..end).ok_or("Invalid literal range")?;
                cursor = end;
                part
            }
            _ => return Err("Unknown delta operation".into()),
        };
        if output.len().saturating_add(part.len()) > LIMIT { return Err("Font delta exceeds limit".into()); }
        output.extend_from_slice(part);
    }
    Ok(output)
}
fn operations(recipe: &Recipe) -> Result<Vec<u8>> {
    let compressed = STANDARD.decode(&recipe.delta).map_err(|e| e.to_string())?;
    let mut ops = Vec::new();
    ZlibDecoder::new(compressed.as_slice()).take(LIMIT as u64 + 1)
        .read_to_end(&mut ops).map_err(|e| e.to_string())?;
    if ops.len() > LIMIT { return Err("Font delta exceeds limit".into()); }
    Ok(ops)
}
fn adapt(source: &[u8], recipe: &Recipe) -> Result<Vec<u8>> {
    if digest(source) != recipe.source { return Err("Неподдерживаемая версия оригинального шрифта".into()); }
    let output = apply_ops(source, &operations(recipe)?)?;
    if digest(&output) != recipe.output { return Err("Контрольная сумма адаптации не совпала".into()); }
    let old = ttf_parser::Face::parse(source,0).map_err(|_|"Invalid original font")?;
    let new = ttf_parser::Face::parse(&output,0).map_err(|_|"Invalid adapted font")?;
    if !('А'..='я').chain(['Ё','ё']).all(|c|new.glyph_index(c).is_some_and(|g|g.0!=0)) {
        return Err("Адаптация не содержит все 66 букв".into());
    }
    if old.units_per_em()!=new.units_per_em() || old.ascender()!=new.ascender() || old.descender()!=new.descender() {
        return Err("Изменены исходные метрики шрифта".into());
    }
    Ok(output)
}

pub(crate) struct Prepared {
    pub file: String,
    pub original: Vec<u8>,
    pub adapted: Vec<u8>,
    pub aliases: Vec<String>,
}

fn font_backup(root: &Path, portable: &Path, file: &str) -> Result<PathBuf> {
    Ok(patch::backup_dir(root, portable)?.join("fonts").join(file))
}

pub(crate) fn prepare_one(root: &Path, portable: &Path, file: &str) -> Result<Option<Prepared>> {
    let Some(recipe) = recipe(file) else { return Ok(None); };
    let current = fonts::read(root, file)?;
    let current_hash = digest(&current);
    let backup = font_backup(root, portable, file)?;
    let original = if current_hash == recipe.source {
        if backup.exists() && digest(&fs::read(&backup).map_err(|e|e.to_string())?) != recipe.source {
            return Err(format!("{file}: несовместимая резервная копия"));
        }
        current
    } else if current_hash == recipe.output {
        fs::read(&backup).map_err(|_|format!("{file}: нет оригинала в резервной копии"))?
    } else if backup.exists() {
        return Err(format!("{file}: изменён извне, восстановите оригинал перед патчем"));
    } else {
        return Ok(None);
    };
    let adapted = adapt(&original, recipe)?;
    let face = ttf_parser::Face::parse(&original,0).map_err(|_|"Invalid original font")?;
    let mut aliases: Vec<String> = face.names().into_iter().filter(|n|matches!(n.name_id,1|4|6|16))
        .filter_map(|n|n.to_string()).collect();
    aliases.push(Path::new(file).file_stem().unwrap_or_default().to_string_lossy().into());
    Ok(Some(Prepared { file:file.into(),original,adapted,aliases }))
}

pub(crate) fn prepare(root: &Path, portable: &Path) -> Result<Vec<Prepared>> {
    let mut output = Vec::new();
    for entry in fs::read_dir(fonts::directory(root)?).map_err(|e|e.to_string())? {
        let entry = entry.map_err(|e|e.to_string())?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if let Some(font) = prepare_one(root, portable, &file)? {
            output.push(font);
        }
    }
    // Never silently skip a missing backed-up font.
    let backup = patch::backup_dir(root,portable)?.join("fonts");
    if backup.is_dir() {
        for entry in fs::read_dir(backup).map_err(|e|e.to_string())? {
            let file=entry.map_err(|e|e.to_string())?.file_name().to_string_lossy().into_owned();
            if recipe(&file).is_some() && !output.iter().any(|f|f.file.eq_ignore_ascii_case(&file)) {
                return Err(format!("{file}: не найден исходный или адаптированный файл"));
            }
        }
    }
    output.sort_by(|a,b|a.file.cmp(&b.file));
    Ok(output)
}

pub(crate) fn save_backup(root: &Path, portable: &Path, font: &Prepared) -> Result<()> {
    let path = font_backup(root,portable,&font.file)?;
    if path.exists() { return Ok(()); }
    fs::create_dir_all(path.parent().ok_or("Invalid backup path")?).map_err(|e|e.to_string())?;
    patch::atomic_write(&path,&font.original)
}

pub(crate) fn filter_aliases(aliases: &mut Vec<String>, fonts: &[Prepared]) {
    aliases.retain(|a| !fonts.iter().any(|f|f.aliases.iter().any(|name|name.eq_ignore_ascii_case(a))));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delta_operations() {
        let source = b"ABCDE";
        let ops = [0,1,0,0,0,2,0,0,0,1,1,0,0,0,b'X',0,4,0,0,0,1,0,0,0];
        assert_eq!(apply_ops(source,&ops).unwrap(), b"BCXE");
        assert!(apply_ops(source,&ops[..ops.len()-1]).is_err());
        assert!(apply_ops(source,&[0,9,0,0,0,1,0,0,0]).is_err());
    }
    #[test]
    fn recipes_are_well_formed() {
        assert_eq!(recipes().len(),10);
        for (name,recipe) in recipes() {
            assert_eq!(recipe.source.len(),64);
            assert_eq!(recipe.output.len(),64);
            let ops=operations(recipe).unwrap();
            let source_size=match name.as_str() {
                "power green" => 25864,
                "power green narrow" => 24696,
                "power green small" => 23480,
                "power red and green" => 18432,
                "power red and blue" => 20412,
                "power red and blue intl" => 20512,
                "power clear" => 50296,
                "power clear bold" => 44512,
                "blok" => 32200,
                "forced square" => 50276,
                _ => panic!("unexpected recipe: {name}"),
            };
            let output=apply_ops(&vec![0;source_size],&ops).unwrap();
            assert!(!output.is_empty() && output.len()<=LIMIT);
            assert!(adapt(b"wrong font",recipe).is_err());
        }
    }
}
