#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nova_core::{Entry, Project, patch};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path,PathBuf}, sync::Mutex};
#[derive(Default,Serialize,Deserialize)]
struct Settings { game_folder: Option<String> }
#[derive(Default)]
struct State { source: Mutex<Option<Source>> }
struct Source { root:PathBuf, bytes:Vec<u8>, entries:Vec<Entry> }
#[derive(Serialize)]
struct Bootstrap { game_folder:Option<String>, project_path:String, project:Project }

fn portable()->Result<PathBuf,String>{
    std::env::current_exe().map_err(|e|e.to_string())?.parent()
        .map(Path::to_path_buf).ok_or("Не удалось определить папку программы".into())
}
fn json_write<T:Serialize>(path:&Path,value:&T)->Result<(),String>{
    let text=serde_json::to_string_pretty(value).map_err(|e|e.to_string())?+"\n";
    patch::atomic_write(path,text.as_bytes()).map_err(|e|format!("{}: {e}. Проверьте доступ на запись.",path.display()))
}
fn read_project(path:&Path)->Result<Project,String>{
    nova_core::parse_project(&fs::read_to_string(path).map_err(|e|e.to_string())?)
}
fn persist(mut project:Project,state:&State)->Result<Project,String>{
    {
        let guard=state.source.lock().map_err(|e|e.to_string())?;
        if let Some(s)=guard.as_ref(){project.snapshot=Some(nova_core::snapshot(&s.bytes,&s.entries,&project));}
    }
    let path=portable()?.join("project.ru.json");
    if path.exists(){patch::atomic_write(&path.with_extension("json.bak"),&fs::read(&path).map_err(|e|e.to_string())?)?;}
    json_write(&path,&project)?;Ok(project)
}
#[tauri::command]
fn bootstrap()->Result<Bootstrap,String>{
    let dir=portable()?;
    let settings=dir.join("settings.json");
    let settings:Settings=if settings.exists(){serde_json::from_str(&fs::read_to_string(settings).map_err(|e|e.to_string())?).map_err(|e|format!("settings.json: {e}"))?}else{Settings::default()};
    let path=dir.join("project.ru.json");
    let project=if path.exists(){read_project(&path)?}else{Project::default()};
    Ok(Bootstrap{game_folder:settings.game_folder,project_path:path.to_string_lossy().into(),project})
}
#[tauri::command]
fn import_game(path:String,state:tauri::State<'_,State>)->Result<Vec<Entry>,String>{
    let root=PathBuf::from(&path);
    let data=root.join("Data");
    if !data.join("PluginScripts.rxdata").is_file()||!data.join("messages_game.dat").is_file(){
        return Err("Выберите корневую папку Nova, в которой находятся Data и EXE игры.".into());
    }
    let bytes=fs::read(data.join("messages_game.dat")).map_err(|e|e.to_string())?;
    let entries=nova_core::extract(&bytes)?;
    json_write(&portable()?.join("settings.json"),&Settings{game_folder:Some(path)})?;
    *state.source.lock().map_err(|e|e.to_string())?=Some(Source{root,bytes,entries:entries.clone()});
    Ok(entries)
}
#[tauri::command]
fn load_project(path:String,state:tauri::State<'_,State>)->Result<Project,String>{persist(read_project(Path::new(&path))?,&state)}
#[tauri::command]
fn save_project(project:Project,state:tauri::State<'_,State>)->Result<Project,String>{persist(project,&state)}
#[tauri::command]
fn export_project(path:String,project:Project)->Result<(),String>{
    let path=Path::new(&path);
    if path.extension().and_then(|s|s.to_str())!=Some("json"){return Err("Expected JSON".into());}
    json_write(path,&project)
}
#[tauri::command]
fn validate_translation(source:String,translation:String)->Result<(),String>{nova_core::validate(&source,&translation)}
#[tauri::command]
fn patch_game(project:Project,state:tauri::State<'_,State>)->Result<String,String>{
    let guard=state.source.lock().map_err(|e|e.to_string())?;
    let source=guard.as_ref().ok_or("Выберите папку игры")?;
    patch::apply(&source.root,&portable()?,&project)
}
#[tauri::command]
fn restore_game(state:tauri::State<'_,State>)->Result<(),String>{
    let guard=state.source.lock().map_err(|e|e.to_string())?;
    let source=guard.as_ref().ok_or("Выберите папку игры")?;
    patch::restore(&source.root,&portable()?)
}
#[tauri::command]
fn list_fonts(state:tauri::State<'_,State>)->Result<nova_core::fonts::FontCatalog,String>{
    let root=state.source.lock().map_err(|e|e.to_string())?.as_ref()
        .ok_or("Выберите папку игры")?.root.clone();
    nova_core::fonts::catalog(&root,&portable()?)
}
#[tauri::command]
fn read_font(file:String,adapted:Option<bool>,state:tauri::State<'_,State>)->Result<tauri::ipc::Response,String>{
    let root=state.source.lock().map_err(|e|e.to_string())?.as_ref()
        .ok_or("Выберите папку игры")?.root.clone();
    Ok(tauri::ipc::Response::new(nova_core::fonts::preview(&root,&portable()?,&file,adapted.unwrap_or(false))?))
}
fn main(){
    tauri::Builder::default().plugin(tauri_plugin_dialog::init()).manage(State::default())
        .invoke_handler(tauri::generate_handler![bootstrap,import_game,load_project,save_project,export_project,validate_translation,patch_game,restore_game,list_fonts,read_font])
        .run(tauri::generate_context!()).expect("Tauri application failed");
}
