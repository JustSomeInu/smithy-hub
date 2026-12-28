//! Smithy Hub: installs, updates, opens and removes the other apps, and itself.

mod apps;
mod backup;
mod catalog;
mod commands;
mod desktop;
mod error;
#[cfg(test)]
mod language_tests;
mod releases;
#[allow(dead_code)] // the same file in every app, which use different parts
mod suite;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

use tauri::Manager;

pub fn run() {
    // For the apps started from here, which inherit it.
    #[cfg(target_os = "linux")]
    std::env::set_var(system::NOT_AGAIN, "1");
    tauri::Builder::default()
        // First, so that a second copy ends before it does anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri::plugin::Builder::<tauri::Wry>::new("language").js_init_script(suite::language_script(commands::notes())).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            app.manage(commands::Hub::new()?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_apps,
            commands::newest,
            commands::install,
            commands::cancel,
            commands::open_app,
            commands::remove_app,
            commands::restart,
            commands::set_language,
            commands::targets,
            commands::send_files,
            commands::save_backup,
            commands::choose_backup,
            commands::look_at_backup,
            commands::restore_backup,
            commands::undo_restore,
            commands::show_backup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Smithy Hub");
}
