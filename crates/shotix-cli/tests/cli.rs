use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use axum::Router;
use axum::http::StatusCode;
use axum::response::Html;
use axum::routing::get;
use shotix_core::browser::{CHROME_VERSION, Platform};

const PAGE: &str =
    "<!doctype html><html><body style=\"margin:0;height:600px;background:#0a0\"></body></html>";

/// Fixture site on its own thread: `/` (ok), `/missing` (404), `/slow` (5 s),
/// `/hang` (never responds).
fn serve() -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let app = Router::new()
                .route("/", get(|| async { Html(PAGE) }))
                .route(
                    "/missing",
                    get(|| async { (StatusCode::NOT_FOUND, Html(PAGE)) }),
                )
                .route("/hang", get(std::future::pending::<Html<&str>>))
                .route(
                    "/slow",
                    get(|| async {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                        Html(PAGE)
                    }),
                );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap()).unwrap();
            axum::serve(listener, app).await.unwrap();
        });
    });
    format!("http://{}", rx.recv().unwrap())
}

fn browser() -> PathBuf {
    if let Some(p) = std::env::var_os("SHOTIX_TEST_CHROME").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-browser")
        .join(CHROME_VERSION)
        .join(Platform::current().unwrap().executable())
}

fn shotix(home: &Path) -> Command {
    let mut cmd = Command::cargo_bin("shotix").unwrap();
    cmd.env("SHOTIX_HOME", home)
        .env("SHOTIX_CHROME", browser())
        .current_dir(home);
    cmd
}

#[test]
fn no_urls_prints_help_exit_1() {
    let home = tempfile::tempdir().unwrap();
    let out = shotix(home.path()).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("Usage:"));
}

#[test]
fn unknown_flag_exit_2() {
    let home = tempfile::tempdir().unwrap();
    shotix(home.path())
        .args(["https://a.test/", "--bogus"])
        .assert()
        .code(2);
}

#[test]
fn sizes_and_widths_conflict_exit_2() {
    let home = tempfile::tempdir().unwrap();
    shotix(home.path())
        .args(["https://a.test/", "--sizes", "100x100", "--widths", "100"])
        .assert()
        .code(2);
}

