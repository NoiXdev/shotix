//! Capture engine against a real browser and a local fixture site.
//! Run with `--test-threads=1`: every test launches its own browser.

mod support;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use shotix_core::engine::{BrowserProcesses, EngineError, Job, shoot, shoot_recorded};
use shotix_core::events::{Event, Summary};
use shotix_core::settings::{Cookie, Settings, Theme};
use tokio_util::sync::CancellationToken;
use url::Url;

const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const MAGENTA: [u8; 3] = [255, 0, 255];

fn settings(out: &Path) -> Settings {
    Settings {
        sizes: vec!["400x600".into()],
        themes: vec![Theme::Light],
        timeout: 15_000,
        out: out.to_path_buf(),
        ..Settings::default()
    }
}

struct Run {
    summary: Result<Summary, EngineError>,
    events: Vec<Event>,
}

impl Run {
    fn summary(&self) -> &Summary {
        self.summary.as_ref().expect("run failed")
    }

    /// Files of all `Ok` events, in order.
    fn files(&self) -> Vec<PathBuf> {
        self.events
            .iter()
            .filter_map(|e| match e {
                Event::Ok(shot) => Some(shot.file.clone()),
                _ => None,
            })
            .collect()
    }

    fn file(&self) -> PathBuf {
        let files = self.files();
        assert_eq!(
            files.len(),
            1,
            "expected one shot, events: {:#?}",
            self.events
        );
        files[0].clone()
    }
}

async fn run_with(
    urls: Vec<Url>,
    settings: Settings,
    browser: &Path,
    cancel_on_first_ok: bool,
) -> Run {
    let events = Arc::new(Mutex::new(Vec::new()));
    let cancel = CancellationToken::new();
    let (sink, token) = (events.clone(), cancel.clone());
    let summary = shoot(
        Job {
            urls,
            settings,
            name: None,
        },
        browser,
        move |event| {
            if cancel_on_first_ok && matches!(event, Event::Ok(_)) {
                token.cancel();
            }
            sink.lock().unwrap().push(event);
        },
        cancel,
    )
    .await;
    let events = events.lock().unwrap().clone();
    Run { summary, events }
}

async fn run(urls: Vec<Url>, settings: Settings) -> Run {
    let browser = support::browser().await;
    run_with(urls, settings, &browser, false).await
}

async fn shot(path: &str, settings: Settings) -> Run {
    let site = support::serve().await;
    run(vec![site.join(path).unwrap()], settings).await
}

#[tokio::test]
async fn full_page_height_and_dpr() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "basic.html",
        Settings {
            dpr: 2.0,
            ..settings(dir.path())
        },
    )
    .await;
    assert_eq!(support::dimensions(&r.file()), (800, 6000));
}

#[tokio::test]
async fn viewport_height_sections_keep_their_height() {
    // Like Playwright: the capture must not resize the viewport, or the 100vh hero
    // would grow to the full page height.
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "hero.html",
        Settings {
            dpr: 2.0,
            ..settings(dir.path())
        },
    )
    .await;
    let file = r.file();
    assert_eq!(support::dimensions(&file), (800, (600 + 3000) * 2));
    assert_eq!(support::pixel(&file, 10, 1190), MAGENTA);
    assert_ne!(support::pixel(&file, 10, 1210), MAGENTA);
}

#[tokio::test]
async fn dark_and_light_via_media() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "basic.html",
        Settings {
            themes: vec![Theme::Light, Theme::Dark],
            ..settings(dir.path())
        },
    )
    .await;
    let files = r.files();
    assert_eq!(files.len(), 2);
    assert!(files[0].to_string_lossy().ends_with("_light.png"));
    assert!(files[1].to_string_lossy().ends_with("_dark.png"));
    assert_eq!(support::pixel(&files[0], 10, 10), WHITE);
    assert_eq!(support::pixel(&files[1], 10, 10), BLACK);
}

#[tokio::test]
async fn lazy_image_loaded() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot("lazy.html", settings(dir.path())).await;
    assert_eq!(support::pixel(&r.file(), 50, 5050), RED);
}

