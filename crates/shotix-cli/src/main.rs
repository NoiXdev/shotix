//! The `shotix` command: parses arguments, resolves the browser and runs a capture.

mod args;

use std::cell::OnceCell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use args::{Args, CliError};
use clap::{CommandFactory, Parser};
use shotix_core::browser::{self, BrowserSource, DEFAULT_BASE_URL};
use shotix_core::engine::{self, EngineError, Job};
use shotix_core::events::{Event, Summary};
use shotix_core::library::{BrowserChoice, Library};
use shotix_core::paths;
use tokio_util::sync::CancellationToken;

/// At most this often a download progress event is printed.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
/// Exit code when stdout was closed early (`| head`): 128 + SIGPIPE, as a shell
/// reports a process killed by it.
const EXIT_STDOUT_CLOSED: u8 = 141;
/// Exit code after a second Ctrl+C: 128 + SIGINT.
const EXIT_INTERRUPTED: i32 = 130;

fn main() -> ExitCode {
    let args = Args::parse();
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(r) => r,
        Err(e) => {
            error_line(format_args!("cannot start async runtime: {e}"));
            return ExitCode::from(1);
        }
    };
    match runtime.block_on(run(args)) {
        Ok(code) => code,
        Err(CliError::Usage(m)) => {
            error_line(format_args!("error: {m}"));
            ExitCode::from(2)
        }
        Err(CliError::Runtime(m)) => {
            error_line(format_args!("{m}"));
            ExitCode::from(1)
        }
    }
}

/// One line on stderr. A closed stderr is ignored instead of panicking.
fn error_line(line: std::fmt::Arguments) {
    let _ = writeln!(io::stderr().lock(), "{line}");
}

/// Prints events. When stdout is closed early (`--json | head -1`), printing
/// stops and the run is cancelled, quietly.
struct Output {
    json: bool,
    cancel: CancellationToken,
    closed: AtomicBool,
}

impl Output {
    fn stdout_line(&self, line: std::fmt::Arguments) {
        if self.closed.load(Ordering::Relaxed) {
            return;
        }
        if let Err(e) = writeln!(io::stdout().lock(), "{line}")
            && e.kind() == io::ErrorKind::BrokenPipe
        {
            self.closed.store(true, Ordering::Relaxed);
            self.cancel.cancel();
        }
    }

    fn event(&self, event: &Event) {
        if self.json {
            if let Ok(line) = serde_json::to_string(event) {
                self.stdout_line(format_args!("{line}"));
            }
            return;
        }
        match event {
            Event::Ok(s) => self.stdout_line(format_args!("✓ {}", s.file.display())),
            Event::Warn { shot, message } => {
                error_line(format_args!("  ! {message} for {}", shot.url))
            }
            Event::Error { shot, message } => error_line(format_args!(
                "✗ {} @ {} {}: {message}",
                shot.url,
                shot.width,
                shot.theme.as_str()
            )),
            Event::Fatal { message } => error_line(format_args!("{message}")),
            _ => {}
        }
    }

    /// The exit code for `code`, unless stdout was closed early.
    fn exit_code(&self, code: ExitCode) -> ExitCode {
        if self.closed.load(Ordering::Relaxed) {
            ExitCode::from(EXIT_STDOUT_CLOSED)
        } else {
            code
        }
    }
}

/// The library, read on first use only and never written by the CLI.
struct LibraryAccess {
    path: PathBuf,
    library: OnceCell<Result<Library, String>>,
}

impl LibraryAccess {
    fn new(path: PathBuf) -> Self {
        LibraryAccess {
            path,
            library: OnceCell::new(),
        }
    }

    /// The library; without a library file, the defaults.
    fn get(&self) -> Result<&Library, &str> {
        self.library
            .get_or_init(|| {
                let pictures = dirs::picture_dir().unwrap_or_else(|| PathBuf::from("."));
                match Library::load_read_only(&self.path, &pictures) {
                    Ok(Some(lib)) => Ok(lib),
                    Ok(None) => Ok(Library::default_for(&pictures)),
                    Err(e) => Err(format!(
                        "cannot use the library {}: {e}",
                        self.path.display()
                    )),
                }
            })
            .as_ref()
            .map_err(String::as_str)
    }

    /// The library for looking up a name given to `--collection` or `--preset`.
    fn for_names(&self) -> Result<&Library, CliError> {
        self.get().map_err(|e| CliError::Runtime(e.to_string()))
    }

    /// The browser setting; an unreadable library means the built-in browser.
    fn browser_choice(&self) -> BrowserChoice {
        match self.get() {
            Ok(lib) => lib.browser.clone(),
            Err(e) => {
                error_line(format_args!("warning: {e}; using the built-in browser"));
                BrowserChoice::Builtin
            }
        }
    }
}

/// A stream of Ctrl+C presses; `None` when it ends.
trait Interrupts {
    async fn next(&mut self) -> Option<()>;
}

#[cfg(unix)]
impl Interrupts for tokio::signal::unix::Signal {
    async fn next(&mut self) -> Option<()> {
        self.recv().await
    }
}

#[cfg(windows)]
impl Interrupts for tokio::signal::windows::CtrlC {
    async fn next(&mut self) -> Option<()> {
        self.recv().await
    }
}

