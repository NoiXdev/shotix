//! The Shotix desktop app: a Tauri shell over `shotix-core`.

mod commands;
// Public for tests/menu.rs, whose menu checks need the main thread.
#[doc(hidden)]
pub mod menu;
mod state;

use std::time::Duration;

use tauri::{AppHandle, Manager, RunEvent, Runtime, WindowEvent};

use state::{AppPaths, AppState};

/// How long the app waits on close for a cancelled run to shut its browser down.
const EXIT_GRACE: Duration = Duration::from_secs(5);
/// How long the app waits for runs to end when the system ends it (Quit in
/// the Dock on macOS, logout), where it cannot delay the end.
const TERMINATE_GRACE: Duration = Duration::from_millis(2500);
/// How long a close request waits for the front end to let the window close
/// (it saves pending edits first, for at most 3 s) before the app quits anyway.
const CLOSE_FALLBACK: Duration = Duration::from_secs(6);

/// Brings the main window to the front (a second launch does this).
fn focus_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Cancels any run and download, waits for them to clean up and for a save
/// in progress to finish, then exits. Does nothing once exiting.
fn quit<R: Runtime>(app: &AppHandle<R>) {
    if begin_quit(&app.state::<AppState>()) {
        tauri::async_runtime::spawn(exit_when_idle(app.clone(), |app| app.exit(0)));
    }
}

/// Marks the app as exiting and cancels runs and downloads; false when it
/// was already exiting.
fn begin_quit(state: &AppState) -> bool {
    if !state.begin_exit() {
        return false;
    }
    state.shutdown();
    true
}

/// Calls `exit` once no run, download or save is in progress, or after
/// `EXIT_GRACE`.
async fn exit_when_idle<R: Runtime>(app: AppHandle<R>, exit: impl FnOnce(&AppHandle<R>)) {
    app.state::<AppState>().wait_idle(EXIT_GRACE).await;
    exit(&app);
}

/// Quit from the menu: closes the main window, so the front end saves first
/// (see `on_close_requested`); without a window, quits directly.
fn close_main<R: Runtime>(app: &AppHandle<R>) {
    match app.get_webview_window("main") {
        Some(window) if window.close().is_ok() => {}
        _ => quit(app),
    }
}

/// The process is ending, with or without `quit()` before (on macOS, Quit
/// in the Dock or a logout goes straight to `RunEvent::Exit`).
/// Unless already exiting, cancels runs and downloads and waits for them at
/// most `limit`; then kills any browser still running, since its session will
/// never be dropped.
fn on_exit(state: &AppState, limit: Duration) {
    if begin_quit(state) {
        tauri::async_runtime::block_on(state.wait_idle(limit));
    }
    state.browsers.kill_all();
}

/// Closing the main window. The front end listens for the close request, so
/// Tauri holds the window open until it has saved pending edits and lets it
/// close; the last window gone, `ExitRequested` quits. Quitting here at once
/// could count the tasks before that save arrives. Should the front end not
/// answer within `fallback`, the app quits anyway.
fn on_close_requested<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(close_fallback(app, CLOSE_FALLBACK, |app| app.exit(0)));
}

/// The fallback of `on_close_requested`.
async fn close_fallback<R: Runtime>(
    app: AppHandle<R>,
    fallback: Duration,
    exit: impl FnOnce(&AppHandle<R>),
) {
    tokio::time::sleep(fallback).await;
    if begin_quit(&app.state::<AppState>()) {
        exit_when_idle(app, exit).await;
    }
}

