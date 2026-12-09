//! The commands the front end calls. Errors are messages for the user;
//! `ensure_browser`'s also carry a code (`SetupError`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use shotix_core::browser::{self, BrowserError, Progress};
use shotix_core::engine::{self, Job};
use shotix_core::events::{Event, Summary};
use shotix_core::exchange::{self, Conflict, ExchangeBody, ExchangeFile, ImportChoice};
use shotix_core::library::{Library, LoadOutcome};
use shotix_core::settings::Settings;
use shotix_core::update::{self, Release};
use shotix_core::urls::{parse_url, url_list_lines};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, Runtime, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tauri_plugin_opener::OpenerExt;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

/// The Tauri event that carries every engine `Event`.
pub const EVENT: &str = "shotix://event";
/// The fixed window width.
const WINDOW_WIDTH: f64 = 460.0;
/// The tallest the window gets to fit its content.
const MAX_WINDOW_HEIGHT: f64 = 1100.0;
/// At most this often a download progress event is sent.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

fn message(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn emit<R: Runtime>(app: &AppHandle<R>, event: &Event) {
    // Nothing to do when the window is already gone.
    let _ = app.emit(EVENT, event);
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LoadResult {
    pub library: Library,
    /// "fresh" | "loaded" | "recovered" | "too-new" | "recovery-failed"
    pub outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<PathBuf>,
    /// Why the library could not be read or moved aside ("recovery-failed").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Gives every settings set with an empty or relative output folder the
/// default one. Such folders come from entries without settings, which
/// deserialise to `Settings::default()` with `./shots`.
fn normalise_out(lib: &mut Library, default_out: &Path) {
    let fix = |s: &mut Settings| {
        if s.out.as_os_str().is_empty() || s.out.is_relative() {
            s.out = default_out.to_path_buf();
        }
    };
    fix(&mut lib.working.settings);
    lib.presets.iter_mut().for_each(|p| fix(&mut p.settings));
    lib.collections
        .iter_mut()
        .filter_map(|c| c.settings.as_mut())
        .for_each(fix);
}

#[tauri::command]
pub async fn load_library(state: State<'_, AppState>) -> Result<LoadResult, String> {
    let paths = state.paths.clone();
    let (mut library, outcome) =
        tokio::task::spawn_blocking(move || Library::load(&paths.library, &paths.pictures))
            .await
            .map_err(message)?;
    normalise_out(&mut library, &state.paths.default_out());
    let (outcome, moved_to, error, read_only) = match outcome {
        LoadOutcome::Fresh => ("fresh", None, None, false),
        LoadOutcome::Loaded => ("loaded", None, None, false),
        LoadOutcome::Recovered { moved_to } => ("recovered", Some(moved_to), None, false),
        LoadOutcome::TooNew { .. } => ("too-new", None, None, true),
        LoadOutcome::RecoveryFailed { error } => ("recovery-failed", None, Some(error), true),
    };
    state.set_read_only(read_only);
    state.set_library(library.clone());
    Ok(LoadResult {
        library,
        outcome,
        moved_to,
        error,
    })
}

/// Saves the library, unless this session loaded it read-only. Either way the
/// session uses it (browser setting, import check, update check). Returns
/// whether the file was written: `false` in a read-only session, which is no
/// error.
#[tauri::command]
pub async fn save_library(state: State<'_, AppState>, library: Library) -> Result<bool, String> {
    state.set_library(library.clone());
    if state.is_read_only() {
        return Ok(false);
    }
    // Counted as work in progress, so closing the app waits for the save.
    let _task = state.begin_task(false);
    let _saving = state.save_lock.lock().await;
    let path = state.paths.library.clone();
    tokio::task::spawn_blocking(move || library.save(&path))
        .await
        .map_err(message)?
        .map_err(|e| format!("cannot save the library: {e}"))?;
    Ok(true)
}

/// Turns download progress into `browser-download` events: at most one every
/// `PROGRESS_INTERVAL`, and the last progress always (see `finish`).
struct ProgressEvents<F: Fn(Progress)> {
    send: F,
    /// When an event was last sent, and the progress not sent since.
    state: Mutex<(Option<Instant>, Option<Progress>)>,
}

impl<F: Fn(Progress)> ProgressEvents<F> {
    fn new(send: F) -> Self {
        ProgressEvents {
            send,
            state: Mutex::new((None, None)),
        }
    }

    fn on(&self, p: Progress) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let done = p.total.is_some_and(|t| p.received >= t);
        if !done && state.0.is_some_and(|t| t.elapsed() < PROGRESS_INTERVAL) {
            state.1 = Some(p);
            return;
        }
        *state = (Some(Instant::now()), None);
        (self.send)(p);
    }

    /// Sends the last progress if it was held back.
    fn finish(&self) {
        let held = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .1
            .take();
        if let Some(p) = held {
            (self.send)(p);
        }
    }
}

/// The browser for runs, the same for `ensure_browser` and `run_shoot`: the
/// configured one (`SHOTIX_CHROME`, then the library setting) when it exists,
/// otherwise the built-in one, downloaded first if needed (with
/// `browser-download` events).
async fn resolve_browser<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    cancel: &CancellationToken,
) -> Result<PathBuf, BrowserError> {
    if let Some(path) = state.configured_browser().filter(|p| p.is_file()) {
        return Ok(path);
    }
    let events = ProgressEvents::new(|p: Progress| {
        emit(
            app,
            &Event::BrowserDownload {
                received: p.received,
                total: p.total,
            },
        )
    });
    let result = browser::ensure_builtin(
        state.browser_root(),
        &state.download_base,
        |p| events.on(p),
        cancel,
    )
    .await;
    events.finish();
    result
}

fn provide_error(e: BrowserError) -> String {
    format!("cannot provide the browser: {e}")
}

/// Why `ensure_browser` failed: `code` tells a cancel (`"cancelled"`, the
/// app is closing) from a failure (`"failed"`); `message` is for the user.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct SetupError {
    pub code: &'static str,
    pub message: String,
}

fn setup_error(e: BrowserError) -> SetupError {
    let code = match e {
        BrowserError::Cancelled => "cancelled",
        _ => "failed",
    };
    SetupError {
        code,
        message: provide_error(e),
    }
}

#[tauri::command]
pub async fn ensure_browser<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<String, SetupError> {
    let task = state.begin_task(false);
    let path = resolve_browser(&app, &state, &task.token)
        .await
        .map_err(setup_error)?;
    Ok(path.to_string_lossy().into_owned())
}

/// A browser bundle picked on macOS (`X.app`) means its executable.
fn app_bundle_executable(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|e| e == "app")
        && let Some(stem) = path.file_stem()
    {
        let exe = path.join("Contents/MacOS").join(stem);
        if exe.is_file() {
            return exe;
        }
    }
    path
}

