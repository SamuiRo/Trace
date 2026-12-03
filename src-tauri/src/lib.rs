mod metadata;

use metadata::{CleanResult, CollectedPaths, Decoy, Engine, ImageInfo};
use std::{path::PathBuf, sync::Mutex};
use tauri::{ipc::Response, Manager, State};

struct AppState(Mutex<Engine>);

fn engine(state: &State<'_, AppState>) -> Result<Engine, String> {
    Ok(state.0.lock().map_err(|_| "Двигун недоступний")?.clone())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn inspect_image(path: String, state: State<'_, AppState>) -> Result<ImageInfo, String> {
    let engine = engine(&state)?;
    blocking(move || engine.inspect(&PathBuf::from(path))).await
}

#[tauri::command]
async fn clean_image(
    path: String,
    output_dir: String,
    mode: String,
    decoy: Option<Decoy>,
    state: State<'_, AppState>,
) -> Result<CleanResult, String> {
    let engine = engine(&state)?;
    blocking(move || {
        engine.clean(
            &PathBuf::from(path),
            &PathBuf::from(output_dir),
            &mode,
            decoy.as_ref(),
        )
    })
    .await
}

/// Raw image bytes; the UI turns them into a blob URL.
#[tauri::command]
async fn preview_image(path: String, state: State<'_, AppState>) -> Result<Response, String> {
    let engine = engine(&state)?;
    blocking(move || engine.preview(&PathBuf::from(path)).map(Response::new)).await
}

#[tauri::command]
async fn collect_images(paths: Vec<String>) -> Result<CollectedPaths, String> {
    blocking(move || {
        let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        Ok(metadata::collect_images(&paths))
    })
    .await
}

#[tauri::command]
async fn reveal_path(path: String) -> Result<(), String> {
    blocking(move || metadata::reveal(&PathBuf::from(path))).await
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
        .invoke_handler(tauri::generate_handler![
            inspect_image,
            clean_image,
            preview_image,
            collect_images,
            reveal_path
        ])
        .run(tauri::generate_context!())
        .expect("Trace could not start");
}