#[test]
fn invalid_dpr_exit_2_with_message() {
    let home = tempfile::tempdir().unwrap();
    let out = shotix(home.path())
        .args(["https://a.test/", "--dpr", "0"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.starts_with("error: invalid device pixel ratio 0"),
        "{stderr}"
    );
}

#[test]
fn unknown_collection_name_exit_1() {
    let home = tempfile::tempdir().unwrap();
    let out = shotix(home.path())
        .args(["--collection", "nope"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("nope"));
}

#[test]
fn json_mode_emits_ndjson() {
    let home = tempfile::tempdir().unwrap();
    let site = serve();
    let out = shotix(home.path())
        .args([
            &format!("{site}/"),
            "--widths",
            "400",
            "--json",
            "--out",
            "shots",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let events: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("every stdout line is JSON"))
        .collect();
    assert_eq!(events.first().unwrap()["type"], "start");
    let end = events.last().unwrap();
    assert_eq!(end["type"], "end");
    assert_eq!(end["done"], 1);
    assert!(events.iter().any(|e| e["type"] == "ok"));
    assert_eq!(home.path().join("shots").read_dir().unwrap().count(), 1);
}

#[test]
fn text_mode_and_missing_page_is_a_warning() {
    let home = tempfile::tempdir().unwrap();
    let site = serve();
    let out = shotix(home.path())
        .args([
            &format!("{site}/missing"),
            "--widths",
            "400",
            "--out",
            "shots",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("✓ "), "{stdout}");
    assert!(stdout.trim_end().ends_with(".png"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("  ! "));
}

#[test]
fn exit_code_1_on_failed_shot() {
    let home = tempfile::tempdir().unwrap();
    let site = serve();
    let out = shotix(home.path())
        .args([
            &format!("{site}/slow"),
            "--widths",
            "400",
            "--timeout",
            "500",
            "--out",
            "shots",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("✗ "));
}

#[test]
fn widths_use_height() {
    let home = tempfile::tempdir().unwrap();
    let site = serve();
    let out = shotix(home.path())
        .args([
            &format!("{site}/"),
            "--widths",
            "400,300",
            "--height",
            "500",
            "--json",
            "--out",
            "shots",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let shots: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter(|e| e["type"] == "ok")
        .collect();
    assert_eq!(shots.len(), 2);
    assert!(shots.iter().all(|s| s["height"] == 500));
    assert_eq!(shots[0]["width"], 400);
    assert_eq!(shots[1]["width"], 300);
}

/// The library file and everything next to it, sorted.
fn config_files(home: &Path) -> Vec<(String, String)> {
    let mut files: Vec<_> = std::fs::read_dir(home.join("config"))
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read_to_string(e.path()).unwrap_or_default(),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn corrupt_library_is_never_touched() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("config")).unwrap();
    std::fs::write(home.path().join("config/library.json"), "{oops").unwrap();
    let untouched = vec![("library.json".to_string(), "{oops".to_string())];

    // A name needs the library: a clear error.
    let out = shotix(home.path())
        .args(["https://a.test/", "--collection", "mine"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("library"), "{stderr}");
    assert!(stderr.contains("mine"), "{stderr}");
    assert_eq!(config_files(home.path()), untouched);

    // Neither names nor the browser choice need it: not even read.
    let site = serve();
    let out = shotix(home.path())
        .args([&format!("{site}/"), "--widths", "400", "--out", "shots"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).is_empty());
    assert_eq!(config_files(home.path()), untouched);
}

/// Without `--chrome` and `SHOTIX_CHROME` the browser choice comes from the
/// library; an unreadable one falls back to the built-in browser with a warning.
#[cfg(unix)]
#[test]
fn unreadable_library_falls_back_to_the_builtin_browser() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("config")).unwrap();
    std::fs::write(home.path().join("config/library.json"), "{oops").unwrap();
    // The built-in browser, already "installed" (linked to the test browser).
    let installed = home.path().join("data/browser").join(CHROME_VERSION);
    std::fs::create_dir_all(&installed).unwrap();
    let browser_dir = browser().parent().unwrap().to_path_buf();
    std::os::unix::fs::symlink(
        &browser_dir,
        installed.join(browser_dir.file_name().unwrap()),
    )
    .unwrap();

    let site = serve();
    let out = shotix(home.path())
        .env_remove("SHOTIX_CHROME")
        .args([&format!("{site}/"), "--widths", "400", "--out", "shots"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("warning:"), "{stderr}");
    assert!(stderr.contains("built-in browser"), "{stderr}");
    assert_eq!(
        config_files(home.path()),
        [("library.json".to_string(), "{oops".to_string())]
    );
}

#[test]
fn browser_failure_in_json_mode_ends_with_fatal_and_end() {
    let home = tempfile::tempdir().unwrap();
    // The browser folder cannot be created: `data` is a file.
    std::fs::write(home.path().join("data"), "").unwrap();
    let out = shotix(home.path())
        .env_remove("SHOTIX_CHROME")
        .args(["https://a.test/", "--widths", "400,300", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let events: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("every stdout line is JSON"))
        .collect();
    let types: Vec<_> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["fatal", "end"], "{events:?}");
    assert!(events[0]["message"].as_str().unwrap().contains("browser"));
    assert_eq!(events[1]["total"], 2);
    assert_eq!(events[1]["done"], 0);
}

/// Waits up to `limit` for `child` to exit.
fn wait_for(child: &mut std::process::Child, limit: Duration) -> std::process::ExitStatus {
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            panic!("shotix did not exit within {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn closed_stdout_exits_quietly() {
    use std::io::{BufRead, Read};
    use std::process::Stdio;
    let home = tempfile::tempdir().unwrap();
    let site = serve();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_shotix"))
        .env("SHOTIX_HOME", home.path())
        .env("SHOTIX_CHROME", browser())
        .current_dir(home.path())
        .args([
            &format!("{site}/"),
            "--widths",
            "400,300,200",
            "--json",
            "--out",
            "shots",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Like `| head -1`: read one line, then close the pipe.
    let mut first = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    assert!(first.contains("\"start\""), "{first}");
    let status = wait_for(&mut child, Duration::from_secs(30));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(stderr.is_empty(), "{stderr}");
    assert_eq!(status.code(), Some(141));
}

/// Ctrl+C in a terminal interrupts the whole foreground process group.
#[cfg(unix)]
#[test]
fn ctrl_c_aborts_the_shot_in_progress() {
    use std::io::{BufRead, Read};
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    let home = tempfile::tempdir().unwrap();
    let site = serve();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_shotix"))
        .env("SHOTIX_HOME", home.path())
        .env("SHOTIX_CHROME", browser())
        .current_dir(home.path())
        .args([
            &format!("{site}/hang"),
            "--widths",
            "400",
            "--timeout",
            "0",
            "--json",
            "--out",
            "shots",
        ])
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("\"shot\"") {
        line.clear();
        assert!(stdout.read_line(&mut line).unwrap() > 0, "no shot event");
    }
    std::thread::sleep(Duration::from_millis(500));
    let interrupted = std::time::Instant::now();
    let kill = std::process::Command::new("kill")
        .args(["-INT", "--", &format!("-{}", child.id())])
        .status()
        .unwrap();
    assert!(kill.success());
    let status = wait_for(&mut child, Duration::from_secs(5));
    assert!(interrupted.elapsed() < Duration::from_secs(5));
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    let end: serde_json::Value = serde_json::from_str(rest.lines().last().unwrap()).unwrap();
    assert_eq!(end["type"], "end");
    assert_eq!(end["aborted"], true);
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(stderr.contains("Ctrl+C again"), "{stderr}");
    assert_eq!(status.code(), Some(1));
}
