pub mod adaptation;
pub mod fonts;
pub mod patch;
pub mod marshal;
use marshal::Value;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub type Result<T> = std::result::Result<T, String>;

const GROUPS: &[&str] = &[
    "События карт", "Имена покемонов", "Категории покемонов", "Покедекс",
    "Формы покемонов", "Названия атак", "Описания атак", "Названия предметов",
    "Множественное число предметов", "Описания предметов", "Названия способностей",
    "Описания способностей", "Типы", "Типы тренеров", "Имена тренеров",
    "Вступления Frontier", "Победы Frontier", "Поражения Frontier", "Регионы",
    "Локации региона", "Описания локаций", "Названия карт", "Телефон",
    "Реплики тренеров", "Интерфейс и скрипты", "Ленты", "Описания лент",
    "Создатель хранилища", "Порции предметов", "Порции во множественном числе",
    "Прозвища покемонов",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub group: String,
    pub category: String,
    pub source: String,
    pub source_hash: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status { Translated, Review, Unchanged }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Translation {
    pub source_hash: String,
    pub text: String,
    pub status: Status,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    pub language: String,
    pub translations: BTreeMap<String, Translation>,
    pub last_entry: Option<String>,
    #[serde(default)]
    pub snapshot: Option<Snapshot>,
}
impl Default for Project {
    fn default() -> Self {
        Self { schema_version: 1, language: "ru".into(), translations: BTreeMap::new(), last_entry: None, snapshot: None }
    }
}
pub fn parse_project(text: &str) -> Result<Project> {
    let p: Project = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if p.schema_version != 1 || p.language != "ru" {
        return Err("Unsupported project version or language".into());
    }
    Ok(p)
}
pub fn hash(s: &str) -> String { format!("{:x}", Sha256::digest(s.as_bytes())) }

fn walk<F>(root: &mut Value, mut visit: F) -> Result<()>
where F: FnMut(&str, &str, &str, &mut String) -> Result<()> {
    let Value::Array(groups) = root else { return Err("Dictionary root is not an array".into()); };
    for (i, group) in groups.iter_mut().enumerate() {
        if i == 0 {
            let Value::Array(maps) = group else { return Err("Invalid map dictionary".into()); };
            for (map, value) in maps.iter_mut().enumerate() {
                if matches!(value, Value::Nil) { continue; }
                let label = if map == 0 { "Общие события".to_owned() } else { format!("Карта {map:03}") };
                walk_hash(value, &format!("map:{map}"), &label, &mut visit)?;
            }
        } else {
            let label = GROUPS.get(i).map(|s| s.to_string()).unwrap_or_else(|| format!("Категория {i}"));
            walk_hash(group, &format!("group:{i}"), &label, &mut visit)?;
        }
    }
    Ok(())
}
fn walk_hash<F>(value: &mut Value, group: &str, category: &str, visit: &mut F) -> Result<()>
where F: FnMut(&str, &str, &str, &mut String) -> Result<()> {
    let Value::Hash(items) = value else { return Err(format!("Invalid dictionary group: {group}")); };
    for (key, value) in items {
        let (Value::Str(key), Value::Str(value)) = (key, value) else { return Err("Expected string pair".into()); };
        visit(group, category, key, value)?;
    }
    Ok(())
}
fn entry_id(group: &str, key: &str) -> String { format!("{group}:{}", hash(key)) }

pub fn extract(data: &[u8]) -> Result<Vec<Entry>> {
    let mut root = marshal::decode(data)?;
    let mut entries = Vec::new();
    walk(&mut root, |group, category, key, value| {
        entries.push(Entry { id: entry_id(group, key), group: group.into(), category: category.into(),
            source: value.clone(), source_hash: hash(value) });
        Ok(())
    })?;
    Ok(entries)
}

fn tokens(s: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\\[A-Za-z]+\[[^\]\r\n]*\]|\\(?:PN|ib|ob|n|b|r|G)|\\[A-Za-z]+|\\[!.|^><]|\\[0-9]+|\{[0-9]+(?::[^}]+)?\}|</?[A-Za-z][^>]*>|\[F\]|%[0-9$.+-]*[sdif]|\x01").unwrap());
    let mut v: Vec<String> = re.find_iter(s).map(|m| m.as_str().to_string()).collect();
    v.sort();
    v
}
pub fn validate(source: &str, translation: &str) -> Result<()> {
    if translation.trim().is_empty() { return Err("Пустой перевод".into()); }
    if tokens(source) != tokens(translation) { return Err("Отличаются управляющие коды или переменные".into()); }
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Progress {
    pub total: usize,
    pub untranslated: usize,
    pub translated: usize,
    pub review: usize,
    pub unchanged: usize,
    pub stale: usize,
    pub orphaned: usize,
}
pub fn progress(entries: &[Entry], project: &Project) -> Progress {
    let mut p = Progress { total: entries.len(), ..Progress::default() };
    let mut ids = BTreeSet::new();
    for e in entries {
        ids.insert(e.id.as_str());
        match project.translations.get(&e.id) {
            None => p.untranslated += 1,
            Some(t) if t.source_hash != e.source_hash => p.stale += 1,
            Some(t) => match t.status {
                Status::Unchanged => p.unchanged += 1,
                Status::Review => p.review += 1,
                Status::Translated if validate(&e.source, &t.text).is_ok() => p.translated += 1,
                Status::Translated => p.review += 1,
            }
        }
    }
    p.orphaned = project.translations.keys().filter(|id| !ids.contains(id.as_str())).count();
    p
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub source_digest: String,
    pub overall: Progress,
    pub categories: BTreeMap<String, CategoryProgress>,
    pub last_category: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryProgress {
    pub label: String,
    pub progress: Progress,
}
pub fn snapshot(data: &[u8], entries: &[Entry], project: &Project) -> Snapshot {
    let mut groups: BTreeMap<&str, Vec<Entry>> = BTreeMap::new();
    for e in entries {
        groups.entry(&e.group).or_default().push(e.clone());
    }
    let categories = groups.into_iter().map(|(id, entries)| {
        let mut p = progress(&entries, project);
        // Orphans are global; unrelated groups are not deleted rows.
        p.orphaned = 0;
        (id.to_string(), CategoryProgress { label: entries[0].category.clone(), progress: p })
    }).collect();
    Snapshot {
        source_digest: format!("{:x}", Sha256::digest(data)),
        overall: progress(entries, project),
        categories,
        last_category: entries.iter().find(|e| Some(&e.id) == project.last_entry.as_ref()).map(|e| e.category.clone()),
    }
}

pub fn compile(data: &[u8], project: &Project) -> Result<Vec<u8>> {
    let mut root = marshal::decode(data)?;
    walk(&mut root, |group, _, key, value| {
        if let Some(t) = project.translations.get(&entry_id(group, key)) {
            if t.source_hash == hash(value) && t.status == Status::Translated {
                validate(value, &t.text)?;
                *value = t.text.clone();
            }
        }
        Ok(())
    })?;
    marshal::encode(&root)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_control_codes_before_text() {
        assert!(validate(r"\ibHello!", r"\ibПривет!").is_ok());
        assert!(validate(r"\ob\tg[Leader]Hello \PN!", r"\ob\tg[Leader]Привет, \PN!").is_ok());
        assert!(validate(r"\nBattle Palace", r"\nДворец боёв").is_ok());
        assert!(validate(r"\c[4]1 in 100\c[0]", r"\c[4]1 из 100\c[0]").is_ok());
        assert!(validate(r"\ibHello!", "Привет!").is_err());
        assert!(validate(r"\tg[Leader]Hello", r"\tg[Other]Привет").is_err());
        assert!(validate(r"\wt[3]Go", r"\wt[4]Иди").is_err());
        assert!(validate(r"\ibHello \PN", r"\obПривет \PN").is_err());
    }

    #[test]
    fn workflow() {
        let data = marshal::encode(&Value::Array(vec![Value::Array(vec![Value::Nil, Value::Hash(vec![
            (Value::Str("Hello {1}".into()), Value::Str("Hello {1}".into()))
        ])]), Value::Hash(vec![(Value::Str("Hello {1}".into()), Value::Str("Hello {1}".into()))])])).unwrap();
        let entries = extract(&data).unwrap();
        assert_eq!(entries.len(), 2);
        assert_ne!(entries[0].id, entries[1].id);
        let mut p = Project::default();
        assert_eq!(progress(&entries, &p).untranslated, 2);
        p.translations.insert(entries[0].id.clone(), Translation {
            source_hash: entries[0].source_hash.clone(), text: "Привет {1}".into(), status: Status::Translated
        });
        assert_eq!(progress(&entries, &p).translated, 1);
        let result = extract(&compile(&data, &p).unwrap()).unwrap();
        assert_eq!(result[0].source, "Привет {1}");
        assert_eq!(result[1].source, "Hello {1}");
        assert!(validate("Hello {1}", "Привет").is_err());
        p.translations.get_mut(&entries[0].id).unwrap().source_hash = "old".into();
        assert_eq!(progress(&entries, &p).stale, 1);
        assert_eq!(extract(&compile(&data, &p).unwrap()).unwrap()[0].source, "Hello {1}");
    }
}