#[tauri::command]
pub async fn probe_browser(path: String) -> Result<String, String> {
    browser::probe_version(Path::new(&path))
        .await
        .map_err(message)
}

#[tauri::command]
pub async fn detect_browsers() -> Result<Vec<String>, String> {
    let found = tokio::task::spawn_blocking(browser::detect_installed)
        .await
        .map_err(message)?;
    Ok(found
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect())
}

/// The settings a run uses: valid, with a leading `~` of the output folder
/// expanded. The folder must then be a full path, since the app's working
/// directory is no place the user chose.
fn run_settings(mut settings: Settings) -> Result<Settings, String> {
    settings.validate()?;
    if settings.out.as_os_str().to_string_lossy().trim().is_empty() {
        return Err("no output folder given".into());
    }
    settings.expand_out_home();
    if !settings.out.is_absolute() {
        return Err(format!(
            "the output folder must be a full path, such as ~/Pictures/Shotix: {}",
            settings.out.display()
        ));
    }
    Ok(settings)
}

/// The URLs a run captures: every entry not blank is a URL. Unlike the CLI,
/// the app never reads an entry as a file: a list is loaded into the field
/// first, so nothing in a collection (an import included) reads local files.
fn run_urls(inputs: &[String]) -> Result<Vec<url::Url>, String> {
    inputs
        .iter()
        .filter(|u| !u.trim().is_empty())
        .map(|u| parse_url(u).map_err(message))
        .collect()
}

/// Captures `urls` with `settings`, sending every engine event. One run at a
/// time: a second one fails with "busy".
#[tauri::command]
pub async fn run_shoot<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    urls: Vec<String>,
    settings: Settings,
    name: Option<String>,
) -> Result<Summary, String> {
    let settings = run_settings(settings)?;
    let urls = run_urls(&urls)?;
    if urls.is_empty() {
        // Nothing to capture: no reason to provide a browser.
        return Err("no URL given".into());
    }
    let run = state.begin_run()?;

    let browser = match resolve_browser(&app, &state, &run.token).await {
        Ok(path) => path,
        // Cancelled (or closed) while the browser was downloaded: the run
        // ends aborted, as the engine ends one cancelled later.
        Err(_) if run.token.is_cancelled() => {
            let summary = unstarted_summary(urls.len(), &settings);
            emit(&app, &Event::End(summary.clone()));
            return Ok(summary);
        }
        Err(e) => {
            let message = provide_error(e);
            emit(
                &app,
                &Event::Fatal {
                    message: message.clone(),
                },
            );
            return Err(message);
        }
    };
    engine::shoot_recorded(
        Job {
            urls,
            settings,
            name,
        },
        &browser,
        |event| emit(&app, &event),
        run.token.clone(),
        &state.browsers,
    )
    .await
    .map_err(message)
}

/// The summary of a run aborted before its first shot.
fn unstarted_summary(urls: usize, settings: &Settings) -> Summary {
    let out = &settings.out;
    Summary {
        total: urls * settings.sizes.len() * settings.themes.len(),
        done: 0,
        failed: 0,
        out: std::path::absolute(out).unwrap_or_else(|_| out.clone()),
        aborted: true,
    }
}

/// Keeps the main window above other windows, or not.
#[tauri::command]
pub async fn set_always_on_top<R: Runtime>(app: AppHandle<R>, on: bool) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "no main window".to_string())?;
    window.set_always_on_top(on).map_err(message)
}

#[tauri::command]
pub async fn cancel_shoot(state: State<'_, AppState>) -> Result<(), String> {
    state.cancel_run();
    Ok(())
}

/// The window height that shows `content` px of web content, up to
/// `MAX_WINDOW_HEIGHT`. Of a window `inner` px high, only `viewport` px show
/// the web view: on macOS the title bar lies over the rest.
fn fitted_height(content: f64, viewport: f64, inner: f64) -> f64 {
    (content + (inner - viewport).max(0.0)).min(MAX_WINDOW_HEIGHT)
}

/// Fits the window height to `height` px of content; `viewport` is the
/// height of the web view the content sees now (`window.innerHeight`).
#[tauri::command]
pub async fn fit_window<R: Runtime>(
    window: WebviewWindow<R>,
    height: f64,
    viewport: f64,
) -> Result<(), String> {
    if !(height.is_finite() && height > 0.0) {
        return Err(format!("invalid window height {height}"));
    }
    if !(viewport.is_finite() && viewport > 0.0) {
        return Err(format!("invalid viewport height {viewport}"));
    }
    let scale = window.scale_factor().map_err(message)?;
    let inner = window
        .inner_size()
        .map_err(message)?
        .to_logical::<f64>(scale);
    window
        .set_size(LogicalSize::new(
            WINDOW_WIDTH,
            fitted_height(height, viewport, inner.height),
        ))
        .map_err(message)
}

/// True for a macOS bundle: a folder whose name ends in `.app`, `.bundle` or
/// `.framework`, in any case. Opening one runs or loads its code.
fn is_bundle(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["app", "bundle", "framework"]
                .iter()
                .any(|bundle| ext.eq_ignore_ascii_case(bundle))
        })
}

/// `path` when it exists, and is a folder (not a bundle) if `folder` is set.
/// Opening anything else could start a program (`X.app`, a script).
fn existing(path: &str, folder: bool) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()));
    }
    if folder && !path.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    if folder && is_bundle(&path) {
        return Err(format!(
            "{} is an app or bundle, not a folder",
            path.display()
        ));
    }
    Ok(path)
}

/// Shows an existing file or folder in the file manager.
#[tauri::command]
pub async fn reveal<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    let path = existing(&path, false)?;
    app.opener().reveal_item_in_dir(path).map_err(message)
}

/// Opens an existing folder in the file manager.
#[tauri::command]
pub async fn open_folder<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    let path = existing(&path, true)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(message)
}

/// Waits for a dialog that reports its result to a callback.
async fn dialog_result<T: Send + 'static>(
    show: impl FnOnce(Box<dyn FnOnce(Option<T>) + Send>),
) -> Option<T> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    show(Box::new(move |result| {
        let _ = tx.send(result);
    }));
    rx.await.ok().flatten()
}

/// A file dialog owned by `window`, so it stays above the window, even one
/// kept on top of all others.
fn file_dialog<R: Runtime>(window: &WebviewWindow<R>) -> FileDialogBuilder<R> {
    window.dialog().file().set_parent(window)
}

fn into_path(p: FilePath) -> Result<PathBuf, String> {
    p.into_path().map_err(message)
}

