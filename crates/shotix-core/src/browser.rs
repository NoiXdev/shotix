//! Browser provisioning: Chrome for Testing `chrome-headless-shell` download,
//! browser resolution, version probing and detection of installed browsers.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;

use crate::library::BrowserChoice;

pub const CHROME_VERSION: &str = "158.0.8127.107";
pub const DEFAULT_BASE_URL: &str = "https://storage.googleapis.com/chrome-for-testing-public";

#[derive(Debug, thiserror::Error)]
pub enum BrowserError {
    #[error("no built-in browser is available for this platform")]
    UnsupportedPlatform,
    #[error("download failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("download failed with HTTP status {0}")]
    Status(u16),
    #[error("download incomplete: received {received} of {expected} bytes")]
    Incomplete { received: u64, expected: u64 },
    #[error("download cancelled")]
    Cancelled,
    #[error("browser archive is invalid: {0}")]
    Archive(String),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("browser version probe failed: {0}")]
    Probe(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    MacArm64,
    MacX64,
    Linux64,
    LinuxArm64,
    Win64,
}

impl Platform {
    pub fn current() -> Option<Platform> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("macos", "aarch64") => Some(Platform::MacArm64),
            ("macos", "x86_64") => Some(Platform::MacX64),
            ("linux", "x86_64") => Some(Platform::Linux64),
            ("linux", "aarch64") => Some(Platform::LinuxArm64),
            ("windows", "x86_64") => Some(Platform::Win64),
            _ => None,
        }
    }

    pub fn cft_name(&self) -> &'static str {
        match self {
            Platform::MacArm64 => "mac-arm64",
            Platform::MacX64 => "mac-x64",
            Platform::Linux64 => "linux64",
            Platform::LinuxArm64 => "linux-arm64",
            Platform::Win64 => "win64",
        }
    }

    /// Executable path relative to the version directory.
    pub fn executable(&self) -> PathBuf {
        let exe = if *self == Platform::Win64 {
            "chrome-headless-shell.exe"
        } else {
            "chrome-headless-shell"
        };
        PathBuf::from(format!("chrome-headless-shell-{}", self.cft_name())).join(exe)
    }
}

