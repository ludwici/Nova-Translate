use nova_core::{compile, extract, parse_project, progress};
use std::{env, fs, path::Path};

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 3 { return Err("Usage: nova-cli status|compile messages_game.dat project.json [messages_russian_game.dat]".into()); }
    let data = fs::read(&args[1]).map_err(|e| e.to_string())?;
    let p = parse_project(&fs::read_to_string(&args[2]).map_err(|e| e.to_string())?)?;
    match args[0].as_str() {
        "status" if args.len() == 3 => {
            println!("{}", serde_json::to_string_pretty(&progress(&extract(&data)?, &p)).map_err(|e| e.to_string())?);
        }
        "compile" if args.len() == 4 => {
            if Path::new(&args[3]).file_name().and_then(|s| s.to_str()) != Some("messages_russian_game.dat") {
                return Err("Output must be named messages_russian_game.dat".into());
            }
            fs::write(&args[3], compile(&data, &p)?).map_err(|e| e.to_string())?;
        }
        _ => return Err("Invalid arguments".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() { eprintln!("{e}"); std::process::exit(1); }
}