#[tauri::command]
pub async fn pick_folder<R: Runtime>(window: WebviewWindow<R>) -> Result<Option<String>, String> {
    let picked = dialog_result(|done| file_dialog(&window).pick_folder(done)).await;
    picked
        .map(|p| into_path(p).map(|p| p.to_string_lossy().into_owned()))
        .transpose()
}

/// The entries of a URL list file, as the CLI reads them: one per line,
/// without blank lines and `#` comments.
async fn read_url_list(path: &Path) -> Result<Vec<String>, String> {
    let text = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Ok(url_list_lines(&text))
}

/// A text file of URLs; returns its entries. `filter_name` names the
/// dialog's `.txt` filter in the UI language.
#[tauri::command]
pub async fn pick_url_list<R: Runtime>(
    window: WebviewWindow<R>,
    filter_name: String,
) -> Result<Option<Vec<String>>, String> {
    let picked = dialog_result(|done| {
        file_dialog(&window)
            .add_filter(filter_name, &["txt"])
            .pick_file(done)
    })
    .await;
    let Some(path) = picked.map(into_path).transpose()? else {
        return Ok(None);
    };
    read_url_list(&path).await.map(Some)
}

#[tauri::command]
pub async fn pick_browser<R: Runtime>(window: WebviewWindow<R>) -> Result<Option<String>, String> {
    let picked = dialog_result(|done| file_dialog(&window).pick_file(done)).await;
    Ok(picked
        .map(into_path)
        .transpose()?
        .map(|p| app_bundle_executable(p).to_string_lossy().into_owned()))
}

/// `<name>.shotix.json`, with characters that file systems reject replaced.
fn exchange_file_name(file: &ExchangeFile) -> String {
    let name = match &file.body {
        ExchangeBody::Collection { name, .. } | ExchangeBody::Preset { name, .. } => name,
    };
    let safe: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let safe = safe.trim_start_matches('.');
    let stem = if safe.is_empty() { "shotix" } else { safe };
    format!("{stem}.shotix.json")
}

/// What an export writes: a collection or a preset of the library.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ExportKind {
    Collection,
    Preset,
}

/// The exchange file for the item `id` of `lib`. The core builds it, so the
/// machine-specific output folder is never written.
fn export_file(lib: &Library, kind: ExportKind, id: &str) -> Result<ExchangeFile, String> {
    match kind {
        ExportKind::Collection => exchange::export_collection(lib, id)
            .ok_or_else(|| format!("no collection with the id {id}")),
        ExportKind::Preset => {
            exchange::export_preset(lib, id).ok_or_else(|| format!("no preset with the id {id}"))
        }
    }
}

/// Asks where to save the collection or preset `id` of `library` as an
/// exchange file; false when the dialog was cancelled.
#[tauri::command]
pub async fn export_exchange<R: Runtime>(
    window: WebviewWindow<R>,
    library: Library,
    kind: ExportKind,
    id: String,
) -> Result<bool, String> {
    let file = export_file(&library, kind, &id)?;
    let picked = dialog_result(|done| {
        file_dialog(&window)
            .set_file_name(exchange_file_name(&file))
            .add_filter("Shotix", &["json"])
            .save_file(done)
    })
    .await;
    let Some(path) = picked.map(into_path).transpose()? else {
        return Ok(false);
    };
    tokio::task::spawn_blocking(move || exchange::write_exchange(&path, &file))
        .await
        .map_err(message)?
        .map_err(|e| format!("cannot save the file: {e}"))?;
    Ok(true)
}

#[derive(Serialize, Debug)]
pub struct ImportResult {
    pub file: ExchangeFile,
    pub conflict: Conflict,
}

/// Asks for an exchange file and reports what it would collide with in the
/// session's library.
#[tauri::command]
pub async fn import_exchange<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
) -> Result<Option<ImportResult>, String> {
    let picked = dialog_result(|done| {
        file_dialog(&window)
            .add_filter("Shotix", &["json"])
            .pick_file(done)
    })
    .await;
    let Some(path) = picked.map(into_path).transpose()? else {
        return Ok(None);
    };
    let file = tokio::task::spawn_blocking(move || exchange::read_exchange(&path))
        .await
        .map_err(message)?
        .map_err(message)?;
    let conflict = exchange::check_import(&state.library(), &file);
    Ok(Some(ImportResult { file, conflict }))
}

/// Applies an import to `library` and returns it; the imported settings get
/// the default output folder. `link` links a collection whose name and
/// preset name both clash to that preset (`apply_import_linking`).
#[tauri::command]
pub async fn apply_import(
    state: State<'_, AppState>,
    mut library: Library,
    file: ExchangeFile,
    choice: ImportChoice,
    link: bool,
) -> Result<Library, String> {
    exchange::apply_import_linking(&mut library, file, choice, link, &state.paths.default_out())
        .map_err(message)?;
    Ok(library)
}

/// The latest release when the user should hear about it; failures are silent.
async fn update_to_notify(endpoint: &str, current: &str, lib: &Library) -> Option<Release> {
    if !lib.update_check {
        return None;
    }
    let latest = update::fetch_latest(endpoint, current).await.ok()?;
    update::should_notify(
        current,
        &latest,
        lib.dismissed_update.as_deref(),
        lib.update_check,
    )
    .then_some(latest)
}