pub fn run() {
    let state = AppState::new(
        AppPaths::from_env(),
        std::env::var_os("SHOTIX_CHROME").map(Into::into),
    );
    let builder = tauri::Builder::default();
    // Only macOS has an app menu; its Quit closes the window like the close button.
    #[cfg(target_os = "macos")]
    let builder = builder.menu(menu::app_menu);
    builder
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
            commands::set_always_on_top,
            commands::reveal,
            commands::open_folder,
            commands::pick_folder,
            commands::pick_url_list,
            commands::pick_browser,
            commands::export_exchange,
            commands::import_exchange,
            commands::apply_import,
            commands::check_update,
            commands::platform,
            menu::set_menu_labels,
        ])
        .on_menu_event(|app, event| {
            if event.id() == menu::QUIT_ID {
                close_main(app);
            }
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, WindowEvent::CloseRequested { .. }) {
                on_close_requested(window.app_handle());
            }
        })
        .build(tauri::generate_context!())
        .expect("cannot start Shotix")
        .run(|app, event| match event {
            // The main window closed (after the front end saved) or an exit was
            // requested: cancel runs and wait for work in progress first.
            RunEvent::ExitRequested { api, .. } if !app.state::<AppState>().is_exiting() => {
                api.prevent_exit();
                quit(app);
            }
            RunEvent::Exit => on_exit(&app.state::<AppState>(), TERMINATE_GRACE),
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use state::AppPaths;
    use tauri::test::{MockRuntime, mock_app};
    use tokio::sync::oneshot;

    fn app() -> tauri::App<MockRuntime> {
        let app = mock_app();
        app.manage(AppState::new(
            AppPaths {
                library: "/cfg/library.json".into(),
                browser_root: "/data/browser".into(),
                pictures: "/pics".into(),
            },
            None,
        ));
        app
    }

    /// An `exit` that reports through the returned receiver.
    fn exit_signal() -> (
        impl FnOnce(&AppHandle<MockRuntime>) + Send + 'static,
        oneshot::Receiver<()>,
    ) {
        let (tx, rx) = oneshot::channel();
        (
            move |_: &AppHandle<MockRuntime>| {
                let _ = tx.send(());
            },
            rx,
        )
    }

    #[tokio::test(start_paused = true)]
    async fn quit_waits_for_a_save_in_progress() {
        let app = app();
        let handle = app.handle().clone();
        let state = handle.state::<AppState>();
        let save = state.begin_task(false);
        assert!(begin_quit(&state));
        let (exit, mut exited) = exit_signal();
        let exiting = tokio::spawn(exit_when_idle(handle.clone(), exit));
        tokio::time::sleep(EXIT_GRACE / 2).await;
        assert!(
            exited.try_recv().is_err(),
            "exited before the save finished"
        );
        drop(save);
        exiting.await.unwrap();
        assert!(exited.try_recv().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn quit_gives_up_waiting_after_the_grace() {
        let app = app();
        let handle = app.handle().clone();
        let state = handle.state::<AppState>();
        let _stuck = state.begin_task(false);
        let (exit, mut exited) = exit_signal();
        let exiting = tokio::spawn(exit_when_idle(handle.clone(), exit));
        tokio::time::sleep(EXIT_GRACE - Duration::from_millis(1)).await;
        assert!(exited.try_recv().is_err());
        exiting.await.unwrap();
        assert!(exited.try_recv().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn close_request_leaves_the_front_end_time_to_save() {
        let app = app();
        let handle = app.handle().clone();
        let state = handle.state::<AppState>();
        let (exit, mut exited) = exit_signal();
        let fallback = tokio::spawn(close_fallback(handle.clone(), CLOSE_FALLBACK, exit));
        // The front end's save arrives after the close request: it is waited for.
        tokio::time::sleep(CLOSE_FALLBACK / 2).await;
        assert!(!state.is_exiting(), "quit before the front end answered");
        let save = state.begin_task(false);
        tokio::time::sleep(CLOSE_FALLBACK).await;
        assert!(state.is_exiting(), "no fallback quit");
        assert!(
            exited.try_recv().is_err(),
            "exited before the save finished"
        );
        drop(save);
        fallback.await.unwrap();
        assert!(exited.try_recv().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn fallback_quit_is_a_no_op_once_exiting() {
        let app = app();
        let handle = app.handle().clone();
        assert!(handle.state::<AppState>().begin_exit());
        let (exit, exited) = exit_signal();
        close_fallback(handle.clone(), CLOSE_FALLBACK, exit).await;
        // `exit` was dropped without being called.
        assert!(exited.await.is_err(), "quit ran twice");
    }
}
