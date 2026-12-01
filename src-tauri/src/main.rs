#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nova_core::{Entry, Project};
use std::{fs, path::Path, sync::Mutex};

#[derive(Default)]
struct State { source: Mutex<Option<Vec<u8>>> }

#[tauri::command]
fn import_game(path: String, state: tauri::State<'_, State>) -> Result<Vec<Entry>, String> {
    let path = Path::new(&path);
    if path.file_name().and_then(|s| s.to_str()) != Some("messages_game.dat") {
        return Err("Выберите оригинальный Data/messages_game.dat".into());
    }
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let entries = nova_core::extract(&data)?;
    *state.source.lock().map_err(|e| e.to_string())? = Some(data);
    Ok(entries)
}
#[tauri::command]
fn load_project(path: String) -> Result<Project, String> {
    nova_core::parse_project(&fs::read_to_string(path).map_err(|e| e.to_string())?)
}
#[tauri::command]
fn save_project(path: String, mut project: Project, state: tauri::State<'_, State>) -> Result<Project, String> {
    {
        let guard = state.source.lock().map_err(|e| e.to_string())?;
        if let Some(data) = guard.as_ref() {
            let entries = nova_core::extract(data)?;
            project.snapshot = Some(nova_core::snapshot(data, &entries, &project));
        }
    }
    let path = Path::new(&path);
    if path.extension().and_then(|s| s.to_str()) != Some("json") { return Err("Expected a JSON project".into()); }
    let text = serde_json::to_string_pretty(&project).map_err(|e| e.to_string())? + "\n";
    // Keep a backup before replacing project data. The temp file lives beside it.
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|e| e.to_string())?;
    if path.exists() {
        fs::copy(path, path.with_extension("json.bak")).map_err(|e| e.to_string())?;
    }
    fs::rename(temp, path).map_err(|e| e.to_string())?;
    Ok(project)
}
#[tauri::command]
fn validate_translation(source: String, translation: String) -> Result<(), String> {
    nova_core::validate(&source, &translation)
}
#[tauri::command]
fn export_game(path: String, project: Project, state: tauri::State<'_, State>) -> Result<(), String> {
    if Path::new(&path).file_name().and_then(|s| s.to_str()) != Some("messages_russian_game.dat") {
        return Err("Имя файла должно быть messages_russian_game.dat".into());
    }
    let guard = state.source.lock().map_err(|e| e.to_string())?;
    let source = guard.as_ref().ok_or("Сначала импортируйте игру")?;
    let data = nova_core::compile(source, &project)?;
    fs::write(path, data).map_err(|e| e.to_string())
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(State::default())
        .invoke_handler(tauri::generate_handler![import_game, load_project, save_project, validate_translation, export_game])
        .run(tauri::generate_context!())
        .expect("Tauri application failed");
}
