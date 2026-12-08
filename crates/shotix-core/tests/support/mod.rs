//! Fixture web server and browser helper for the capture tests.

use std::path::{Path, PathBuf};
use std::time::Duration;

use axum::Router;
use axum::extract::{Path as UrlPath, Query};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;
use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;
use url::Url;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn color_page(color: &str) -> Html<String> {
    Html(format!(
        "<!doctype html><html><head><style>html,body{{margin:0}}body{{height:1200px;background:{color}}}</style></head><body></body></html>"
    ))
}

async fn fixture(UrlPath(name): UrlPath<String>) -> Response {
    // Only flat file names: the fixture folder has no sub-directories.
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return StatusCode::NOT_FOUND.into_response();
    }
    let content_type = if name.ends_with(".css") {
        "text/css; charset=utf-8"
    } else {
        "text/html; charset=utf-8"
    };
    match tokio::fs::read(fixtures_dir().join(&name)).await {
        Ok(body) => ([(header::CONTENT_TYPE, content_type)], body).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// `csp.html` under a strict policy that blocks inline styles.
async fn csp() -> Response {
    let mut response = fixture(UrlPath("csp.html".into())).await;
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        header::HeaderValue::from_static("style-src 'self'"),
    );
    response
}

/// Never responds: a page that never finishes loading.
async fn hang() -> Html<String> {
    std::future::pending().await
}

async fn cookie_check(headers: HeaderMap) -> Html<String> {
    let has_intro = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .any(|c| c.trim() == "intro=1");
    color_page(if has_intro { "#00ff00" } else { "#ff0000" })
}

async fn slow() -> Html<String> {
    tokio::time::sleep(Duration::from_secs(5)).await;
    color_page("#ffffff")
}

async fn missing() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, color_page("#ffffff"))
}

async fn infinite() -> Response {
    fixture(UrlPath("infinite.html".into())).await
}

#[derive(Deserialize)]
struct Delay {
    delay: Option<u64>,
}

async fn red_png(Query(q): Query<Delay>) -> impl IntoResponse {
    if let Some(ms) = q.delay {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }
    let img = image::RgbImage::from_pixel(100, 100, image::Rgb([255, 0, 0]));
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    ([(header::CONTENT_TYPE, "image/png")], png)
}

/// Starts the fixture site on `127.0.0.1:0` and returns its base URL.
pub async fn serve() -> Url {
    let app = Router::new()
        .route("/cookie-check", get(cookie_check))
        .route("/slow", get(slow))
        .route("/missing", get(missing))
        .route("/infinite", get(infinite))
        .route("/csp", get(csp))
        .route("/hang", get(hang))
        .route("/img/red.png", get(red_png))
        .route("/{name}", get(fixture));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    Url::parse(&format!("http://{addr}/")).unwrap()
}

/// The browser under test: `SHOTIX_TEST_CHROME`, or the pinned
/// chrome-headless-shell downloaded once into `<workspace>/target/test-browser`.
pub async fn browser() -> PathBuf {
    static BROWSER: OnceCell<PathBuf> = OnceCell::const_new();
    BROWSER
        .get_or_init(|| async {
            if let Some(path) = std::env::var_os("SHOTIX_TEST_CHROME").filter(|p| !p.is_empty()) {
                return PathBuf::from(path);
            }
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-browser");
            shotix_core::browser::ensure_builtin(
                &root,
                shotix_core::browser::DEFAULT_BASE_URL,
                |_| {},
                &CancellationToken::new(),
            )
            .await
            .expect("cannot provide the test browser (network required on first run)")
        })
        .await
        .clone()
}

/// RGB of the pixel at (`x`, `y`) in the PNG at `png`.
pub fn pixel(png: &Path, x: u32, y: u32) -> [u8; 3] {
    let img = image::open(png).unwrap().to_rgb8();
    img.get_pixel(x, y).0
}

/// Image dimensions of the PNG at `png`.
pub fn dimensions(png: &Path) -> (u32, u32) {
    image::image_dimensions(png).unwrap()
}
