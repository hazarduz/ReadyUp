mod commands;
mod state;

use tauri::{Emitter, Manager};

use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Built synchronously (blocking the setup hook, not the UI
            // thread's event loop) so every command handler can assume
            // `AppState` is already managed by the time the window loads
            // and the front end starts invoking commands.
            let state = tauri::async_runtime::block_on(AppState::new())
                .expect("failed to initialize application state");
            app.manage(state);

            // Forward gamepad navigation commands to the front end as
            // `nav-command` events; the front end's focus manager listens
            // for these alongside raw keyboard events.
            let nav_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Some(mut rx) = readyup_input::spawn(readyup_input::GamepadConfig::default())
                {
                    while let Some(command) = rx.recv().await {
                        let _ = nav_handle.emit("nav-command", command);
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_library,
            commands::get_settings,
            commands::update_settings,
            commands::update_game,
            commands::set_favorite,
            commands::set_hidden,
            commands::delete_game,
            commands::manual_add_executable,
            commands::manual_add_folder,
            commands::start_scan,
            commands::rescan_art,
            commands::launch_game,
            commands::search_art,
            commands::apply_local_art,
            commands::apply_remote_art,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ReadyUp");
}
