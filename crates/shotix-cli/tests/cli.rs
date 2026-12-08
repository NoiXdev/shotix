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

/// Fixture site on its own thread: `/` (ok), `/missing` (404), `/slow` (5 s).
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
