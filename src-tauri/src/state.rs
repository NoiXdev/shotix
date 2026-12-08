//! Session state shared by the commands: paths, the library of this session,
//! the run slot and the shutdown signal.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use shotix_core::browser::{self, BrowserSource};
use shotix_core::engine::BrowserProcesses;
use shotix_core::library::Library;
use shotix_core::paths;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// Where the app keeps and finds its files.
#[derive(Clone, Debug)]
pub struct AppPaths {
    pub library: PathBuf,
    pub browser_root: PathBuf,
    /// The user's pictures folder: the default output folder is `Shotix` in it.
    pub pictures: PathBuf,
}

impl AppPaths {
    /// The real locations (`SHOTIX_HOME` overrides the config and data dirs).
    pub fn from_env() -> AppPaths {
        AppPaths {
            library: paths::library_path(),
            browser_root: paths::browser_root(),
            pictures: dirs::picture_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_else(std::env::temp_dir),
        }
    }

    /// The default output folder, as in `Settings::gui_default`.
    pub fn default_out(&self) -> PathBuf {
        self.pictures.join("Shotix")
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct AppState {
    pub paths: AppPaths,
    /// Where the built-in browser is downloaded from.
    pub download_base: String,
    /// `SHOTIX_CHROME` at start; it beats the library's browser setting.
    chrome_env: Option<PathBuf>,
    /// The library as last loaded or saved in this session.
    library: Mutex<Library>,
    /// The cancel token of the run in progress, if any.
    run: Mutex<Option<CancellationToken>>,
    /// Set when the library must not be saved (written by a newer version, or unreadable).
    read_only: AtomicBool,
    /// Serialises saves, in call order (they share one temporary file).
    pub save_lock: tokio::sync::Mutex<()>,
    /// Cancels every run and download; fired when the app closes.
    shutdown: CancellationToken,
    /// Set once the app has started to exit.
    exiting: AtomicBool,
    /// Number of runs, browser downloads and library saves in progress.
    active: watch::Sender<usize>,
    /// The browsers of runs in progress, killed when the app ends before them.
    pub browsers: BrowserProcesses,
}

impl AppState {
    pub fn new(paths: AppPaths, chrome_env: Option<PathBuf>) -> AppState {
        let library = Library::default_for(&paths.pictures);
        AppState {
            paths,
            download_base: browser::DEFAULT_BASE_URL.to_string(),
            chrome_env: chrome_env.filter(|p| !p.as_os_str().is_empty()),
            library: Mutex::new(library),
            run: Mutex::new(None),
            read_only: AtomicBool::new(false),
            save_lock: tokio::sync::Mutex::new(()),
            shutdown: CancellationToken::new(),
            exiting: AtomicBool::new(false),
            active: watch::Sender::new(0),
            browsers: BrowserProcesses::default(),
        }
    }

    pub fn library(&self) -> Library {
        lock(&self.library).clone()
    }

    pub fn set_library(&self, library: Library) {
        *lock(&self.library) = library;
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only.load(Ordering::SeqCst)
    }

    pub fn set_read_only(&self, read_only: bool) {
        self.read_only.store(read_only, Ordering::SeqCst);
    }

    /// The browser the user configured (`SHOTIX_CHROME`, then the library
    /// setting); `None` means the built-in one.
    pub fn configured_browser(&self) -> Option<PathBuf> {
        let choice = lock(&self.library).browser.clone();
        match browser::resolve(None, self.chrome_env.clone().map(Into::into), &choice) {
            BrowserSource::Path(p) => Some(p),
            BrowserSource::Builtin => None,
        }
    }

    /// Claims the run slot; `Err("busy")` while another run is in progress.
    pub fn begin_run(&self) -> Result<Task<'_>, String> {
        let mut run = lock(&self.run);
        if run.is_some() {
            return Err("busy".into());
        }
        let task = self.begin_task(true);
        *run = Some(task.token.clone());
        Ok(task)
    }

    /// Work that is not a run (a browser download, a library save): its token
    /// is cancelled by `shutdown()`, and `wait_idle()` waits for it.
    pub fn begin_task(&self, is_run: bool) -> Task<'_> {
        self.active.send_modify(|n| *n += 1);
        Task {
            state: self,
            token: self.shutdown.child_token(),
            is_run,
        }
    }

    /// Waits until a run, download or save is in progress.
    #[cfg(test)]
    pub async fn wait_busy(&self) {
        let mut rx = self.active.subscribe();
        let _ = rx.wait_for(|n| *n > 0).await;
    }