pub fn download_url(base: &str, version: &str, p: Platform) -> String {
    let name = p.cft_name();
    format!(
        "{}/{version}/{name}/chrome-headless-shell-{name}.zip",
        base.trim_end_matches('/')
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub received: u64,
    pub total: Option<u64>,
}

/// Connect and per-read timeouts of the browser download. There is no total
/// timeout: a slow but steady connection may take as long as it needs.
#[derive(Clone, Copy, Debug)]
struct Timeouts {
    connect: std::time::Duration,
    read: std::time::Duration,
}

const DOWNLOAD_TIMEOUTS: Timeouts = Timeouts {
    connect: std::time::Duration::from_secs(30),
    read: std::time::Duration::from_secs(60),
};

/// Downloads `url` into `zip_path`, failing unless the byte count matches Content-Length.
async fn download(
    url: &str,
    zip_path: &Path,
    timeouts: Timeouts,
    on_progress: &(impl Fn(Progress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<(), BrowserError> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    crate::net::install_crypto_provider();
    let client = reqwest::Client::builder()
        .connect_timeout(timeouts.connect)
        .read_timeout(timeouts.read)
        .build()?;
    let resp = tokio::select! {
        r = client.get(url).send() => r?,
        _ = cancel.cancelled() => return Err(BrowserError::Cancelled),
    };
    if !resp.status().is_success() {
        return Err(BrowserError::Status(resp.status().as_u16()));
    }
    let total = resp.content_length();
    let mut file = tokio::fs::File::create(zip_path).await?;
    let mut stream = resp.bytes_stream();
    let mut received = 0u64;
    loop {
        let chunk = tokio::select! {
            c = stream.next() => c,
            _ = cancel.cancelled() => return Err(BrowserError::Cancelled),
        };
        let Some(chunk) = chunk else { break };
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        received += chunk.len() as u64;
        on_progress(Progress { received, total });
    }
    file.flush().await?;
    if let Some(expected) = total
        && expected != received
    {
        return Err(BrowserError::Incomplete { received, expected });
    }
    Ok(())
}

fn extract(zip_path: &Path, staging: &Path, executable: &Path) -> Result<(), BrowserError> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| BrowserError::Archive(e.to_string()))?;
    archive
        .extract(staging)
        .map_err(|e| BrowserError::Archive(e.to_string()))?;
    let exe = staging.join(executable);
    if !exe.is_file() {
        return Err(BrowserError::Archive(format!(
            "{} missing from archive",
            executable.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Removes everything in `root` except the installed `version` directory.
fn remove_leftovers(root: &Path, version: &str) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy() == version {
            continue;
        }
        let path = entry.path();
        // Best effort: a leftover that cannot be removed must not fail the install.
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Returns the built-in browser, downloading and installing it when missing.
///
/// The install is atomic: the archive is extracted to a staging dir that is
/// renamed to `root/{version}` only after it is complete and valid.
pub async fn ensure_builtin(
    root: &Path,
    base: &str,
    on_progress: impl Fn(Progress) + Send + Sync,
    cancel: &CancellationToken,
) -> Result<PathBuf, BrowserError> {
    let platform = Platform::current().ok_or(BrowserError::UnsupportedPlatform)?;
    let version_dir = root.join(CHROME_VERSION);
    let exe = version_dir.join(platform.executable());
    if exe.is_file() {
        return Ok(exe);
    }

    tokio::fs::create_dir_all(root).await?;
    let zip_path = root.join(format!(".download-{CHROME_VERSION}.zip"));
    let staging = root.join(format!(".staging-{CHROME_VERSION}"));
    let _ = tokio::fs::remove_dir_all(&staging).await;
    let _ = tokio::fs::remove_dir_all(&version_dir).await;

    let result = async {
        download(
            &download_url(base, CHROME_VERSION, platform),
            &zip_path,
            DOWNLOAD_TIMEOUTS,
            &on_progress,
            cancel,
        )
        .await?;
        let (z, s, e) = (zip_path.clone(), staging.clone(), platform.executable());
        tokio::task::spawn_blocking(move || extract(&z, &s, &e))
            .await
            .map_err(|e| std::io::Error::other(e.to_string()))??;
        tokio::fs::rename(&staging, &version_dir).await?;
        Ok::<_, BrowserError>(())
    }
    .await;

    if let Err(e) = result {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        let _ = tokio::fs::remove_file(&zip_path).await;
        return Err(e);
    }
    let root = root.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || remove_leftovers(&root, CHROME_VERSION)).await;
    Ok(exe)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BrowserSource {
    Path(PathBuf),
    Builtin,
}

/// Precedence: `--chrome` flag > `SHOTIX_CHROME` env > library setting > built-in.
pub fn resolve(
    cli: Option<PathBuf>,
    env: Option<OsString>,
    choice: &BrowserChoice,
) -> BrowserSource {
    if let Some(p) = cli {
        return BrowserSource::Path(p);
    }
    if let Some(e) = env.filter(|e| !e.is_empty()) {
        return BrowserSource::Path(PathBuf::from(e));
    }
    match choice {
        BrowserChoice::Custom { path } => BrowserSource::Path(path.clone()),
        BrowserChoice::Builtin => BrowserSource::Builtin,
    }
}

/// Runs `<path> --version` (10 s timeout) and returns the trimmed stdout.
pub async fn probe_version(path: &Path) -> Result<String, BrowserError> {
    let child = tokio::process::Command::new(path)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(10), child)
        .await
        .map_err(|_| BrowserError::Probe("timed out after 10 s".into()))?
        .map_err(|e| BrowserError::Probe(e.to_string()))?;
    if !out.status.success() {
        return Err(BrowserError::Probe(format!("exited with {}", out.status)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    fn current() -> Os {
        match std::env::consts::OS {
            "macos" => Os::Mac,
            "windows" => Os::Windows,
            _ => Os::Linux,
        }
    }
}

/// Every place a browser could live on `os`, in preference order.
fn candidate_paths(
    os: Os,
    home: Option<&Path>,
    env: &dyn Fn(&str) -> Option<OsString>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    match os {
        Os::Mac => {
            let apps = [
                "Google Chrome.app/Contents/MacOS/Google Chrome",
                "Chromium.app/Contents/MacOS/Chromium",
                "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            ];
            let mut bases = vec![PathBuf::from("/Applications")];
            if let Some(h) = home {
                bases.push(h.join("Applications"));
            }
            for base in bases {
                out.extend(apps.iter().map(|a| base.join(a)));
            }
        }
        Os::Windows => {
            let rel = [
                r"Google\Chrome\Application\chrome.exe",
                r"Microsoft\Edge\Application\msedge.exe",
            ];
            for var in ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"] {
                if let Some(base) = env(var).filter(|b| !b.is_empty()) {
                    out.extend(rel.iter().map(|r| PathBuf::from(&base).join(r)));
                }
            }
        }
        Os::Linux => {
            let names = [
                "google-chrome",
                "google-chrome-stable",
                "chromium",
                "chromium-browser",
                "microsoft-edge",
            ];
            if let Some(path) = env("PATH") {
                for dir in std::env::split_paths(&path) {
                    out.extend(names.iter().map(|n| dir.join(n)));
                }
            }
        }
    }
    out
}

fn detect_in(candidates: &[PathBuf], exists: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for c in candidates {
        if exists(c) && !found.contains(c) {
            found.push(c.clone());
        }
    }
    found
}

/// Browsers already installed on this machine.
pub fn detect_installed() -> Vec<PathBuf> {
    let candidates = candidate_paths(Os::current(), dirs::home_dir().as_deref(), &|k| {
        std::env::var_os(k)
    });
    detect_in(&candidates, |p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::Router;
    use axum::body::Body;
    use axum::extract::State;
    use axum::http::{StatusCode, header};
    use axum::response::{IntoResponse, Response};

    fn platform() -> Platform {
        Platform::current().expect("tests need a supported platform")
    }

    fn make_zip() -> Vec<u8> {
        use std::io::Write;
        let p = platform();
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        // 0o644 on purpose: the installer must make the executable runnable.
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o644);
        w.start_file(p.executable().to_string_lossy().replace('\\', "/"), opts)
            .unwrap();
        w.write_all(b"#!/bin/sh\necho \"Google Chrome for Testing 158.0.8127.107\"\n")
            .unwrap();
        w.finish().unwrap().into_inner()
    }

    #[derive(Clone)]
    enum Mode {
        Good,
        Truncated,
        Corrupt,
        Stall,
        /// The archive in small pieces, 100 ms apart.
        Trickle,
    }

    #[derive(Clone)]
    struct Server {
        mode: Arc<std::sync::Mutex<Mode>>,
        hits: Arc<AtomicUsize>,
    }

    impl Server {
        fn set(&self, m: Mode) {
            *self.mode.lock().unwrap() = m;
        }
        fn hits(&self) -> usize {
            self.hits.load(Ordering::SeqCst)
        }
    }

    async fn handler(State(s): State<Server>) -> Response {
        s.hits.fetch_add(1, Ordering::SeqCst);
        let mode = s.mode.lock().unwrap().clone();
        let zip = make_zip();
        match mode {
            Mode::Good => (StatusCode::OK, zip).into_response(),
            Mode::Corrupt => {
                (StatusCode::OK, b"this is not a zip file at all".to_vec()).into_response()
            }
            Mode::Truncated => {
                let full = zip.len();
                let half = zip[..full / 2].to_vec();
                let stream = futures_util::stream::once(async move {
                    Ok::<_, std::io::Error>(axum::body::Bytes::from(half))
                });
                Response::builder()
                    .header(header::CONTENT_LENGTH, full)
                    .body(Body::from_stream(stream))
                    .unwrap()
            }
            Mode::Stall => {
                let first = zip[..8].to_vec();
                let stream = futures_util::stream::once(async move {
                    Ok::<_, std::io::Error>(axum::body::Bytes::from(first))
                })
                .chain(futures_util::stream::pending());
                Response::builder()
                    .header(header::CONTENT_LENGTH, zip.len())
                    .body(Body::from_stream(stream))
                    .unwrap()
            }
            Mode::Trickle => {
                let len = zip.len();
                let pieces: Vec<Vec<u8>> =
                    zip.chunks(len.div_ceil(8)).map(<[u8]>::to_vec).collect();
                let stream = futures_util::stream::iter(pieces).then(|piece| async move {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    Ok::<_, std::io::Error>(axum::body::Bytes::from(piece))
                });
                Response::builder()
                    .header(header::CONTENT_LENGTH, len)
                    .body(Body::from_stream(stream))
                    .unwrap()
            }
        }
    }

    use futures_util::StreamExt;

    async fn start() -> (String, Server) {
        let server = Server {
            mode: Arc::new(std::sync::Mutex::new(Mode::Good)),
            hits: Arc::new(AtomicUsize::new(0)),
        };
        let app = Router::new().fallback(handler).with_state(server.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (base, server)
    }

    fn token() -> CancellationToken {
        CancellationToken::new()
    }

    #[tokio::test]
    async fn installs_and_reuses() {
        let (base, server) = start().await;
        let root = tempfile::tempdir().unwrap();
        let ticks = Arc::new(AtomicUsize::new(0));
        let t = ticks.clone();
        let exe = ensure_builtin(
            root.path(),
            &base,
            move |p| {
                assert!(p.total.is_some());
                t.fetch_add(1, Ordering::SeqCst);
            },
            &token(),
        )
        .await
        .unwrap();
        assert_eq!(
            exe,
            root.path()
                .join(CHROME_VERSION)
                .join(platform().executable())
        );
        assert!(exe.is_file());
        assert!(ticks.load(Ordering::SeqCst) >= 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&exe).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        // No leftovers.
        let names: Vec<_> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![CHROME_VERSION.to_string()]);

        assert_eq!(server.hits(), 1);
        let again = ensure_builtin(root.path(), &base, |_| {}, &token())
            .await
            .unwrap();
        assert_eq!(again, exe);
        assert_eq!(server.hits(), 1, "second call must not hit the server");
    }

    #[tokio::test]
    async fn truncated_download_is_not_installed() {
        let (base, server) = start().await;
        let root = tempfile::tempdir().unwrap();
        server.set(Mode::Truncated);
        let err = ensure_builtin(root.path(), &base, |_| {}, &token()).await;
        assert!(err.is_err());
        assert!(!root.path().join(CHROME_VERSION).exists());
        assert!(
            !root
                .path()
                .join(format!(".staging-{CHROME_VERSION}"))
                .exists()
        );

        server.set(Mode::Good);
        let exe = ensure_builtin(root.path(), &base, |_| {}, &token())
            .await
            .unwrap();
        assert!(exe.is_file());
    }

    #[tokio::test]
    async fn corrupt_zip_is_not_installed() {
        let (base, server) = start().await;
        let root = tempfile::tempdir().unwrap();
        server.set(Mode::Corrupt);
        let err = ensure_builtin(root.path(), &base, |_| {}, &token()).await;
        assert!(matches!(err, Err(BrowserError::Archive(_))), "{err:?}");
        assert!(!root.path().join(CHROME_VERSION).exists());
        assert!(
            !root
                .path()
                .join(format!(".staging-{CHROME_VERSION}"))
                .exists()
        );
        assert!(
            !root
                .path()
                .join(format!(".download-{CHROME_VERSION}.zip"))
                .exists()
        );
    }

    #[tokio::test]
    async fn old_versions_are_removed() {
        let (base, _server) = start().await;
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("100.0.0.1/some")).unwrap();
        std::fs::create_dir_all(root.path().join(".staging-99.0.0.0")).unwrap();
        std::fs::write(root.path().join(".download-99.0.0.0.zip"), b"x").unwrap();
        ensure_builtin(root.path(), &base, |_| {}, &token())
            .await
            .unwrap();
        let names: Vec<_> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![CHROME_VERSION.to_string()]);
    }

    #[tokio::test]
    async fn cancel_stops_download() {
        let (base, server) = start().await;
        server.set(Mode::Stall);
        let root = tempfile::tempdir().unwrap();
        let cancel = token();
        let c = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            c.cancel();
        });
        let res = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            ensure_builtin(root.path(), &base, |_| {}, &cancel),
        )
        .await
        .expect("cancel must stop the download");
        assert!(matches!(res, Err(BrowserError::Cancelled)), "{res:?}");
        assert!(!root.path().join(CHROME_VERSION).exists());
    }

    #[test]
    fn download_timeouts_bound_connect_and_each_read() {
        assert_eq!(
            DOWNLOAD_TIMEOUTS.connect,
            std::time::Duration::from_secs(30)
        );
        assert_eq!(DOWNLOAD_TIMEOUTS.read, std::time::Duration::from_secs(60));
    }

    fn short_timeouts() -> Timeouts {
        Timeouts {
            connect: std::time::Duration::from_secs(2),
            read: std::time::Duration::from_millis(400),
        }
    }

    #[tokio::test]
    async fn stalled_download_times_out() {
        let (base, server) = start().await;
        server.set(Mode::Stall);
        let dir = tempfile::tempdir().unwrap();
        let res = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            download(
                &base,
                &dir.path().join("x.zip"),
                short_timeouts(),
                &|_| {},
                &token(),
            ),
        )
        .await
        .expect("the read timeout must end a stalled download");
        assert!(matches!(res, Err(BrowserError::Http(_))), "{res:?}");
    }

    #[tokio::test]
    async fn slow_but_steady_download_is_not_cut_off() {
        // 8 pieces 100 ms apart take longer than the 400 ms read timeout in
        // total, but no single read waits that long.
        let (base, server) = start().await;
        server.set(Mode::Trickle);
        let dir = tempfile::tempdir().unwrap();
        let res = download(
            &base,
            &dir.path().join("x.zip"),
            short_timeouts(),
            &|_| {},
            &token(),
        )
        .await;
        assert!(res.is_ok(), "{res:?}");
    }

    #[tokio::test]
    async fn http_error_status_fails() {
        let app = Router::new().fallback(|| async { StatusCode::NOT_FOUND });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let root = tempfile::tempdir().unwrap();
        let res = ensure_builtin(root.path(), &base, |_| {}, &token()).await;
        assert!(matches!(res, Err(BrowserError::Status(404))), "{res:?}");
    }

    #[test]
    fn resolve_precedence() {
        let custom = BrowserChoice::Custom {
            path: "/lib".into(),
        };
        let p = |s: &str| BrowserSource::Path(PathBuf::from(s));
        assert_eq!(
            resolve(Some("/cli".into()), Some("/env".into()), &custom),
            p("/cli")
        );
        assert_eq!(resolve(None, Some("/env".into()), &custom), p("/env"));
        assert_eq!(resolve(None, None, &custom), p("/lib"));
        assert_eq!(
            resolve(None, None, &BrowserChoice::Builtin),
            BrowserSource::Builtin
        );
        // An empty env var counts as unset.
        assert_eq!(resolve(None, Some("".into()), &custom), p("/lib"));
    }

    #[test]
    fn download_url_format() {
        assert_eq!(
            download_url(DEFAULT_BASE_URL, CHROME_VERSION, Platform::MacArm64),
            "https://storage.googleapis.com/chrome-for-testing-public/158.0.8127.107/mac-arm64/chrome-headless-shell-mac-arm64.zip"
        );
    }

    #[test]
    fn platform_executable_names() {
        assert_eq!(
            Platform::Win64.executable(),
            PathBuf::from("chrome-headless-shell-win64").join("chrome-headless-shell.exe")
        );
        assert_eq!(
            Platform::Linux64.executable(),
            PathBuf::from("chrome-headless-shell-linux64").join("chrome-headless-shell")
        );
    }

    #[test]
    fn detect_mac_candidates_include_user_applications() {
        let c = candidate_paths(Os::Mac, Some(Path::new("/Users/me")), &|_| None);
        assert_eq!(c.len(), 6);
        assert_eq!(
            c[0],
            PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
        );
        assert!(c.contains(&PathBuf::from(
            "/Users/me/Applications/Chromium.app/Contents/MacOS/Chromium"
        )));
    }

    #[test]
    fn detect_windows_candidates_use_env_dirs() {
        let env = |k: &str| match k {
            "ProgramFiles" => Some(OsString::from(r"C:\PF")),
            "LocalAppData" => Some(OsString::from(r"C:\Local")),
            _ => None,
        };
        let c = candidate_paths(Os::Windows, None, &env);
        assert_eq!(c.len(), 4);
        assert!(c.contains(&PathBuf::from(r"C:\PF").join(r"Google\Chrome\Application\chrome.exe")));
        assert!(
            c.contains(&PathBuf::from(r"C:\Local").join(r"Microsoft\Edge\Application\msedge.exe"))
        );
    }

    #[test]
    fn detect_linux_searches_path_for_all_names() {
        let env = |k: &str| (k == "PATH").then(|| OsString::from("/usr/bin:/opt/bin"));
        let c = candidate_paths(Os::Linux, None, &env);
        assert_eq!(c.len(), 10);
        assert!(c.contains(&PathBuf::from("/opt/bin/chromium-browser")));
    }

    #[test]
    fn detect_in_keeps_existing_deduplicated_in_order() {
        let cands: Vec<PathBuf> = ["/a", "/b", "/a", "/c"].iter().map(PathBuf::from).collect();
        let found = detect_in(&cands, |p| p != Path::new("/b"));
        assert_eq!(found, vec![PathBuf::from("/a"), PathBuf::from("/c")]);
    }

    #[cfg(unix)]
    fn fake_exe(dir: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("fake-chrome");
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_returns_trimmed_version() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_exe(
            dir.path(),
            "#!/bin/sh\necho \"  Google Chrome 158.0.8127.107  \"\n",
        );
        assert_eq!(
            probe_version(&exe).await.unwrap(),
            "Google Chrome 158.0.8127.107"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_fails_on_nonzero_exit() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_exe(dir.path(), "#!/bin/sh\nexit 3\n");
        assert!(matches!(
            probe_version(&exe).await,
            Err(BrowserError::Probe(_))
        ));
    }

    #[tokio::test]
    async fn probe_fails_for_missing_binary() {
        assert!(
            probe_version(Path::new("/nonexistent/chrome"))
                .await
                .is_err()
        );
    }
}
