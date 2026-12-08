//! Tauri glue: one command, `call`, forwarded to `bm_app::AppService::dispatch`.
//! Paper trading only: nothing here can reach a real-money venue.

use std::sync::Arc;

use bm_app::AppService;
use serde_json::Value;
use tauri::State;

#[tauri::command]
async fn call(
    service: State<'_, Arc<AppService>>,
    cmd: String,
    args: Value,
) -> Result<Value, String> {
    // dispatch blocks (network, SQLite, `claude` subprocess): keep it off the UI thread.
    let service = Arc::clone(service.inner());
    tauri::async_runtime::spawn_blocking(move || service.dispatch(&cmd, args))
        .await
        .map_err(|e| e.to_string())?
}

pub fn run() {
    let home = bm_app::default_home();
    let service = Arc::new(
        AppService::open(&home)
            .unwrap_or_else(|e| panic!("cannot open Beefmaster state in {}: {e}", home.display())),
    );
    service.start_scheduler();
    tauri::Builder::default()
        .manage(service)
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running Beefmaster");
}
