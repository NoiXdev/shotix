//! Capture engine: the screenshot run of `shoot.mjs` over the Chrome DevTools Protocol.

mod network_idle;
mod page;
mod processes;

pub use processes::BrowserProcesses;
use processes::{EXIT_WAIT, Registration, remove_profile};

use std::path::{Path, PathBuf};
use std::time::Duration;

use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::cdp::browser_protocol::network::CookieParam;
use chromiumoxide::cdp::browser_protocol::target::CreateBrowserContextParams;
use futures_util::StreamExt;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::events::{Event, ShotInfo, Summary};
use crate::jobdir;
use crate::settings::{Cookie, Settings, SettingsError};
use crate::urls::FileNamer;
use page::ShotSetup;

/// What to capture: every URL at every viewport in every theme.
#[derive(Clone, Debug)]
pub struct Job {
    pub urls: Vec<Url>,
    pub settings: Settings,
    /// The job's name (a collection name), used for its subfolder.
    pub name: Option<String>,
}

/// Run-level failures. Failures of single shots are `Event::Error`s instead.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error("cannot create output folder {}: {source}", path.display())]
    OutDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot start browser {}: {message}", path.display())]
    Browser { path: PathBuf, message: String },
}

/// Mobile emulation applies below this width only.
const MOBILE_MAX_WIDTH: u32 = 768;
/// Upper bound for a single CDP command (above the 60 s scroll cap) ...
const COMMAND_TIMEOUT: Duration = Duration::from_secs(120);
/// ... unless the navigation timeout needs longer.
const MAX_COMMAND_TIMEOUT: Duration = Duration::from_secs(24 * 60 * 60);
/// Grace period for the browser to exit after `Browser.close`.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
/// The same after a cancel, when the browser may already be gone (Ctrl+C in a
/// terminal interrupts it too) and the run must end quickly.
const ABORT_CLOSE_TIMEOUT: Duration = Duration::from_secs(1);

/// Captures `job` with the browser at `browser`, reporting progress to `on_event`.
///
/// Returns `Err` (after an `Event::Fatal`) only when the output folder cannot be
/// created or the browser does not start.
///
/// `Event::Start` follows once the browser runs and names the folder the shots
/// go to: with `subfolder`, a job folder created only then. A run cancelled
/// before it starts ends with `Event::End` alone, naming the base folder, and
/// creates no job folder.
///
/// Cancelling is a hard abort: the shot in progress is stopped wherever it is
/// and its page closed. It counts neither as done nor as failed. The run then
/// ends with `Event::End` whose summary has `aborted: true`.
pub async fn shoot(
    job: Job,
    browser: &Path,
    on_event: impl Fn(Event) + Send + Sync,
    cancel: CancellationToken,
) -> Result<Summary, EngineError> {
    shoot_recorded(job, browser, on_event, cancel, &BrowserProcesses::default()).await
}