/// The system the app runs on (`windows`, `macos`, `linux`, …), whose path
/// rules the front end's output-folder check follows (see `run_settings`).
#[tauri::command]
pub fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
pub async fn check_update(state: State<'_, AppState>) -> Result<Option<Release>, String> {
    Ok(update_to_notify(
        update::LATEST_ENDPOINT,
        env!("CARGO_PKG_VERSION"),
        &state.library(),
    )
    .await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppPaths;
    // Only the unix-only tests need these.
    #[cfg(unix)]
    use shotix_core::browser::{CHROME_VERSION, Platform};
    use shotix_core::library::BrowserChoice;
    use shotix_core::settings::Theme;
    use tauri::test::{MockRuntime, mock_app};
    use tauri::{App, Listener, Manager};

    fn paths(root: &Path) -> AppPaths {
        AppPaths {
            library: root.join("config/library.json"),
            browser_root: root.join("data/browser"),
            pictures: root.join("pics"),
        }
    }

    fn app_with(root: &Path, chrome: Option<PathBuf>) -> App<MockRuntime> {
        let app = mock_app();
        app.manage(AppState::new(paths(root), chrome));
        app
    }

    fn settings(out: &Path) -> Settings {
        Settings {
            sizes: vec!["400x600".into()],
            themes: vec![Theme::Light],
            out: out.to_path_buf(),
            ..Settings::default()
        }
    }

    #[test]
    fn unstarted_summary_reports_the_base_folder_and_creates_none() {
        let root = tempfile::tempdir().unwrap();
        let out = root.path().join("shots");
        let settings = Settings {
            subfolder: true,
            ..settings(&out)
        };
        let summary = unstarted_summary(2, &settings);
        assert!(summary.aborted);
        assert_eq!(summary.total, 2);
        assert_eq!(summary.out, out);
        assert!(!out.exists(), "no folder is created");
    }

    #[tokio::test]
    async fn run_shoot_rejects_second_run() {
        let root = tempfile::tempdir().unwrap();
        // A stand-in browser: should the busy check ever fail, the run fails
        // fast on it instead of downloading the real one.
        let chrome = root.path().join("not-a-browser");
        std::fs::write(&chrome, b"").unwrap();
        let app = app_with(root.path(), Some(chrome));
        let state = app.state::<AppState>();
        let first = state.begin_run().unwrap();
        let second = run_shoot(
            app.handle().clone(),
            app.state(),
            vec!["https://a.test/".into()],
            settings(&root.path().join("out")),
            None,
        )
        .await;
        assert_eq!(second, Err("busy".to_string()));
        assert!(!first.token.is_cancelled(), "the first run goes on");
    }

    #[tokio::test]
    async fn run_shoot_rejects_invalid_settings() {
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let bad = Settings {
            dpr: 0.0,
            ..settings(root.path())
        };
        let e = run_shoot(app.handle().clone(), app.state(), vec![], bad, None)
            .await
            .unwrap_err();
        assert!(e.contains("pixel ratio"), "{e}");
        let e = run_shoot(
            app.handle().clone(),
            app.state(),
            vec!["https://exa mple.test/".into()],
            settings(root.path()),
            None,
        )
        .await
        .unwrap_err();
        assert!(e.contains("invalid URL"), "{e}");
        let e = run_shoot(
            app.handle().clone(),
            app.state(),
            vec!["  ".into()],
            settings(root.path()),
            None,
        )
        .await
        .unwrap_err();
        assert_eq!(e, "no URL given");
        assert!(!root.path().join("data/browser").exists(), "no download");
    }

    #[test]
    fn output_folders_must_be_absolute_after_expanding_the_home_folder() {
        let home = dirs::home_dir().expect("a home folder");
        let resolved = |out: &str| {
            run_settings(Settings {
                out: out.into(),
                ..settings(Path::new("/"))
            })
            .map(|s| s.out)
        };
        assert_eq!(resolved("~/Desktop/shots"), Ok(home.join("Desktop/shots")));
        assert_eq!(resolved("~"), Ok(home));
        let absolute = std::env::temp_dir().join("shots");
        assert_eq!(resolved(absolute.to_str().unwrap()), Ok(absolute));
        assert_eq!(resolved(""), Err("no output folder given".to_string()));
        assert_eq!(resolved("  "), Err("no output folder given".to_string()));
        for relative in ["shots", "./shots", "~other/shots"] {
            let e = resolved(relative).unwrap_err();
            assert!(e.contains("full path") && e.contains(relative), "{e}");
        }
    }

    #[test]
    fn output_folders_the_ui_accepts_on_this_system_are_the_ones_runs_accept() {
        // The front end checks the same paths with `isFullPath` for each
        // system (src/lib/library.test.ts).
        let rules: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/full-paths.json")).unwrap();
        let style = if cfg!(windows) { "windows" } else { "unix" };
        let paths = |kind: &str| -> Vec<String> {
            serde_json::from_value(rules[style][kind].clone()).unwrap()
        };
        let accepts = |out: &str| {
            run_settings(Settings {
                out: out.into(),
                ..settings(Path::new("/"))
            })
            .is_ok()
        };
        for out in paths("accepted") {
            assert!(accepts(&out), "{style}: {out}");
        }
        for out in paths("rejected") {
            assert!(!accepts(&out), "{style}: {out}");
        }
    }

    #[test]
    fn platform_names_the_system() {
        assert_eq!(platform(), std::env::consts::OS);
    }

    #[test]
    fn run_inputs_are_urls_never_files() {
        let root = tempfile::tempdir().unwrap();
        let list = root.path().join("list.txt");
        std::fs::write(&list, "https://from-the-file.test/\n").unwrap();
        let urls = run_urls(&[
            " https://a.test/ ".into(),
            "".into(),
            "b.test/x".into(),
            list.to_string_lossy().into_owned(),
        ])
        .unwrap();
        let urls: Vec<&str> = urls.iter().map(|u| u.as_str()).collect();
        assert_eq!(urls.len(), 3, "{urls:?}");
        assert_eq!(urls[..2], ["https://a.test/", "https://b.test/x"]);
        assert!(!urls[2].contains("from-the-file"), "{urls:?}");
        let e = run_urls(&["exa mple.test".into()]).unwrap_err();
        assert!(e.contains("invalid URL"), "{e}");
    }

    #[tokio::test]
    async fn url_lists_are_read_like_the_cli_reads_them() {
        let root = tempfile::tempdir().unwrap();
        let list = root.path().join("list.txt");
        std::fs::write(
            &list,
            "\u{feff}# Staging\r\nhttps://a.test/\r\n\r\n  b.test/x  \r\n# done\r\n",
        )
        .unwrap();
        assert_eq!(
            read_url_list(&list).await.unwrap(),
            ["https://a.test/", "b.test/x"]
        );
        let e = read_url_list(&root.path().join("gone.txt"))
            .await
            .unwrap_err();
        assert!(e.contains("gone.txt"), "{e}");
    }

    #[tokio::test]
    async fn run_shoot_rejects_a_relative_output_folder() {
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let e = run_shoot(
            app.handle().clone(),
            app.state(),
            vec!["https://a.test/".into()],
            Settings {
                out: "shots".into(),
                ..settings(root.path())
            },
            None,
        )
        .await
        .unwrap_err();
        assert!(e.contains("full path"), "{e}");
        assert!(!root.path().join("data/browser").exists(), "no download");
    }

    fn library_file(root: &Path) -> PathBuf {
        let path = paths(root).library;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        path
    }

    #[tokio::test]
    async fn save_refused_after_too_new_load() {
        let root = tempfile::tempdir().unwrap();
        let path = library_file(root.path());
        std::fs::write(&path, r#"{"schema":99}"#).unwrap();
        let app = app_with(root.path(), None);
        let loaded = load_library(app.state()).await.unwrap();
        assert_eq!(loaded.outcome, "too-new");
        let mut lib = loaded.library;
        lib.browser = BrowserChoice::Custom {
            path: "/own/chrome".into(),
        };
        let wrote = save_library(app.state(), lib.clone()).await;
        assert_eq!(wrote, Ok(false));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"schema":99}"#);
        // The session still uses the edited library.
        assert_eq!(app.state::<AppState>().library(), lib);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn save_refused_after_recovery_failed_load() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let path = library_file(root.path());
        std::fs::write(&path, r#"{"schema":1,"language":"pl"}"#).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&path).is_ok() {
            // Running as root: permissions do not apply.
            return;
        }
        let app = app_with(root.path(), None);
        let loaded = load_library(app.state()).await.unwrap();
        let mut lib = loaded.library;
        lib.browser = BrowserChoice::Custom {
            path: "/own/chrome".into(),
        };
        let wrote = save_library(app.state(), lib.clone()).await;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(loaded.outcome, "recovery-failed");
        assert!(loaded.error.is_some());
        assert_eq!(wrote, Ok(false));
        // The session still uses the edited library.
        assert_eq!(app.state::<AppState>().library(), lib);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"schema":1,"language":"pl"}"#
        );
    }

    #[tokio::test]
    async fn load_then_save_round_trips() {
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let loaded = load_library(app.state()).await.unwrap();
        assert_eq!(loaded.outcome, "fresh");
        let mut lib = loaded.library;
        lib.language = Some("fr".into());
        assert_eq!(save_library(app.state(), lib).await, Ok(true));
        let again = load_library(app.state()).await.unwrap();
        assert_eq!(again.outcome, "loaded");
        assert_eq!(again.library.language.as_deref(), Some("fr"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn concurrent_saves_all_succeed() {
        // Saves share one temporary file, so they must not overlap.
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let base = load_library(app.state()).await.unwrap().library;
        let mut saves = tokio::task::JoinSet::new();
        for i in 0..20 {
            let mut lib = base.clone();
            lib.dismissed_update = Some(format!("1.0.{i}"));
            let handle = app.handle().clone();
            saves.spawn(async move { save_library(handle.state(), lib).await });
        }
        while let Some(result) = saves.join_next().await {
            result.unwrap().unwrap();
        }
        let saved = load_library(app.state()).await.unwrap();
        assert_eq!(saved.outcome, "loaded");
        assert!(saved.library.dismissed_update.is_some());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn exit_waits_for_a_save_in_progress() {
        // `quit()` exits once `wait_idle` returns; a save under way must hold it.
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let state = app.state::<AppState>();
        let slow_disk = state.save_lock.lock().await;
        let handle = app.handle().clone();
        let save = tokio::spawn(async move {
            let lib = Library::default_for(Path::new("/pics"));
            save_library(handle.state(), lib).await
        });
        // The save counts as work once it began; the held lock then stops it.
        tokio::time::timeout(Duration::from_secs(5), state.wait_busy())
            .await
            .expect("the save begins");
        assert!(
            !state.wait_idle(Duration::from_millis(100)).await,
            "idle while a save is under way"
        );
        drop(slow_disk);
        assert!(state.wait_idle(Duration::from_secs(5)).await);
        save.await.unwrap().unwrap();
        assert!(paths(root.path()).library.is_file());
    }

    #[tokio::test]
    async fn load_result_json_shape() {
        let root = tempfile::tempdir().unwrap();
        let path = library_file(root.path());
        std::fs::write(&path, "{broken").unwrap();
        let app = app_with(root.path(), None);
        let loaded = load_library(app.state()).await.unwrap();
        let v = serde_json::to_value(&loaded).unwrap();
        assert_eq!(v["outcome"], "recovered");
        assert!(
            v["movedTo"]
                .as_str()
                .unwrap()
                .contains("library.json.broken-")
        );
        assert!(v.get("error").is_none());
        assert_eq!(v["library"]["schema"], 1);
    }

    #[tokio::test]
    async fn relative_and_empty_output_folders_are_normalised_on_load() {
        let root = tempfile::tempdir().unwrap();
        let path = library_file(root.path());
        // A full path on this platform: on Windows, "/abs/out" has no drive
        // and counts as relative.
        let abs_out = root.path().join("abs/out");
        let json = serde_json::json!({
            "schema": 1,
            "presets": [{"id": "p", "name": "P"}],
            "collections": [
                {"id": "c1", "name": "C1", "settings": {"out": ""}},
                {"id": "c2", "name": "C2", "settings": {"out": abs_out}},
                {"id": "c3", "name": "C3", "presetId": "p"}
            ],
            "working": {"urls": "", "settings": {"out": "rel/dir"}}
        });
        std::fs::write(&path, json.to_string()).unwrap();
        let app = app_with(root.path(), None);
        let lib = load_library(app.state()).await.unwrap().library;
        let default_out = root.path().join("pics/Shotix");
        assert_eq!(lib.working.settings.out, default_out);
        assert_eq!(lib.presets[0].settings.out, default_out);
        let outs: Vec<_> = lib
            .collections
            .iter()
            .map(|c| c.settings.as_ref().map(|s| s.out.clone()))
            .collect();
        assert_eq!(outs, [Some(default_out), Some(abs_out), None]);
    }

    #[tokio::test]
    async fn apply_import_uses_the_default_output_folder() {
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let lib = Library::default_for(&root.path().join("pics"));
        let file: ExchangeFile = serde_json::from_value(serde_json::json!({
            "schema": 1, "kind": "preset", "name": "Imported",
            "settings": {"dpr": 2, "out": "/somewhere/else"}
        }))
        .unwrap();
        let lib = apply_import(app.state(), lib, file, ImportChoice::KeepBoth, false)
            .await
            .unwrap();
        let p = lib.find_preset_by_name("Imported").unwrap();
        assert_eq!(p.settings.out, root.path().join("pics/Shotix"));
        assert_eq!(p.settings.dpr, 2.0);
    }

    #[tokio::test]
    async fn apply_import_links_the_existing_preset_on_request() {
        use shotix_core::library::Collection;
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let mut lib = Library::default_for(&root.path().join("pics"));
        lib.collections.push(Collection {
            id: "c1".into(),
            name: "Shop".into(),
            urls: vec![],
            settings: Some(Settings::default()),
            preset_id: None,
        });
        let file: ExchangeFile = serde_json::from_value(serde_json::json!({
            "schema": 1, "kind": "collection", "name": "Shop",
            "urls": ["https://a.test/"], "settings": {}, "presetName": "Standard"
        }))
        .unwrap();
        let conflict = exchange::check_import(&lib, &file);
        assert_eq!(
            serde_json::to_value(&conflict).unwrap(),
            serde_json::json!({"kind": "collection-name-exists", "collectionId": "c1", "presetId": "standard"})
        );
        let lib = apply_import(app.state(), lib, file, ImportChoice::Replace, true)
            .await
            .unwrap();
        let c = lib.find_collection_by_name("Shop").unwrap();
        assert_eq!(c.settings, None);
        assert_eq!(c.preset_id.as_deref(), Some("standard"));
    }

    #[test]
    fn exported_files_never_carry_the_output_folder() {
        use shotix_core::library::Collection;
        let root = tempfile::tempdir().unwrap();
        let pics = root.path().join("pics");
        let mut lib = Library::default_for(&pics);
        lib.collections.push(Collection {
            id: "linked".into(),
            name: "Linked".into(),
            urls: vec!["https://example.com/".into()],
            settings: None,
            preset_id: Some("standard".into()),
        });
        lib.collections.push(Collection {
            id: "own".into(),
            name: "Own".into(),
            urls: vec!["https://example.com/".into()],
            settings: Some(settings(&pics.join("own"))),
            preset_id: None,
        });
        let cases = [
            (ExportKind::Collection, "linked"),
            (ExportKind::Collection, "own"),
            (ExportKind::Preset, "standard"),
        ];
        for (kind, id) in cases {
            let file = export_file(&lib, kind, id).unwrap();
            let path = root.path().join(format!("{id}.shotix.json"));
            exchange::write_exchange(&path, &file).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            let v: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert!(v["settings"].is_object(), "{text}");
            assert!(v["settings"].get("out").is_none(), "{text}");
            assert!(!text.contains("\"out\""), "{text}");
            assert!(!text.contains(pics.to_str().unwrap()), "{text}");
        }
        assert_eq!(
            export_file(&lib, ExportKind::Collection, "standard").unwrap_err(),
            "no collection with the id standard"
        );
        assert_eq!(
            export_file(&lib, ExportKind::Preset, "gone").unwrap_err(),
            "no preset with the id gone"
        );
        // The front end names the kind in lowercase.
        let kinds: Vec<ExportKind> =
            serde_json::from_value(serde_json::json!(["collection", "preset"])).unwrap();
        assert_eq!(kinds, [ExportKind::Collection, ExportKind::Preset]);
    }

    #[test]
    fn exchange_file_names_are_safe() {
        let file = |name: &str| ExchangeFile {
            schema: 1,
            body: ExchangeBody::Preset {
                name: name.into(),
                settings: Settings::default(),
            },
        };
        assert_eq!(
            exchange_file_name(&file("Team sites")),
            "Team sites.shotix.json"
        );
        assert_eq!(exchange_file_name(&file("a/b:c")), "a-b-c.shotix.json");
        assert_eq!(exchange_file_name(&file("  ")), "shotix.shotix.json");
        assert_eq!(exchange_file_name(&file("..")), "shotix.shotix.json");
    }

    #[tokio::test]
    async fn reveal_and_open_folder_check_the_path_first() {
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let file = root.path().join("shot.png");
        std::fs::write(&file, b"").unwrap();
        let gone = root.path().join("gone.png");
        let text = |p: &Path| p.to_string_lossy().into_owned();

        let e = reveal(app.handle().clone(), text(&gone)).await.unwrap_err();
        assert_eq!(e, format!("{} does not exist", gone.display()));
        let e = open_folder(app.handle().clone(), text(&file))
            .await
            .unwrap_err();
        assert_eq!(e, format!("{} is not a folder", file.display()));
        let e = open_folder(app.handle().clone(), text(&gone))
            .await
            .unwrap_err();
        assert_eq!(e, format!("{} does not exist", gone.display()));

        // What passes the check (not opened here: that would open a window).
        assert_eq!(existing(&text(&file), false), Ok(file.clone()));
        assert_eq!(existing(&text(root.path()), false), Ok(root.path().into()));
        assert_eq!(existing(&text(root.path()), true), Ok(root.path().into()));
    }

    #[tokio::test]
    async fn open_folder_refuses_bundles() {
        // A bundle is a folder on disk, but opening it starts the program.
        let root = tempfile::tempdir().unwrap();
        let app = app_with(root.path(), None);
        let text = |p: &Path| p.to_string_lossy().into_owned();
        for name in [
            "Evil.app",
            "Plug.bundle",
            "Kit.framework",
            "LOUD.APP",
            "x.Bundle",
        ] {
            let bundle = root.path().join(name);
            std::fs::create_dir(&bundle).unwrap();
            let e = open_folder(app.handle().clone(), text(&bundle))
                .await
                .unwrap_err();
            assert_eq!(
                e,
                format!("{} is an app or bundle, not a folder", bundle.display())
            );
            // Showing it in the file manager starts nothing.
            assert_eq!(existing(&text(&bundle), false), Ok(bundle.clone()));
        }
        // Only the name's extension counts.
        for name in ["app", "shots.application", "my.app.d"] {
            let dir = root.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            assert_eq!(existing(&text(&dir), true), Ok(dir.clone()), "{name}");
        }
    }

    #[test]
    fn the_window_grows_by_what_covers_the_web_view() {
        // macOS: the title bar covers the top 32 px of the 600 px window.
        assert_eq!(fitted_height(572.0, 568.0, 600.0), 604.0);
        // Nothing covers the web view.
        assert_eq!(fitted_height(572.0, 600.0, 600.0), 572.0);
        // Never shrunk by a web view taller than the window.
        assert_eq!(fitted_height(572.0, 610.0, 600.0), 572.0);
        assert_eq!(fitted_height(1080.0, 568.0, 600.0), MAX_WINDOW_HEIGHT);
    }

    #[test]
    fn macos_app_bundles_resolve_to_their_executable() {
        let root = tempfile::tempdir().unwrap();
        let bundle = root.path().join("Chromium.app");
        let exe = bundle.join("Contents/MacOS/Chromium");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();
        assert_eq!(app_bundle_executable(bundle), exe);
        let other = root.path().join("chrome");
        assert_eq!(app_bundle_executable(other.clone()), other);
    }

    /// A browser that exits at once with an error: launching it fails fast.
    #[cfg(unix)]
    fn failing_browser(path: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_path_buf()
    }

    /// The browsers `ensure_browser` and `run_shoot` use. The run fails to
    /// launch the stand-in browser, and its error names the path it used.
    #[cfg(unix)]
    async fn chosen_browsers(app: &App<MockRuntime>, root: &Path) -> (PathBuf, String) {
        let ensured = ensure_browser(app.handle().clone(), app.state())
            .await
            .unwrap();
        let run_error = run_shoot(
            app.handle().clone(),
            app.state(),
            vec!["https://a.test/".into()],
            settings(&root.join("out")),
            None,
        )
        .await
        .unwrap_err();
        (PathBuf::from(ensured), run_error)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn ensure_browser_and_run_shoot_use_an_existing_configured_browser() {
        let root = tempfile::tempdir().unwrap();
        let chrome = failing_browser(&root.path().join("my-chrome"));
        let app = app_with(root.path(), Some(chrome.clone()));
        let (ensured, run_error) = chosen_browsers(&app, root.path()).await;
        assert_eq!(ensured, chrome);
        assert!(
            run_error.contains(&format!("cannot start browser {}", chrome.display())),
            "{run_error}"
        );
        assert!(!root.path().join("data/browser").exists(), "no download");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_missing_configured_browser_falls_back_to_the_builtin_one() {
        let root = tempfile::tempdir().unwrap();
        // Installed already, so nothing is downloaded.
        let builtin = failing_browser(
            &paths(root.path())
                .browser_root
                .join(CHROME_VERSION)
                .join(Platform::current().unwrap().executable()),
        );
        let app = app_with(root.path(), Some(root.path().join("gone/chrome")));
        let (ensured, run_error) = chosen_browsers(&app, root.path()).await;
        assert_eq!(ensured, builtin);
        assert!(
            run_error.contains(&format!("cannot start browser {}", builtin.display())),
            "{run_error}"
        );
    }

    #[test]
    fn a_cancelled_browser_set_up_has_its_own_code() {
        let json = |e: BrowserError| serde_json::to_value(setup_error(e)).unwrap();
        assert_eq!(
            json(BrowserError::Cancelled),
            serde_json::json!({"code": "cancelled", "message": "cannot provide the browser: download cancelled"})
        );
        assert_eq!(
            json(BrowserError::Status(404)),
            serde_json::json!({"code": "failed", "message": "cannot provide the browser: download failed with HTTP status 404"})
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_browser_cancelled_by_the_close_reports_the_cancel_code() {
        let root = tempfile::tempdir().unwrap();
        let mut state = AppState::new(paths(root.path()), None);
        state.download_base = stalling_download().await;
        let app = mock_app();
        app.manage(state);
        let handle = app.handle().clone();
        let ensure =
            tokio::spawn(async move { ensure_browser(handle.clone(), handle.state()).await });
        let state = app.state::<AppState>();
        tokio::time::timeout(Duration::from_secs(5), state.wait_busy())
            .await
            .expect("the set-up begins");
        state.shutdown();
        let e = tokio::time::timeout(Duration::from_secs(5), ensure)
            .await
            .expect("the set-up ends soon after the close")
            .unwrap()
            .unwrap_err();
        assert_eq!(e.code, "cancelled");
    }

    #[test]
    fn download_progress_is_throttled_but_the_last_is_always_sent() {
        let sent = Mutex::new(Vec::new());
        let events = ProgressEvents::new(|p: Progress| sent.lock().unwrap().push(p.received));
        let unknown = |received| Progress {
            received,
            total: None,
        };
        for received in 1..=5 {
            events.on(unknown(received));
        }
        assert_eq!(*sent.lock().unwrap(), [1], "throttled");
        events.finish();
        assert_eq!(
            *sent.lock().unwrap(),
            [1, 5],
            "the last one without a total"
        );
        events.finish();
        assert_eq!(*sent.lock().unwrap(), [1, 5], "never twice");

        // With a known total, the last one goes out at once.
        events.on(Progress {
            received: 9,
            total: Some(9),
        });
        events.finish();
        assert_eq!(*sent.lock().unwrap(), [1, 5, 9]);
    }

    /// A download that sends a few bytes, then stalls.
    async fn stalling_download() -> String {
        use axum::body::{Body, Bytes};
        use futures_util::StreamExt;
        let app = axum::Router::new().fallback(|| async {
            let first = futures_util::stream::once(async {
                Ok::<_, std::io::Error>(Bytes::from_static(b"PK\x03\x04"))
            });
            axum::response::Response::builder()
                .header("content-length", "1000000")
                .body(Body::from_stream(
                    first.chain(futures_util::stream::pending()),
                ))
                .unwrap()
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    /// Records every `shotix://event` payload.
    fn record_events(app: &App<MockRuntime>) -> std::sync::Arc<Mutex<Vec<serde_json::Value>>> {
        let events = std::sync::Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        app.listen_any(EVENT, move |e| {
            sink.lock()
                .unwrap()
                .push(serde_json::from_str(e.payload()).unwrap());
        });
        events
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cancel_during_the_browser_download_aborts_the_run() {
        let root = tempfile::tempdir().unwrap();
        let mut state = AppState::new(paths(root.path()), None);
        state.download_base = stalling_download().await;
        let app = mock_app();
        app.manage(state);
        let events = record_events(&app);

        let handle = app.handle().clone();
        let out = root.path().join("out");
        let run = tokio::spawn(async move {
            run_shoot(
                handle.clone(),
                handle.state(),
                vec!["https://a.test/".into(), "https://b.test/".into()],
                settings(&out),
                None,
            )
            .await
        });
        let started = Instant::now();
        while !events
            .lock()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "browser-download")
        {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no download progress"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        cancel_shoot(app.state()).await.unwrap();

        let summary = tokio::time::timeout(Duration::from_secs(5), run)
            .await
            .expect("the run must end soon after the cancel")
            .unwrap()
            .expect("a cancelled download is not an error");
        assert!(summary.aborted);
        assert_eq!((summary.total, summary.done, summary.failed), (2, 0, 0));
        let events = events.lock().unwrap();
        assert!(!events.iter().any(|e| e["type"] == "fatal"), "{events:?}");
        let end = events
            .iter()
            .find(|e| e["type"] == "end")
            .expect("an end event");
        assert_eq!(end["aborted"], true);
        assert_eq!(
            std::fs::read_dir(paths(root.path()).browser_root)
                .unwrap()
                .count(),
            0,
            "nothing half-installed"
        );
    }

    /// Serves `body` as the latest release.
    async fn release_server(body: &'static str) -> String {
        let app = axum::Router::new().fallback(move || async move { body });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    #[tokio::test]
    async fn update_notice_respects_switch_and_dismissal() {
        let endpoint = release_server(
            r#"{"tag_name":"v9.0.0","html_url":"https://example.test/r","prerelease":false,"draft":false}"#,
        )
        .await;
        let mut lib = Library::default_for(Path::new("/pics"));
        let release = update_to_notify(&endpoint, "0.1.0", &lib).await.unwrap();
        assert_eq!(release.version, "9.0.0");
        assert!(update_to_notify(&endpoint, "9.0.0", &lib).await.is_none());
        lib.dismissed_update = Some("9.0.0".into());
        assert!(update_to_notify(&endpoint, "0.1.0", &lib).await.is_none());
        lib.dismissed_update = None;
        lib.update_check = false;
        assert!(update_to_notify(&endpoint, "0.1.0", &lib).await.is_none());
        assert!(
            update_to_notify(
                "http://127.0.0.1:9/none",
                "0.1.0",
                &Library::default_for(Path::new("/p"))
            )
            .await
            .is_none(),
            "failures are silent"
        );
    }

    /// The browser under test, shared with the capture tests:
    /// `SHOTIX_TEST_CHROME`, or the pinned chrome-headless-shell downloaded once
    /// into `<workspace>/target/test-browser`.
    async fn test_browser() -> PathBuf {
        static BROWSER: tokio::sync::OnceCell<PathBuf> = tokio::sync::OnceCell::const_new();
        BROWSER
            .get_or_init(|| async {
                if let Some(path) = std::env::var_os("SHOTIX_TEST_CHROME").filter(|p| !p.is_empty())
                {
                    return PathBuf::from(path);
                }
                let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/test-browser");
                browser::ensure_builtin(
                    &root,
                    browser::DEFAULT_BASE_URL,
                    |_| {},
                    &CancellationToken::new(),
                )
                .await
                .expect("cannot provide the test browser (network required on first run)")
            })
            .await
            .clone()
    }

    /// A page that never finishes loading.
    async fn hanging_site() -> String {
        let app = axum::Router::new().fallback(std::future::pending::<&'static str>);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    /// Browser processes started by this process: its children and their
    /// descendants.
    fn browser_processes() -> Vec<sysinfo::Pid> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
        let mut sys = System::new().unwrap();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let me = sysinfo::get_current_pid().unwrap();
        let mut ours = vec![me];
        let mut changed = true;
        while changed {
            changed = false;
            for (pid, p) in sys.processes() {
                if !ours.contains(pid) && p.parent().is_some_and(|parent| ours.contains(&parent)) {
                    ours.push(*pid);
                    changed = true;
                }
            }
        }
        ours.into_iter()
            .filter(|pid| {
                sys.process(*pid)
                    // Linux reports the kernel's process name, cut to 15
                    // bytes: "chrome-headless", not "chrome-headless-shell".
                    .is_some_and(|p| p.name().to_string_lossy().starts_with("chrome-headless"))
            })
            .collect()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn close_during_run_cancels() {
        let root = tempfile::tempdir().unwrap();
        let site = hanging_site().await;
        let app = app_with(root.path(), Some(test_browser().await));
        let (shot_tx, mut shot_rx) = tokio::sync::mpsc::unbounded_channel();
        app.listen_any(EVENT, move |e| {
            if e.payload().contains(r#""type":"shot""#) {
                let _ = shot_tx.send(());
            }
        });

        let handle = app.handle().clone();
        let out = root.path().join("out");
        let run = tokio::spawn(async move {
            run_shoot(
                handle.clone(),
                handle.state(),
                vec![site],
                settings(&out),
                None,
            )
            .await
        });
        tokio::time::timeout(Duration::from_secs(30), shot_rx.recv())
            .await
            .expect("the run must start a shot");

        let state = app.state::<AppState>();
        let token = state.run_token().expect("a run is in progress");
        let browsers = browser_processes();
        assert!(!browsers.is_empty(), "the run must have started a browser");

        state.shutdown();
        assert!(token.is_cancelled());
        let summary = tokio::time::timeout(Duration::from_secs(5), run)
            .await
            .expect("run_shoot must return within 5 s of the close")
            .unwrap()
            .unwrap();
        assert!(summary.aborted);
        assert_eq!(summary.done, 0);
        assert!(state.wait_idle(Duration::from_secs(1)).await);

        // The browser's helper processes may take a moment to follow it.
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut left = browser_processes();
        while !left.is_empty() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(100)).await;
            left = browser_processes();
        }
        assert!(left.is_empty(), "browser processes left behind: {left:?}");
        let orphans = orphans_left(&browsers).await;
        assert!(orphans.is_empty(), "orphaned: {orphans:?}");
    }

    /// Which of `pids` still exist, wherever they were reparented to.
    fn still_alive(pids: &[sysinfo::Pid]) -> Vec<sysinfo::Pid> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
        let mut sys = System::new().unwrap();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(pids),
            true,
            ProcessRefreshKind::nothing(),
        );
        pids.iter()
            .copied()
            .filter(|pid| sys.process(*pid).is_some())
            .collect()
    }

    /// Waits up to 3 s for `pids` to be gone; the ones still alive then.
    /// Helpers reparented by a kill end once they notice their parent is
    /// gone, which may take a moment.
    async fn orphans_left(pids: &[sysinfo::Pid]) -> Vec<sysinfo::Pid> {
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut left = still_alive(pids);
        while !left.is_empty() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(100)).await;
            left = still_alive(&left);
        }
        left
    }

    /// Waits up to 3 s for this process's browser processes to be gone.
    async fn no_browsers_left() -> Vec<sysinfo::Pid> {
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut left = browser_processes();
        while !left.is_empty() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(100)).await;
            left = browser_processes();
        }
        left
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn forced_exit_during_run_kills_the_browser() {
        let root = tempfile::tempdir().unwrap();
        let site = hanging_site().await;
        let app = app_with(root.path(), Some(test_browser().await));
        let (shot_tx, mut shot_rx) = tokio::sync::mpsc::unbounded_channel();
        app.listen_any(EVENT, move |e| {
            if e.payload().contains(r#""type":"shot""#) {
                let _ = shot_tx.send(());
            }
        });
        let handle = app.handle().clone();
        let out = root.path().join("out");
        let _run = tokio::spawn(async move {
            run_shoot(
                handle.clone(),
                handle.state(),
                vec![site],
                settings(&out),
                None,
            )
            .await
        });
        tokio::time::timeout(Duration::from_secs(30), shot_rx.recv())
            .await
            .expect("the run must start a shot");

        let state = app.state::<AppState>();
        let recorded = state.browsers.pids();
        assert_eq!(recorded.len(), 1, "the run's browser must be recorded");
        let browsers = browser_processes();
        assert!(
            browsers.contains(&sysinfo::Pid::from_u32(recorded[0])),
            "the recorded process is the run's browser"
        );

        // The process is ending: no time to wait for the run.
        let handle = app.handle().clone();
        tokio::task::spawn_blocking(move || {
            crate::on_exit(&handle.state::<AppState>(), Duration::ZERO)
        })
        .await
        .unwrap();
        assert!(state.is_exiting());
        assert!(state.browsers.pids().is_empty());

        let left = no_browsers_left().await;
        assert!(left.is_empty(), "browser processes left behind: {left:?}");
        // Helpers reparented after the kill are no descendants any more.
        let orphans = orphans_left(&browsers).await;
        assert!(orphans.is_empty(), "orphaned: {orphans:?}");
    }
}