#[tokio::test]
async fn many_fast_requests_do_not_stall_network_idle() {
    // The start and end events of a request reach the idle tracker through separate
    // listeners; an end seen before its start must not leave the request in flight
    // until the 15 s network-idle cap.
    // A stall shows as the cap's 15 s on top of a plain page's run, which
    // takes the browser start and the capture steps; a slow machine slows
    // both runs alike.
    let dir = tempfile::tempdir().unwrap();
    let site = support::serve().await;
    let browser = support::browser().await;
    let timed = |page: &str| {
        let (url, settings, browser) = (
            site.join(page).unwrap(),
            settings(dir.path()),
            browser.clone(),
        );
        async move {
            let started = Instant::now();
            let r = run_with(vec![url], settings, &browser, false).await;
            (r, started.elapsed())
        }
    };
    let (_, plain) = timed("plain.html").await;
    let (r, elapsed) = timed("requests.html").await;
    assert_eq!(support::pixel(&r.file(), 5, 5), RED);
    let extra = elapsed.saturating_sub(plain);
    assert!(
        extra < Duration::from_secs(12),
        "network idle stalled: {elapsed:?}, a plain page took {plain:?}"
    );
}

#[tokio::test]
async fn reveal_blocks_visible() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot("reveal.html", settings(dir.path())).await;
    assert_eq!(support::pixel(&r.file(), 100, 2100), GREEN);
}

#[tokio::test]
async fn cookie_banner_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot("banner.html", settings(dir.path())).await;
    assert_ne!(support::pixel(&r.file(), 10, 10), RED);
}

#[tokio::test]
async fn user_hide_applies() {
    let dir = tempfile::tempdir().unwrap();
    let file = shot("banner.html", settings(dir.path())).await.file();
    assert_eq!(
        support::pixel(&file, 10, 350),
        RED,
        "promo visible without --hide"
    );

    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "banner.html",
        Settings {
            hide: vec![".promo".into()],
            ..settings(dir.path())
        },
    )
    .await;
    assert_eq!(support::pixel(&r.file(), 10, 350), WHITE);
}

#[tokio::test]
async fn invalid_selector_does_not_disable_others() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "banner.html",
        Settings {
            // `[data-x` would swallow every later rule if the rules were one stylesheet text.
            hide: vec!["#".into(), "[data-x".into(), ".promo".into()],
            ..settings(dir.path())
        },
    )
    .await;
    let file = r.file();
    assert_eq!(
        support::pixel(&file, 10, 350),
        WHITE,
        "user selector .promo"
    );
    assert_ne!(support::pixel(&file, 10, 10), RED, "built-in banner hiding");
}

#[tokio::test]
async fn strict_csp_does_not_disable_hiding() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "csp",
        Settings {
            hide: vec![".promo".into()],
            ..settings(dir.path())
        },
    )
    .await;
    let file = r.file();
    assert_ne!(support::pixel(&file, 10, 10), RED, "built-in banner hiding");
    assert_eq!(
        support::pixel(&file, 10, 350),
        WHITE,
        "user selector .promo"
    );
}

#[tokio::test]
async fn alert_on_load_is_dismissed() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "alert.html",
        Settings {
            timeout: 8000,
            ..settings(dir.path())
        },
    )
    .await;
    assert_eq!(support::pixel(&r.file(), 10, 10), GREEN);
}

#[tokio::test]
async fn scroller_keeps_position() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot("scroller.html", settings(dir.path())).await;
    assert_eq!(support::pixel(&r.file(), 200, 100), GREEN);
}

#[tokio::test]
async fn storage_theme_key_sets_theme() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "storage.html",
        Settings {
            themes: vec![Theme::Dark],
            storage_theme_key: Some("site-theme".into()),
            ..settings(dir.path())
        },
    )
    .await;
    assert_eq!(support::pixel(&r.file(), 10, 10), BLUE);

    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "storage.html",
        Settings {
            themes: vec![Theme::Dark],
            ..settings(dir.path())
        },
    )
    .await;
    assert_eq!(
        support::pixel(&r.file(), 10, 10),
        WHITE,
        "no key, no storage"
    );
}