    /// The cancel token of the run in progress.
    #[cfg(test)]
    pub fn run_token(&self) -> Option<CancellationToken> {
        lock(&self.run).clone()
    }

    pub fn cancel_run(&self) {
        if let Some(token) = lock(&self.run).as_ref() {
            token.cancel();
        }
    }

    /// Cancels every run and download, now and later. The close path.
    pub fn shutdown(&self) {
        self.shutdown.cancel();
    }

    /// Marks the app as exiting; false if it already was.
    pub fn begin_exit(&self) -> bool {
        !self.exiting.swap(true, Ordering::SeqCst)
    }

    pub fn is_exiting(&self) -> bool {
        self.exiting.load(Ordering::SeqCst)
    }

    /// Waits until no run, download or save is in progress, at most `limit`.
    /// True when idle.
    pub async fn wait_idle(&self, limit: Duration) -> bool {
        let mut rx = self.active.subscribe();
        tokio::time::timeout(limit, rx.wait_for(|n| *n == 0))
            .await
            .is_ok_and(|r| r.is_ok())
    }

    pub fn browser_root(&self) -> &Path {
        &self.paths.browser_root
    }
}

/// A run, download or save in progress. Dropping a run frees the run slot.
pub struct Task<'a> {
    state: &'a AppState,
    pub token: CancellationToken,
    is_run: bool,
}

impl Drop for Task<'_> {
    fn drop(&mut self) {
        if self.is_run {
            *lock(&self.state.run) = None;
        }
        self.state.active.send_modify(|n| *n -= 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shotix_core::library::BrowserChoice;

    fn state(chrome_env: Option<&str>) -> AppState {
        AppState::new(
            AppPaths {
                library: "/cfg/library.json".into(),
                browser_root: "/data/browser".into(),
                pictures: "/pics".into(),
            },
            chrome_env.map(PathBuf::from),
        )
    }

    #[test]
    fn one_run_at_a_time() {
        let s = state(None);
        let run = s.begin_run().unwrap();
        assert_eq!(s.begin_run().err().as_deref(), Some("busy"));
        drop(run);
        assert!(s.begin_run().is_ok());
    }

    #[test]
    fn shutdown_cancels_runs_and_downloads() {
        let s = state(None);
        let run = s.begin_run().unwrap();
        let download = s.begin_task(false);
        s.shutdown();
        assert!(run.token.is_cancelled());
        assert!(download.token.is_cancelled());
        assert!(s.begin_run().err().is_some(), "still busy until dropped");
        drop(run);
        assert!(s.begin_run().unwrap().token.is_cancelled());
    }

    #[test]
    fn cancel_run_leaves_downloads_alone() {
        let s = state(None);
        let run = s.begin_run().unwrap();
        let download = s.begin_task(false);
        s.cancel_run();
        assert!(run.token.is_cancelled());
        assert!(!download.token.is_cancelled());
    }

    #[tokio::test]
    async fn wait_idle_waits_for_tasks() {
        let s = std::sync::Arc::new(state(None));
        assert!(s.wait_idle(Duration::from_millis(10)).await);
        let held = s.clone();
        let (begun_tx, begun) = tokio::sync::oneshot::channel();
        let (finish, finish_rx) = tokio::sync::oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            let task = held.begin_task(false);
            begun_tx.send(()).unwrap();
            let _ = finish_rx.await;
            drop(task);
        });
        begun.await.unwrap();
        // The task holds on until told: busy for as long as it is waited for.
        assert!(!s.wait_idle(Duration::from_millis(10)).await);
        finish.send(()).unwrap();
        assert!(s.wait_idle(Duration::from_secs(5)).await);
        task.await.unwrap();
    }

    #[test]
    fn browser_precedence_env_then_library_then_builtin() {
        let s = state(None);
        assert_eq!(s.configured_browser(), None);
        let mut lib = s.library();
        lib.browser = BrowserChoice::Custom {
            path: "/lib/chrome".into(),
        };
        s.set_library(lib.clone());
        assert_eq!(s.configured_browser(), Some("/lib/chrome".into()));

        let s = state(Some("/env/chrome"));
        s.set_library(lib);
        assert_eq!(s.configured_browser(), Some("/env/chrome".into()));
        assert_eq!(state(Some("")).configured_browser(), None);
    }

    #[test]
    fn exit_is_begun_once() {
        let s = state(None);
        assert!(!s.is_exiting());
        assert!(s.begin_exit());
        assert!(!s.begin_exit());
        assert!(s.is_exiting());
    }
}
