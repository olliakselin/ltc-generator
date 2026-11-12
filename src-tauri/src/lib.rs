mod encode;
mod job;
mod ltc;
mod timecode;
mod wav;

use job::{Config, Derived};

#[tauri::command]
fn describe(config: Config) -> Result<Derived, String> {
    job::describe(&config)
}

#[tauri::command(async)]
async fn generate(config: Config, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || job::write_file(&config, std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![describe, generate])
        .run(tauri::generate_context!())
        .expect("failed to run application");
}