/// `shoot`, recording its browser in `processes` while it runs, so a host
/// that ends before the run can still kill it.
pub async fn shoot_recorded(
    job: Job,
    browser: &Path,
    on_event: impl Fn(Event) + Send + Sync,
    cancel: CancellationToken,
    processes: &BrowserProcesses,
) -> Result<Summary, EngineError> {
    let Job {
        urls,
        settings,
        name,
    } = job;
    let fatal = |e: EngineError| {
        on_event(Event::Fatal {
            message: e.to_string(),
        });
        e
    };

    let viewports = settings.viewports().map_err(|e| fatal(e.into()))?;
    let base = create_out_dir(&settings.out).await.map_err(fatal)?;
    let total = urls.len() * viewports.len() * settings.themes.len();
    let mut summary = Summary {
        total,
        done: 0,
        failed: 0,
        out: base,
        aborted: false,
    };

    let navigation_timeout = navigation_timeout(settings.timeout);
    let session = if total > 0 {
        Session::launch_unless_cancelled(
            browser,
            command_timeout(navigation_timeout),
            processes,
            &cancel,
        )
        .await
        .map_err(|message| {
            fatal(EngineError::Browser {
                path: browser.to_path_buf(),
                message,
            })
        })?
    } else {
        None
    };
    // The run starts only now: one cancelled or failed before leaves no job
    // folder behind and reports the base folder.
    if cancel.is_cancelled() {
        if let Some(session) = session {
            session.close(ABORT_CLOSE_TIMEOUT).await;
        }
        summary.aborted = true;
        on_event(Event::End(summary.clone()));
        return Ok(summary);
    }
    if settings.subfolder {
        let dir = jobdir::dir_name(name.as_deref(), jiff::ZonedDateTime::now().datetime());
        match jobdir::create_unique(&summary.out, &dir).await {
            Ok(dir) => summary.out = dir,
            Err((path, source)) => {
                if let Some(session) = session {
                    session.close(CLOSE_TIMEOUT).await;
                }
                return Err(fatal(EngineError::OutDir { path, source }));
            }
        }
    }
    on_event(Event::Start {
        total,
        out: summary.out.clone(),
    });

    if let Some(session) = session {
        let cookies = cookie_params(&settings.cookies, &urls);
        let hide_rules = hide_rules(&settings.hide);
        let mut namer = FileNamer::default();

        'run: for &viewport in &viewports {
            for &theme in &settings.themes {
                if cancel.is_cancelled() {
                    break 'run;
                }
                let setup = ShotSetup {
                    viewport,
                    theme,
                    dpr: settings.dpr,
                    mobile: settings.mobile && viewport.width < MOBILE_MAX_WIDTH,
                    cookies: &cookies,
                    storage_theme_key: settings.storage_theme_key.as_deref(),
                    hide_rules: &hide_rules,
                    timeout: navigation_timeout,
                    wait: Duration::from_millis(settings.wait),
                };
                let context = session
                    .browser
                    .create_browser_context(CreateBrowserContextParams::default())
                    .await
                    .map_err(|e| format!("cannot create browser context: {e}"));

                for url in &urls {
                    if cancel.is_cancelled() {
                        break;
                    }
                    let mut shot = ShotInfo {
                        url: url.to_string(),
                        width: viewport.width,
                        height: viewport.height,
                        theme,
                        file: summary.out.join(namer.name(url, viewport.width, theme)),
                        done: summary.done,
                        total,
                    };
                    on_event(Event::Shot(shot.clone()));
                    let result = match &context {
                        Ok(id) => {
                            page::capture(
                                &session.browser,
                                id,
                                url,
                                &shot.file,
                                &setup,
                                |message| {
                                    on_event(Event::Warn {
                                        shot: shot.clone(),
                                        message,
                                    })
                                },
                                &cancel,
                            )
                            .await
                        }
                        Err(message) => Some(Err(message.clone())),
                    };
                    // Aborted: neither done nor failed.
                    let Some(result) = result else { break };
                    summary.done += 1;
                    shot.done = summary.done;
                    match result {
                        Ok(()) => on_event(Event::Ok(shot)),
                        Err(message) => {
                            summary.failed += 1;
                            on_event(Event::Error { shot, message });
                        }
                    }
                }

                // After a cancel, closing the browser below disposes of it.
                if let Ok(id) = context
                    && !cancel.is_cancelled()
                {
                    let dispose = session.browser.dispose_browser_context(id);
                    let _ = tokio::time::timeout(CLOSE_TIMEOUT, dispose).await;
                }
            }
        }
        let grace = if cancel.is_cancelled() {
            ABORT_CLOSE_TIMEOUT
        } else {
            CLOSE_TIMEOUT
        };
        session.close(grace).await;
    }

    summary.aborted = cancel.is_cancelled();
    on_event(Event::End(summary.clone()));
    Ok(summary)
}

async fn create_out_dir(out: &Path) -> Result<PathBuf, EngineError> {
    let err = |source| EngineError::OutDir {
        path: out.to_path_buf(),
        source,
    };
    tokio::fs::create_dir_all(out).await.map_err(err)?;
    std::path::absolute(out).map_err(err)
}

/// The navigation timeout in ms; 0 means none, as in Playwright.
fn navigation_timeout(ms: u64) -> Option<Duration> {
    (ms > 0).then(|| Duration::from_millis(ms))
}

