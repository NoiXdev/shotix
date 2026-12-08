//! The Shotix desktop app: a Tauri shell over `shotix-core`.

mod commands;
mod state;

use std::time::Duration;

use tauri::{AppHandle, Manager, RunEvent, Runtime, WindowEvent};

use state::{AppPaths, AppState};

/// How long the app waits on close for a cancelled run to shut its browser down.
const EXIT_GRACE: Duration = Duration::from_secs(5);

/// Brings the main window to the front (a second launch does this).
fn focus_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Cancels any run and download, waits for them to clean up and for a save
/// in progress to finish, then exits.
fn quit<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    if !state.begin_exit() {
        return;
    }
    state.shutdown();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        app.state::<AppState>().wait_idle(EXIT_GRACE).await;
        app.exit(0);
    });
}

pub fn run() {
    let state = AppState::new(
        AppPaths::from_env(),
        std::env::var_os("SHOTIX_CHROME").map(Into::into),
    );
    tauri::Builder::default()
        // First, so a second launch exits before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::load_library,
            commands::save_library,
            commands::ensure_browser,
            commands::probe_browser,
            commands::detect_browsers,
            commands::run_shoot,
            commands::cancel_shoot,
            commands::fit_window,
            commands::reveal,
            commands::open_folder,
            commands::pick_folder,
            commands::pick_url_list,
            commands::pick_browser,
            commands::export_exchange,
            commands::import_exchange,
            commands::apply_import,
            commands::check_update,
        ])
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                quit(window.app_handle());
            }
        })
        .build(tauri::generate_context!())
        .expect("cannot start Shotix")
        .run(|app, event| {
            // Quitting from the menu (⌘Q) takes the same path as closing the window.
            if let RunEvent::ExitRequested { api, .. } = event
                && !app.state::<AppState>().is_exiting()
            {
                api.prevent_exit();
                quit(app);
            }
        });
}