/// First Ctrl+C: a notice, then the run is cancelled (the shot in progress is
/// aborted). Second Ctrl+C: exit at once.
///
/// The listener is installed here, before the run starts, so no press is lost
/// between the two.
fn watch_interrupts(cancel: CancellationToken) {
    #[cfg(unix)]
    let interrupts = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt());
    #[cfg(windows)]
    let interrupts = tokio::signal::windows::ctrl_c();
    let Ok(interrupts) = interrupts else {
        return;
    };
    tokio::spawn(async move {
        handle_interrupts(
            interrupts,
            &cancel,
            || {
                error_line(format_args!(
                    "Stopping … (press Ctrl+C again to quit immediately)"
                ))
            },
            || std::process::exit(EXIT_INTERRUPTED),
        )
        .await;
    });
}

async fn handle_interrupts(
    mut interrupts: impl Interrupts,
    cancel: &CancellationToken,
    notice: impl FnOnce(),
    exit: impl FnOnce(),
) {
    if interrupts.next().await.is_none() {
        return;
    }
    notice();
    cancel.cancel();
    if interrupts.next().await.is_some() {
        exit();
    }
}

async fn run(args: Args) -> Result<ExitCode, CliError> {
    let json = args.json;
    let chrome = args.chrome.clone();
    let library = LibraryAccess::new(paths::library_path());
    let job = args.into_job(|| library.for_names())?;
    if job.urls.is_empty() {
        let mut stdout = io::stdout().lock();
        let _ = Args::command().write_help(&mut stdout);
        let _ = writeln!(stdout);
        return Ok(ExitCode::from(1));
    }

    let cancel = CancellationToken::new();
    watch_interrupts(cancel.clone());
    let output = Output {
        json,
        cancel: cancel.clone(),
        closed: AtomicBool::new(false),
    };

    let env = std::env::var_os("SHOTIX_CHROME").filter(|e| !e.is_empty());
    let choice = if chrome.is_none() && env.is_none() {
        library.browser_choice()
    } else {
        BrowserChoice::Builtin
    };
    let browser_path = match browser::resolve(chrome, env, &choice) {
        BrowserSource::Path(p) => p,
        BrowserSource::Builtin => match ensure_builtin(&output, &cancel).await {
            Ok(path) => path,
            Err(message) => {
                output.event(&Event::Fatal { message });
                if json {
                    output.event(&Event::End(unstarted_summary(&job, &cancel)));
                }
                return Ok(output.exit_code(ExitCode::from(1)));
            }
        },
    };

    let result = engine::shoot(job, &browser_path, |event| output.event(&event), cancel).await;
    let code = match result {
        Ok(summary) if summary.failed == 0 && !summary.aborted => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(1),
        // The engine already reported the failure as a `fatal` event (printed above).
        Err(EngineError::Settings(e)) => return Err(CliError::Usage(e.to_string())),
        Err(_) => ExitCode::from(1),
    };
    Ok(output.exit_code(code))
}

/// The summary of a run that ended before its first shot.
fn unstarted_summary(job: &Job, cancel: &CancellationToken) -> Summary {
    let out: &Path = &job.settings.out;
    Summary {
        total: job.urls.len() * job.settings.sizes.len() * job.settings.themes.len(),
        done: 0,
        failed: 0,
        out: std::path::absolute(out).unwrap_or_else(|_| out.to_path_buf()),
        aborted: cancel.is_cancelled(),
    }
}

/// Provides the built-in browser; the error is a message for a `fatal` event.
async fn ensure_builtin(output: &Output, cancel: &CancellationToken) -> Result<PathBuf, String> {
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
            if output.json {
                output.event(&Event::BrowserDownload {
                    received: p.received,
                    total: p.total,
                });
            } else {
                let mb = |b: u64| b / 1_000_000;
                let mut stderr = io::stderr().lock();
                let _ = match p.total {
                    Some(t) => write!(
                        stderr,
                        "\rDownloading browser … {}/{} MB",
                        mb(p.received),
                        mb(t)
                    ),
                    None => write!(stderr, "\rDownloading browser … {} MB", mb(p.received)),
                };
                let _ = stderr.flush();
            }
        },
        cancel,
    )
    .await;
    if !output.json && last.lock().unwrap().is_some() {
        error_line(format_args!(""));
    }
    result.map_err(|e| format!("cannot provide the browser: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// `n` presses, then the stream ends.
    struct Presses(usize);

    impl Interrupts for Presses {
        async fn next(&mut self) -> Option<()> {
            let more = self.0 > 0;
            self.0 = self.0.saturating_sub(1);
            more.then_some(())
        }
    }

    /// Feeds `presses` interrupts; returns (cancelled, notices, exited).
    async fn interrupts(presses: usize) -> (bool, usize, bool) {
        let cancel = CancellationToken::new();
        let notices = Cell::new(0);
        let exited = Cell::new(false);
        handle_interrupts(
            Presses(presses),
            &cancel,
            || notices.set(notices.get() + 1),
            || exited.set(true),
        )
        .await;
        (cancel.is_cancelled(), notices.get(), exited.get())
    }

    #[tokio::test]
    async fn first_interrupt_cancels_second_exits() {
        assert_eq!(interrupts(0).await, (false, 0, false));
        assert_eq!(interrupts(1).await, (true, 1, false));
        assert_eq!(interrupts(2).await, (true, 1, true));
    }
}