/// The browser-wide CDP command timeout, which also bounds navigations.
fn command_timeout(navigation: Option<Duration>) -> Duration {
    navigation
        .map(|n| n.saturating_add(Duration::from_secs(10)))
        .unwrap_or(MAX_COMMAND_TIMEOUT)
        .clamp(COMMAND_TIMEOUT, MAX_COMMAND_TIMEOUT)
}

/// Every user cookie for every distinct origin of the run.
fn cookie_params(cookies: &[Cookie], urls: &[Url]) -> Vec<CookieParam> {
    let mut origins: Vec<String> = Vec::new();
    for url in urls {
        let origin = url.origin();
        if origin.is_tuple() {
            let origin = origin.ascii_serialization();
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
    }
    origins
        .iter()
        .flat_map(|origin| {
            cookies.iter().map(move |c| {
                let mut param = CookieParam::new(c.name.clone(), c.value.clone());
                param.url = Some(origin.clone());
                param
            })
        })
        .collect()
}

/// One rule per user selector, so an invalid selector only drops its own rule.
fn hide_rules(selectors: &[String]) -> Vec<String> {
    selectors
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| format!("{s} {{ display: none !important; }}"))
        .collect()
}

/// A launched browser with its CDP event loop and throwaway profile.
struct Session {
    browser: Browser,
    handler: JoinHandle<()>,
    /// Dropped by `close` once the browser has exited and before the
    /// profile is removed, which keeps the time a recorded id outlives its
    /// process short: for a few instructions `kill_all` could still signal
    /// the id should the system have reused it already. Sequential ids
    /// (macOS, Linux) make that practically impossible. Without `close`,
    /// dropped after the browser (killed on drop).
    recorded: Option<Registration>,
    /// Removed by `close`; dropping it removes what is left, if anything.
    profile: tempfile::TempDir,
}

impl Session {
    async fn launch(
        path: &Path,
        request_timeout: Duration,
        processes: &BrowserProcesses,
    ) -> Result<Session, String> {
        let profile = tempfile::Builder::new()
            .prefix("shotix-profile-")
            .tempdir()
            .map_err(|e| format!("cannot create browser profile: {e}"))?;
        // Headless mode adds --headless, --hide-scrollbars and --mute-audio.
        let config = BrowserConfig::builder()
            .chrome_executable(path)
            .user_data_dir(profile.path())
            .viewport(None)
            .request_timeout(request_timeout)
            .arg("ignore-certificate-errors")
            .build()?;
        let (mut browser, mut handler) =
            Browser::launch(config).await.map_err(|e| e.to_string())?;
        let recorded = browser
            .get_mut_child()
            .and_then(|child| child.as_mut_inner().id())
            .map(|pid| processes.register(pid, profile.path().to_path_buf()));
        // Single malformed messages are not fatal; the loop ends with the connection.
        let handler = tokio::spawn(async move { while handler.next().await.is_some() {} });
        Ok(Session {
            browser,
            handler,
            recorded,
            profile,
        })
    }