#[tokio::test]
async fn cookie_set_before_navigation() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "cookie-check",
        Settings {
            cookies: vec![Cookie {
                name: "intro".into(),
                value: "1".into(),
            }],
            ..settings(dir.path())
        },
    )
    .await;
    assert_eq!(support::pixel(&r.file(), 10, 10), GREEN);
}

#[tokio::test]
async fn mobile_emulation_below_768() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot(
        "mobile.html",
        Settings {
            sizes: vec!["390x700".into(), "1000x700".into()],
            mobile: true,
            ..settings(dir.path())
        },
    )
    .await;
    let files = r.files();
    assert_eq!(files.len(), 2);
    assert_eq!(
        support::pixel(&files[0], 10, 10),
        GREEN,
        "390 wide is mobile"
    );
    assert_ne!(
        support::pixel(&files[1], 10, 10),
        GREEN,
        "1000 wide is desktop"
    );
}

#[tokio::test]
async fn http_404_warns() {
    let dir = tempfile::tempdir().unwrap();
    let r = shot("missing", settings(dir.path())).await;
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::Warn { message, .. } if message == "HTTP 404")),
        "events: {:#?}",
        r.events
    );
    assert!(r.file().is_file());
}

#[tokio::test]
async fn timeout_errors_and_continues() {
    let dir = tempfile::tempdir().unwrap();
    let site = support::serve().await;
    let r = run(
        vec![site.join("slow").unwrap(), site.join("basic.html").unwrap()],
        Settings {
            timeout: 1000,
            ..settings(dir.path())
        },
    )
    .await;
    let errors = r
        .events
        .iter()
        .filter(|e| matches!(e, Event::Error { .. }))
        .count();
    assert_eq!(errors, 1, "events: {:#?}", r.events);
    assert_eq!(r.files().len(), 1);
    let s = r.summary();
    assert_eq!((s.total, s.done, s.failed), (2, 2, 1));
    assert!(matches!(r.events.last(), Some(Event::End(_))));
}

#[tokio::test]
async fn cancel_after_a_shot_stops_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let site = support::serve().await;
    let browser = support::browser().await;
    let r = run_with(
        vec![
            site.join("basic.html").unwrap(),
            site.join("banner.html").unwrap(),
        ],
        Settings {
            themes: vec![Theme::Light, Theme::Dark],
            ..settings(dir.path())
        },
        &browser,
        true,
    )
    .await;
    let s = r.summary();
    assert!(s.aborted);
    assert_eq!((s.total, s.done, s.failed), (4, 1, 0));
    assert_eq!(r.files().len(), 1);
}

#[tokio::test]
async fn cancel_aborts_a_shot_in_progress() {
    // A page that never finishes loading, without a navigation timeout: only the
    // abort can end the shot.
    let dir = tempfile::tempdir().unwrap();
    let site = support::serve().await;
    let browser = support::browser().await;
    let events = Arc::new(Mutex::new(Vec::new()));
    let cancelled_at = Arc::new(Mutex::new(None::<Instant>));
    let cancel = CancellationToken::new();
    let (sink, token, at) = (events.clone(), cancel.clone(), cancelled_at.clone());
    let summary = tokio::time::timeout(
        Duration::from_secs(60),
        shoot(
            Job {
                urls: vec![site.join("hang").unwrap(), site.join("basic.html").unwrap()],
                settings: Settings {
                    timeout: 0,
                    ..settings(dir.path())
                },
                name: None,
            },
            &browser,
            move |event| {
                if matches!(event, Event::Shot(_)) && at.lock().unwrap().is_none() {
                    let (token, at) = (token.clone(), at.clone());
                    *at.lock().unwrap() = Some(Instant::now() + Duration::from_secs(1));
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        *at.lock().unwrap() = Some(Instant::now());
                        token.cancel();
                    });
                }
                sink.lock().unwrap().push(event);
            },
            cancel,
        ),
    )
    .await
    .expect("an aborted run must end")
    .expect("run failed");
    let since_cancel = cancelled_at.lock().unwrap().unwrap().elapsed();
    assert!(
        since_cancel < Duration::from_secs(5),
        "shoot returned {since_cancel:?} after the cancel"
    );
    let events = events.lock().unwrap();
    assert!(summary.aborted);
    assert_eq!((summary.total, summary.done, summary.failed), (2, 0, 0));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Ok(_) | Event::Error { .. })),
        "events: {events:#?}"
    );
    assert_eq!(events.last(), Some(&Event::End(summary)));
}

