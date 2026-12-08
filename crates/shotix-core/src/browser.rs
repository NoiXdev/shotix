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
    #[error(
        "browser archive does not match its pinned checksum \
         (SHA-256 expected {expected}, got {actual}); it was not installed"
    )]
    Checksum { expected: String, actual: String },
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

/// SHA-256 of the `CHROME_VERSION` archive of `p`, computed once from the
/// downloads (Chrome for Testing publishes no checksums). A new version
/// needs new values.
pub fn pinned_sha256(p: Platform) -> &'static str {
    match p {
        Platform::MacArm64 => "9ab7c86e4bee7ad5d0d6ae4eb7f23ebf82392cb404ed1e92664095bd152265e7",
        Platform::MacX64 => "342b6f94805bc36cfd19118e34991d8416956d79189cf027c6c1fd74d75b91b7",
        Platform::Linux64 => "a471489f6d63a8bf235009d2a74f4465e9adff3c79eb8620602775a284b999af",
        Platform::LinuxArm64 => "efa5fb5763113b9ef27ca815ec53550e20626c033681a59a7f00bbbde7a59bcd",
        Platform::Win64 => "8d16d67cab7cd6a45a90af8cb56446c02afad7e5d6f2e3741f026054607b7de8",
    }
}

/// `bytes` as lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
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