    /// Launches the browser; `None` when `cancel` fires first (the half-started
    /// browser is killed on drop).
    async fn launch_unless_cancelled(
        path: &Path,
        request_timeout: Duration,
        processes: &BrowserProcesses,
        cancel: &CancellationToken,
    ) -> Result<Option<Session>, String> {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => Ok(None),
            session = Session::launch(path, request_timeout, processes) => session.map(Some),
        }
    }

    /// Closes the browser, killing it unless it has exited within `grace`,
    /// and removes its profile once it has exited (waiting at most
    /// `EXIT_WAIT` for that).
    async fn close(mut self, grace: Duration) {
        let browser = &mut self.browser;
        let closed = tokio::time::timeout(grace, async {
            browser.close().await.is_ok() && browser.wait().await.is_ok()
        })
        .await
        .unwrap_or(false);
        if !closed {
            let _ = self.browser.kill().await;
        }
        self.handler.abort();
        // `wait` or `kill` has reaped the browser already, unless the kill
        // failed.
        let _ = tokio::time::timeout(EXIT_WAIT, self.browser.wait()).await;
        drop(self.recorded.take());
        let profile = self.profile.path().to_path_buf();
        let _ = tokio::task::spawn_blocking(move || remove_profile(&profile)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookies_for_every_distinct_origin() {
        let urls: Vec<Url> = [
            "https://a.test/x",
            "https://a.test/y",
            "http://b.test:8080/",
        ]
        .iter()
        .map(|u| Url::parse(u).unwrap())
        .collect();
        let cookies = [
            Cookie {
                name: "intro".into(),
                value: "1".into(),
            },
            Cookie {
                name: "t".into(),
                value: "2".into(),
            },
        ];
        let params = cookie_params(&cookies, &urls);
        let got: Vec<(&str, &str)> = params
            .iter()
            .map(|p| (p.name.as_str(), p.url.as_deref().unwrap()))
            .collect();
        assert_eq!(
            got,
            [
                ("intro", "https://a.test"),
                ("t", "https://a.test"),
                ("intro", "http://b.test:8080"),
                ("t", "http://b.test:8080"),
            ]
        );
        assert!(cookie_params(&[], &urls).is_empty());
    }

    #[test]
    fn timeouts() {
        assert_eq!(navigation_timeout(0), None);
        assert_eq!(navigation_timeout(1000), Some(Duration::from_secs(1)));
        assert_eq!(
            command_timeout(Some(Duration::from_secs(1))),
            COMMAND_TIMEOUT
        );
        assert_eq!(
            command_timeout(Some(Duration::from_secs(300))),
            Duration::from_secs(310)
        );
        assert_eq!(command_timeout(None), MAX_COMMAND_TIMEOUT);
        assert_eq!(
            command_timeout(navigation_timeout(u64::MAX)),
            MAX_COMMAND_TIMEOUT
        );
    }

    #[test]
    fn one_hide_rule_per_selector() {
        assert_eq!(
            hide_rules(&["#".into(), " .promo ".into(), "".into()]),
            [
                "# { display: none !important; }",
                ".promo { display: none !important; }"
            ]
        );
    }

    /// The browser under test, where one is available: `SHOTIX_TEST_CHROME`
    /// or the one the capture tests download into `target/test-browser`.
    fn test_browser() -> Option<PathBuf> {
        if let Some(path) = std::env::var_os("SHOTIX_TEST_CHROME").filter(|p| !p.is_empty()) {
            return Some(PathBuf::from(path));
        }
        let platform = crate::browser::Platform::current()?;
        let exe = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-browser")
            .join(crate::browser::CHROME_VERSION)
            .join(platform.executable());
        exe.is_file().then_some(exe)
    }

    #[tokio::test]
    async fn a_closed_session_leaves_no_profile() {
        let Some(browser) = test_browser() else {
            eprintln!("skipped: no test browser (run the capture tests first)");
            return;
        };
        let processes = BrowserProcesses::default();
        for grace in [CLOSE_TIMEOUT, Duration::ZERO] {
            // A zero grace kills the browser instead of closing it.
            let session = Session::launch(&browser, COMMAND_TIMEOUT, &processes)
                .await
                .unwrap();
            let profile = session.profile.path().to_path_buf();
            assert!(profile.is_dir());
            session.close(grace).await;
            assert!(!profile.exists(), "profile left behind ({grace:?})");
            assert!(processes.pids().is_empty());
        }
    }

    #[tokio::test]
    async fn kill_all_leaves_no_profile() {
        let Some(browser) = test_browser() else {
            eprintln!("skipped: no test browser (run the capture tests first)");
            return;
        };
        let processes = BrowserProcesses::default();
        let session = Session::launch(&browser, COMMAND_TIMEOUT, &processes)
            .await
            .unwrap();
        let profile = session.profile.path().to_path_buf();
        processes.kill_all();
        assert!(!profile.exists(), "profile left behind");
        session.close(Duration::ZERO).await;
    }

    #[tokio::test]
    async fn subfolder_run_reports_the_job_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = Settings {
            out: tmp.path().join("out"),
            subfolder: true,
            ..Settings::default()
        };
        let job = |name: Option<&str>| Job {
            urls: Vec::new(),
            settings: settings.clone(),
            name: name.map(str::to_string),
        };
        let summary = shoot(
            job(Some("Shop")),
            Path::new("chrome"),
            |_| {},
            CancellationToken::new(),
        )
        .await
        .unwrap();
        let base = std::path::absolute(&settings.out).unwrap();
        assert_eq!(summary.out.parent(), Some(base.as_path()));
        let name = summary
            .out
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(name.starts_with("Shop 20"), "{name}");
        assert!(summary.out.is_dir());

        let flat = Settings {
            subfolder: false,
            ..settings.clone()
        };
        let summary = shoot(
            Job {
                urls: Vec::new(),
                settings: flat,
                name: Some("Shop".into()),
            },
            Path::new("chrome"),
            |_| {},
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(summary.out, base);
    }

    /// Every event of a `shoot` and its result.
    async fn shoot_events(
        job: Job,
        browser: &Path,
        cancel: CancellationToken,
    ) -> (Vec<Event>, Result<Summary, EngineError>) {
        let events = std::sync::Mutex::new(Vec::new());
        let result = shoot(job, browser, |e| events.lock().unwrap().push(e), cancel).await;
        (events.into_inner().unwrap(), result)
    }

    fn subfolder_job(out: &Path, urls: &[&str]) -> Job {
        Job {
            urls: urls.iter().map(|u| Url::parse(u).unwrap()).collect(),
            settings: Settings {
                out: out.to_path_buf(),
                subfolder: true,
                ..Settings::default()
            },
            name: Some("Shop".into()),
        }
    }

    fn entries(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect()
    }

    #[tokio::test]
    async fn a_run_cancelled_before_it_starts_leaves_no_job_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("out");
        let cancel = CancellationToken::new();
        cancel.cancel();
        let (events, result) = shoot_events(
            subfolder_job(&out, &["https://a.test/"]),
            Path::new("/nonexistent/shotix-test-browser"),
            cancel,
        )
        .await;
        let summary = result.unwrap();
        assert!(summary.aborted);
        assert_eq!(summary.out, std::path::absolute(&out).unwrap());
        assert_eq!(events, [Event::End(summary)]);
        assert_eq!(entries(&out), Vec::<PathBuf>::new());
    }

    #[tokio::test]
    async fn a_browser_that_does_not_start_leaves_no_job_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("out");
        let (events, result) = shoot_events(
            subfolder_job(&out, &["https://a.test/"]),
            Path::new("/nonexistent/shotix-test-browser"),
            CancellationToken::new(),
        )
        .await;
        assert!(
            matches!(result, Err(EngineError::Browser { .. })),
            "{result:?}"
        );
        assert!(
            matches!(events.as_slice(), [Event::Fatal { .. }]),
            "{events:#?}"
        );
        assert_eq!(entries(&out), Vec::<PathBuf>::new());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_job_folder_that_cannot_be_created_is_named() {
        use std::os::unix::fs::PermissionsExt;
        // SAFETY: `geteuid` only reads the process's user id.
        if unsafe { libc::geteuid() } == 0 {
            eprintln!("skipped: root may write to any folder (running as root)");
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("out");
        std::fs::create_dir(&out).unwrap();
        std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o555)).unwrap();
        let (events, result) = shoot_events(
            subfolder_job(&out, &[]),
            Path::new("chrome"),
            CancellationToken::new(),
        )
        .await;
        std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755)).unwrap();
        let Err(EngineError::OutDir { path, .. }) = result else {
            panic!("{result:?}");
        };
        assert_eq!(
            path.parent(),
            Some(std::path::absolute(&out).unwrap().as_path())
        );
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Shop 20"),
            "{path:?}"
        );
        assert!(
            matches!(events.as_slice(), [Event::Fatal { .. }]),
            "{events:#?}"
        );
    }

    #[test]
    fn shoot_future_is_send() {
        fn assert_send<T: Send>(_: T) {}
        assert_send(shoot(
            Job {
                urls: Vec::new(),
                settings: Settings::default(),
                name: None,
            },
            Path::new("chrome"),
            |_| {},
            CancellationToken::new(),
        ));
    }
}
