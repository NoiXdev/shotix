//! The `shotix` command: parses arguments, resolves the browser and runs a capture.

mod args;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use args::{Args, CliError};
use clap::{CommandFactory, Parser};
use shotix_core::browser::{self, BrowserSource, DEFAULT_BASE_URL};
use shotix_core::engine::{self, EngineError};
use shotix_core::events::Event;
use shotix_core::library::{Library, LoadOutcome};
use shotix_core::paths;
use tokio_util::sync::CancellationToken;

/// At most this often a download progress event is printed.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

fn main() -> ExitCode {
    let args = Args::parse();
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cannot start async runtime: {e}");
            return ExitCode::from(1);
        }
    };
    match runtime.block_on(run(args)) {
        Ok(code) => code,
        Err(CliError::Usage(m)) => {
            eprintln!("error: {m}");
            ExitCode::from(2)
        }
        Err(CliError::Runtime(m)) => {
            eprintln!("{m}");
            ExitCode::from(1)
        }
    }
}

/// Loads the library read-only; it is never written by the CLI.
fn load_library() -> Library {
    let pictures = dirs::picture_dir().unwrap_or_else(|| PathBuf::from("."));
    let path = paths::library_path();
    let (lib, outcome) = Library::load(&path, &pictures);
    match outcome {
        LoadOutcome::Fresh | LoadOutcome::Loaded => {}
        LoadOutcome::Recovered { moved_to } => eprintln!(
            "warning: unreadable library moved to {}; using defaults",
            moved_to.display()
        ),
        LoadOutcome::TooNew { found } => eprintln!(
            "warning: library was written by a newer version (schema {found}); using defaults"
        ),
        LoadOutcome::RecoveryFailed { error } => {
            eprintln!("warning: unreadable library ({error}); using defaults")
        }
    }
    lib
}

fn print_event(event: &Event, json: bool) {
    if json {
        if let Ok(line) = serde_json::to_string(event) {
            println!("{line}");
        }
        return;
    }
    match event {
        Event::Ok(s) => println!("✓ {}", s.file.display()),
        Event::Warn { shot, message } => eprintln!("  ! {message} for {}", shot.url),
        Event::Error { shot, message } => {
            eprintln!(
                "✗ {} @ {} {}: {message}",
                shot.url,
                shot.width,
                shot.theme.as_str()
            )
        }
        Event::Fatal { message } => eprintln!("{message}"),
        _ => {}
    }
}

async fn run(args: Args) -> Result<ExitCode, CliError> {
    let json = args.json;
    let chrome = args.chrome.clone();
    let lib = load_library();
    let job = args.into_job(Some(&lib))?;
    if job.urls.is_empty() {
        let _ = Args::command().print_help();
        println!();
        return Ok(ExitCode::from(1));
    }

    let cancel = CancellationToken::new();
    {
        let cancel = cancel.clone();
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                cancel.cancel();
            }
        });
    }

    let source = browser::resolve(chrome, std::env::var_os("SHOTIX_CHROME"), &lib.browser);
    let browser_path = match source {
        BrowserSource::Path(p) => p,
        BrowserSource::Builtin => ensure_builtin(json, &cancel).await?,
    };

    let result = engine::shoot(
        job,
        &browser_path,
        move |event| print_event(&event, json),
        cancel,
    )
    .await;
    match result {
        Ok(summary) if summary.failed == 0 && !summary.aborted => Ok(ExitCode::SUCCESS),
        Ok(_) => Ok(ExitCode::from(1)),
        // The engine already reported the failure as a `fatal` event (printed above).
        Err(EngineError::Settings(e)) => Err(CliError::Usage(e.to_string())),
        Err(_) => Ok(ExitCode::from(1)),
    }
}

async fn ensure_builtin(json: bool, cancel: &CancellationToken) -> Result<PathBuf, CliError> {
    let last = std::sync::Mutex::new(None::<Instant>);
    let result = browser::ensure_builtin(
        &paths::browser_root(),
        DEFAULT_BASE_URL,
        |p| {
            let mut last = last.lock().unwrap();
            let done = p.total.is_some_and(|t| p.received >= t);
            if !done && last.is_some_and(|t| t.elapsed() < PROGRESS_INTERVAL) {
                return;
            }
            *last = Some(Instant::now());
            if json {
                print_event(
                    &Event::BrowserDownload {
                        received: p.received,
                        total: p.total,
                    },
                    true,
                );
            } else {
                let mb = |b: u64| b / 1_000_000;
                match p.total {
                    Some(t) => eprint!("\rDownloading browser … {}/{} MB", mb(p.received), mb(t)),
                    None => eprint!("\rDownloading browser … {} MB", mb(p.received)),
                }
                let _ = std::io::stderr().flush();
            }
        },
        cancel,
    )
    .await;
    if !json && last.lock().unwrap().is_some() {
        eprintln!();
    }
    result.map_err(|e| CliError::Runtime(format!("cannot provide the browser: {e}")))
}
