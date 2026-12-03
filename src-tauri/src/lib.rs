mod metadata;

use metadata::{CleanResult, Engine, ImageInfo};
use std::{path::PathBuf, sync::Mutex};
use tauri::{Manager, State};

struct AppState(Mutex<Engine>);

#[tauri::command]
async fn inspect_image(path: String, state: State<'_, AppState>) -> Result<ImageInfo, String> {
    let engine = state.0.lock().map_err(|_| "Двигун недоступний")?.clone();
    tauri::async_runtime::spawn_blocking(move || engine.inspect(&PathBuf::from(path)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn clean_image(
    path: String,
    output_dir: String,
    mode: String,
    state: State<'_, AppState>,
) -> Result<CleanResult, String> {
    let engine = state.0.lock().map_err(|_| "Двигун недоступний")?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        engine.clean(&PathBuf::from(path), &PathBuf::from(output_dir), &mode)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let resources = app.path().resource_dir()?;
            let bundled = resources.join("engine");
            let development = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/engine");
            let engine_dir = if cfg!(debug_assertions) && development.exists() {
                development
            } else {
                bundled
            };
            app.manage(AppState(Mutex::new(Engine::new(engine_dir))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![inspect_image, clean_image])
        .run(tauri::generate_context!())
        .expect("Trace could not start");
}