/// Downloads `url` into `zip_path`, failing unless the byte count matches
/// Content-Length. Returns the SHA-256 of what it wrote, as lowercase hex.
async fn download(
    url: &str,
    zip_path: &Path,
    timeouts: Timeouts,
    on_progress: &(impl Fn(Progress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<String, BrowserError> {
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
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    loop {
        let chunk = tokio::select! {
            c = stream.next() => c,
            _ = cancel.cancelled() => return Err(BrowserError::Cancelled),
        };
        let Some(chunk) = chunk else { break };
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        digest.update(&chunk);
        received += chunk.len() as u64;
        on_progress(Progress { received, total });
    }
    file.flush().await?;
    if let Some(expected) = total
        && expected != received
    {
        return Err(BrowserError::Incomplete { received, expected });
    }
    Ok(hex(digest.finish().as_ref()))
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

/// A download or staging folder of the current version younger than this may
/// belong to an installer that is still running in another process (GUI and
/// CLI on their first run at once), so it is left alone.
const IN_PROGRESS_FOR: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// True for the temporary files and folders of an install of `version`.
fn is_temporary_of(name: &str, version: &str) -> bool {
    [".download-", ".staging-", ".replaced-"]
        .iter()
        .any(|kind| name.starts_with(&format!("{kind}{version}-")))
}

/// True unless `path` was modified within `IN_PROGRESS_FOR`. A file without a
/// readable modification time counts as in progress.
fn is_stale(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age > IN_PROGRESS_FOR)
}

/// Removes everything in `root` except the installed `version` directory and
/// the temporary files of other installers of `version` that may still run.
fn remove_leftovers(root: &Path, version: &str) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name == version || (is_temporary_of(&name, version) && !is_stale(&path)) {
            continue;
        }
        // Best effort: a leftover that cannot be removed must not fail the install.
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Moves the complete `staging` folder to `version_dir`. Another installer
/// that got there first is fine: its install is just as valid.
async fn install(
    staging: &Path,
    version_dir: &Path,
    exe: &Path,
    aside: &Path,
) -> Result<(), BrowserError> {
    if tokio::fs::rename(staging, version_dir).await.is_ok() {
        return Ok(());
    }
    if !exe.is_file() && version_dir.exists() {
        // An incomplete folder (not from an atomic install) is in the way.
        // Another installer may have moved it already, so errors are ignored.
        let _ = tokio::fs::rename(version_dir, aside).await;
        let _ = tokio::fs::remove_dir_all(aside).await;
        if tokio::fs::rename(staging, version_dir).await.is_ok() {
            return Ok(());
        }
    }
    let _ = tokio::fs::remove_dir_all(staging).await;
    if exe.is_file() {
        Ok(())
    } else {
        Err(BrowserError::Io(std::io::Error::other(format!(
            "cannot install the browser into {}",
            version_dir.display()
        ))))
    }
}

/// Returns the built-in browser, downloading and installing it when missing.
///
/// The archive must match its pinned SHA-256 (`pinned_sha256`) before it is
/// unpacked. The install is atomic: the archive is extracted to a staging dir
/// that is renamed to `root/{version}` only after it is complete and valid.
/// Download and staging names are unique per call, so several installers (in
/// this or other processes) can run at once; the first to finish installs,
/// the others use its install.
pub async fn ensure_builtin(
    root: &Path,
    base: &str,
    on_progress: impl Fn(Progress) + Send + Sync,
    cancel: &CancellationToken,
) -> Result<PathBuf, BrowserError> {
    let platform = Platform::current().ok_or(BrowserError::UnsupportedPlatform)?;
    ensure_pinned(
        root,
        base,
        platform,
        pinned_sha256(platform),
        on_progress,
        cancel,
    )
    .await
}

/// `ensure_builtin` for `platform`, whose archive must have the SHA-256 `sha256`.
async fn ensure_pinned(
    root: &Path,
    base: &str,
    platform: Platform,
    sha256: &str,
    on_progress: impl Fn(Progress) + Send + Sync,
    cancel: &CancellationToken,
) -> Result<PathBuf, BrowserError> {
    let version_dir = root.join(CHROME_VERSION);
    let exe = version_dir.join(platform.executable());
    if exe.is_file() {
        return Ok(exe);
    }

    tokio::fs::create_dir_all(root).await?;
    let unique = uuid::Uuid::new_v4().simple().to_string();
    let zip_path = root.join(format!(".download-{CHROME_VERSION}-{unique}.zip"));
    let staging = root.join(format!(".staging-{CHROME_VERSION}-{unique}"));
    let aside = root.join(format!(".replaced-{CHROME_VERSION}-{unique}"));

    let result = async {
        let actual = download(
            &download_url(base, CHROME_VERSION, platform),
            &zip_path,
            DOWNLOAD_TIMEOUTS,
            &on_progress,
            cancel,
        )
        .await?;
        if actual != sha256 {
            return Err(BrowserError::Checksum {
                expected: sha256.to_string(),
                actual,
            });
        }
        let (z, s, e) = (zip_path.clone(), staging.clone(), platform.executable());
        tokio::task::spawn_blocking(move || extract(&z, &s, &e))
            .await
            .map_err(|e| std::io::Error::other(e.to_string()))??;
        install(&staging, &version_dir, &exe, &aside).await
    }
    .await;

    let _ = tokio::fs::remove_file(&zip_path).await;
    if let Err(e) = result {
        let _ = tokio::fs::remove_dir_all(&staging).await;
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

/// Runs `<path> --version` (10 s timeout) and returns the trimmed stdout, which
/// must not be empty.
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
    let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if version.is_empty() {
        // `chrome.exe --version` on Windows prints nothing at all.
        return Err(BrowserError::Probe("printed no version".into()));
    }
    Ok(version)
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

    const CORRUPT: &[u8] = b"this is not a zip file at all";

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
            Mode::Corrupt => (StatusCode::OK, CORRUPT.to_vec()).into_response(),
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

    fn sha256_hex(bytes: &[u8]) -> String {
        hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
    }

    /// `ensure_builtin` with the test archive's checksum in place of the
    /// pinned one.
    async fn ensure(
        root: &Path,
        base: &str,
        on_progress: impl Fn(Progress) + Send + Sync,
        cancel: &CancellationToken,
    ) -> Result<PathBuf, BrowserError> {
        let sha256 = sha256_hex(&make_zip());
        ensure_pinned(root, base, platform(), &sha256, on_progress, cancel).await
    }

    #[tokio::test]
    async fn an_archive_that_does_not_match_its_checksum_is_not_installed() {
        let (base, _server) = start().await;
        let root = tempfile::tempdir().unwrap();
        let other = sha256_hex(b"another archive");
        let err = ensure_pinned(root.path(), &base, platform(), &other, |_| {}, &token()).await;
        match err {
            Err(BrowserError::Checksum { expected, actual }) => {
                assert_eq!(expected, other);
                assert_eq!(actual, sha256_hex(&make_zip()));
            }
            other => panic!("expected a checksum error, got {other:?}"),
        }
        // Nothing was unpacked, and the download is gone.
        assert!(
            names_in(root.path()).is_empty(),
            "{:?}",
            names_in(root.path())
        );
    }

    #[test]
    fn every_platform_has_a_pinned_checksum() {
        // `pinned_sha256` is an exhaustive match, so no platform lacks one.
        let platforms = [
            Platform::MacArm64,
            Platform::MacX64,
            Platform::Linux64,
            Platform::LinuxArm64,
            Platform::Win64,
        ];
        for p in platforms {
            let sha = pinned_sha256(p);
            assert_eq!(sha.len(), 64, "{}", p.cft_name());
            assert!(
                sha.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
                "{}: {sha}",
                p.cft_name()
            );
        }
        // Each archive is a different file.
        let mut shas = platforms.map(pinned_sha256);
        shas.sort();
        assert!(shas.windows(2).all(|w| w[0] != w[1]), "{shas:?}");
    }

    #[tokio::test]
    async fn installs_and_reuses() {
        let (base, server) = start().await;
        let root = tempfile::tempdir().unwrap();
        let ticks = Arc::new(AtomicUsize::new(0));
        let t = ticks.clone();
        let exe = ensure(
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
        let again = ensure(root.path(), &base, |_| {}, &token()).await.unwrap();
        assert_eq!(again, exe);
        assert_eq!(server.hits(), 1, "second call must not hit the server");
    }

    #[tokio::test]
    async fn truncated_download_is_not_installed() {
        let (base, server) = start().await;
        let root = tempfile::tempdir().unwrap();
        server.set(Mode::Truncated);
        let err = ensure(root.path(), &base, |_| {}, &token()).await;
        assert!(err.is_err());
        assert!(
            names_in(root.path()).is_empty(),
            "{:?}",
            names_in(root.path())
        );

        server.set(Mode::Good);
        let exe = ensure(root.path(), &base, |_| {}, &token()).await.unwrap();
        assert!(exe.is_file());
    }

    #[tokio::test]
    async fn corrupt_zip_is_not_installed() {
        let (base, server) = start().await;
        let root = tempfile::tempdir().unwrap();
        server.set(Mode::Corrupt);
        // The checksum of what is served, so the archive is opened.
        let sha256 = sha256_hex(CORRUPT);
        let err = ensure_pinned(root.path(), &base, platform(), &sha256, |_| {}, &token()).await;
        assert!(matches!(err, Err(BrowserError::Archive(_))), "{err:?}");
        assert!(
            names_in(root.path()).is_empty(),
            "{:?}",
            names_in(root.path())
        );
    }

    fn names_in(root: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn concurrent_installers_do_not_corrupt_each_other() {
        // GUI and CLI on their first run at the same time: both downloads
        // overlap, and both must end with the same valid install.
        let (base, server) = start().await;
        server.set(Mode::Trickle);
        let root = tempfile::tempdir().unwrap();
        let cancel = token();
        let (a, b) = tokio::join!(
            ensure(root.path(), &base, |_| {}, &cancel),
            ensure(root.path(), &base, |_| {}, &cancel),
        );
        let (a, b) = (a.unwrap(), b.unwrap());
        assert_eq!(a, b);
        assert_eq!(server.hits(), 2, "both installers must have downloaded");
        let script = std::fs::read_to_string(&a).unwrap();
        assert!(script.contains("158.0.8127.107"), "{script}");
        assert_eq!(names_in(root.path()), [CHROME_VERSION]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn concurrent_installers_on_separate_threads() {
        // Separate runtimes, as in two processes.
        let (base, server) = start().await;
        server.set(Mode::Trickle);
        let root = tempfile::tempdir().unwrap();
        let installs: Vec<_> = (0..3)
            .map(|_| {
                let (root, base) = (root.path().to_path_buf(), base.clone());
                std::thread::spawn(move || {
                    tokio::runtime::Runtime::new()
                        .unwrap()
                        .block_on(async move { ensure(&root, &base, |_| {}, &token()).await })
                })
            })
            .collect();
        let exes: Vec<PathBuf> = installs
            .into_iter()
            .map(|t| t.join().unwrap().unwrap())
            .collect();
        assert!(exes.iter().all(|e| *e == exes[0]));
        assert!(exes[0].is_file());
        assert_eq!(names_in(root.path()), [CHROME_VERSION]);
    }

    #[tokio::test]
    async fn an_install_in_progress_survives_another_installer() {
        // The leftovers clean-up must not delete a concurrent installer's
        // download or staging folder of the same version.
        let (base, _server) = start().await;
        let root = tempfile::tempdir().unwrap();
        let busy_zip = root
            .path()
            .join(format!(".download-{CHROME_VERSION}-other.zip"));
        let busy_staging = root.path().join(format!(".staging-{CHROME_VERSION}-other"));
        std::fs::write(&busy_zip, b"partial").unwrap();
        std::fs::create_dir_all(&busy_staging).unwrap();
        ensure(root.path(), &base, |_| {}, &token()).await.unwrap();
        assert!(busy_zip.exists());
        assert!(busy_staging.exists());
    }

    #[tokio::test]
    async fn incomplete_version_dir_is_replaced() {
        let (base, _server) = start().await;
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(CHROME_VERSION).join("junk")).unwrap();
        let exe = ensure(root.path(), &base, |_| {}, &token()).await.unwrap();
        assert!(exe.is_file());
        assert!(!root.path().join(CHROME_VERSION).join("junk").exists());
        assert_eq!(names_in(root.path()), [CHROME_VERSION]);
    }

    #[tokio::test]
    async fn old_versions_are_removed() {
        let (base, _server) = start().await;
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("100.0.0.1/some")).unwrap();
        std::fs::create_dir_all(root.path().join(".staging-99.0.0.0")).unwrap();
        std::fs::write(root.path().join(".download-99.0.0.0.zip"), b"x").unwrap();
        // Of the current version: the old fixed name, and a crashed install.
        std::fs::create_dir_all(root.path().join(format!(".staging-{CHROME_VERSION}"))).unwrap();
        let stale = root
            .path()
            .join(format!(".download-{CHROME_VERSION}-crashed.zip"));
        std::fs::write(&stale, b"x").unwrap();
        let two_hours_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        std::fs::File::options()
            .write(true)
            .open(&stale)
            .unwrap()
            .set_modified(two_hours_ago)
            .unwrap();
        ensure(root.path(), &base, |_| {}, &token()).await.unwrap();
        assert_eq!(names_in(root.path()), [CHROME_VERSION]);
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
            ensure(root.path(), &base, |_| {}, &cancel),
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
        let res = ensure(root.path(), &base, |_| {}, &token()).await;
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

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_fails_on_empty_output() {
        // Like `chrome.exe --version` on Windows, which prints nothing.
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_exe(dir.path(), "#!/bin/sh\necho \"   \"\nexit 0\n");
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