#[tokio::test]
async fn capture_stops_on_infinite_scroll() {
    let dir = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let r = tokio::time::timeout(
        Duration::from_secs(90),
        shot("infinite", settings(dir.path())),
    )
    .await
    .expect("capture of an endless page must finish within 90 s");
    assert!(started.elapsed() < Duration::from_secs(90));
    let (_, height) = support::dimensions(&r.file());
    assert!(height >= 50_000, "scrolled to the cap, got {height} px");
}

#[cfg(unix)]
#[tokio::test]
async fn unwritable_out_dir_is_fatal() {
    use std::os::unix::fs::PermissionsExt;
    // SAFETY: `geteuid` only reads the process's user id.
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("skipped: root may write to any folder (running as root)");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    let out = dir.path().join("shots");
    let r = run_with(
        vec![Url::parse("http://127.0.0.1:9/").unwrap()],
        settings(&out),
        Path::new("/nonexistent/shotix-test-browser"),
        false,
    )
    .await;
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        matches!(r.summary, Err(EngineError::OutDir { .. })),
        "{:?}",
        r.summary
    );
    assert!(
        matches!(r.events.as_slice(), [Event::Fatal { .. }]),
        "events: {:#?}",
        r.events
    );
}

#[tokio::test]
async fn missing_browser_is_fatal() {
    let dir = tempfile::tempdir().unwrap();
    let r = run_with(
        vec![Url::parse("http://127.0.0.1:9/").unwrap()],
        settings(dir.path()),
        Path::new("/nonexistent/shotix-test-browser"),
        false,
    )
    .await;
    assert!(
        matches!(r.summary, Err(EngineError::Browser { .. })),
        "{:?}",
        r.summary
    );
    assert!(
        matches!(r.events.last(), Some(Event::Fatal { .. })),
        "events: {:#?}",
        r.events
    );
}

#[tokio::test]
async fn file_names_follow_namer() {
    let dir = tempfile::tempdir().unwrap();
    let site = support::serve().await;
    let port = site.port().unwrap();
    let r = run(
        vec![
            site.join("basic.html").unwrap(),
            site.join("basic.html?again=1").unwrap(),
        ],
        settings(dir.path()),
    )
    .await;
    let names: Vec<String> = r
        .files()
        .iter()
        .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            format!("127.0.0.1-{port}_basic-html_400_light.png"),
            format!("127.0.0.1-{port}_basic-html_400_light-2.png"),
        ]
    );
    for f in r.files() {
        assert!(f.is_absolute(), "{}", f.display());
        assert!(f.is_file(), "{}", f.display());
    }
}

#[tokio::test]
async fn a_run_records_its_browser_while_it_runs() {
    let dir = tempfile::tempdir().unwrap();
    let site = support::serve().await;
    let browser = support::browser().await;
    let processes = BrowserProcesses::default();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (watch, sink) = (processes.clone(), seen.clone());
    let summary = shoot_recorded(
        Job {
            urls: vec![site.join("basic.html").unwrap()],
            settings: settings(dir.path()),
            name: None,
        },
        &browser,
        move |event| {
            if matches!(event, Event::Shot(_)) {
                sink.lock().unwrap().extend(watch.pids());
            }
        },
        CancellationToken::new(),
        &processes,
    )
    .await
    .unwrap();
    assert_eq!(summary.done, 1);
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "the browser was not recorded"
    );
    assert!(
        processes.pids().is_empty(),
        "a closed browser stays recorded"
    );
}
