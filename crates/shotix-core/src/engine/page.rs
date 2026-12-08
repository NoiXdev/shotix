//! One screenshot: a fresh page in the shot's browser context, driven over CDP
//! through the steps of `shoot.mjs`.

use std::path::Path;
use std::time::Duration;

use chromiumoxide::cdp::browser_protocol::browser::BrowserContextId;
use chromiumoxide::cdp::browser_protocol::emulation::{
    MediaFeature, SetDeviceMetricsOverrideParams, SetEmulatedMediaParams,
    SetTouchEmulationEnabledParams,
};
use chromiumoxide::cdp::browser_protocol::network::{
    CookieParam, EventResponseReceived, ResourceType, SetCookiesParams,
};
use chromiumoxide::cdp::browser_protocol::page::{
    AddScriptToEvaluateOnNewDocumentParams, CaptureScreenshotFormat, GetLayoutMetricsParams,
    NavigateParams,
};
use chromiumoxide::cdp::browser_protocol::target::{CloseTargetParams, CreateTargetParams};
use chromiumoxide::cdp::js_protocol::runtime::EvaluateParams;
use chromiumoxide::error::CdpError;
use chromiumoxide::page::ScreenshotParams;
use chromiumoxide::{Browser, Page};
use futures_util::{FutureExt, StreamExt};
use serde_json::{Value, json};
use url::Url;

use super::network_idle::NetworkIdle;
use crate::settings::{Theme, Viewport};

const HIDE_CSS: &str = include_str!("assets/hide.css");
const ADD_STYLE: &str = include_str!("assets/add_style.js");
const THEME_STORAGE: &str = include_str!("assets/theme_storage.js");
const SETTLE_DOWN: &str = include_str!("assets/settle_down.js");
const SETTLE_WAIT: &str = include_str!("assets/settle_wait.js");
const SETTLE_UP: &str = include_str!("assets/settle_up.js");
const PIN_SCROLL: &str = include_str!("assets/pin_scroll.js");
const FREEZE_ANIMATIONS: &str = include_str!("assets/freeze_animations.js");

/// Endless pages: the settle scrolling stops after this long ...
pub(crate) const SCROLL_CAP_MS: u64 = 60_000;
/// ... or this far down (CSS px).
pub(crate) const SCROLL_CAP_PX: u64 = 50_000;

const NETWORK_QUIET: Duration = Duration::from_millis(500);
const NETWORK_IDLE_MAX: Duration = Duration::from_secs(15);
const SETTLE_DELAY_MS: u64 = 800;

/// Everything a shot needs besides its URL; shared by the shots of one context.
pub(crate) struct ShotSetup<'a> {
    pub viewport: Viewport,
    pub theme: Theme,
    pub dpr: f64,
    /// Mobile emulation, already limited to widths below 768.
    pub mobile: bool,
    pub cookies: &'a [CookieParam],
    pub storage_theme_key: Option<&'a str>,
    pub hide_rules: &'a [String],
    /// Navigation timeout; `None` waits as long as the page takes.
    pub timeout: Option<Duration>,
    pub wait: Duration,
}

/// Captures `url` into `file`. `warn` receives non-fatal findings (HTTP status).
/// The error is a one-line message for the user.
pub(crate) async fn capture(
    browser: &Browser,
    context: &BrowserContextId,
    url: &Url,
    file: &Path,
    setup: &ShotSetup<'_>,
    warn: impl FnMut(String),
) -> Result<(), String> {
    let params = CreateTargetParams::builder()
        .url("about:blank")
        .browser_context_id(context.clone())
        .build()?;
    let page = browser.new_page(params).await.map_err(message)?;
    let result = run(&page, url, file, setup, warn).await;
    // Target.closeTarget skips beforeunload handlers, like Playwright's page.close().
    let _ = browser
        .execute(CloseTargetParams::new(page.target_id().clone()))
        .await;
    result
}

async fn run(
    page: &Page,
    url: &Url,
    file: &Path,
    setup: &ShotSetup<'_>,
    mut warn: impl FnMut(String),
) -> Result<(), String> {
    let network = NetworkIdle::watch(page).await.map_err(message)?;
    prepare(page, setup).await.map_err(message)?;

    if let Some(status) = navigate(page, url, setup.timeout).await?
        && status >= 400
    {
        warn(format!("HTTP {status}"));
    }

    let cap = json!({ "maxMs": SCROLL_CAP_MS, "maxY": SCROLL_CAP_PX });
    evaluate(
        page,
        ADD_STYLE,
        json!({ "css": HIDE_CSS, "rules": setup.hide_rules }),
    )
    .await?;
    evaluate(page, SETTLE_DOWN, cap.clone()).await?;
    network.wait(NETWORK_QUIET, NETWORK_IDLE_MAX).await;
    evaluate(page, SETTLE_WAIT, json!({})).await?;
    evaluate(page, SETTLE_UP, cap).await?;
    tokio::time::sleep(Duration::from_millis(SETTLE_DELAY_MS) + setup.wait).await;
    evaluate(page, PIN_SCROLL, json!({})).await?;
    evaluate(page, FREEZE_ANIMATIONS, json!({})).await?;

    let png = full_page_png(page, setup).await.map_err(message)?;
    tokio::fs::write(file, png)
        .await
        .map_err(|e| format!("cannot write {}: {e}", file.display()))
}

/// Viewport, touch, media features, cookies and the theme storage script.
async fn prepare(page: &Page, setup: &ShotSetup<'_>) -> Result<(), CdpError> {
    set_viewport(page, setup, setup.viewport.height).await?;
    if setup.mobile {
        let mut touch = SetTouchEmulationEnabledParams::new(true);
        touch.max_touch_points = Some(5);
        page.execute(touch).await?;
    }
    page.execute(SetEmulatedMediaParams {
        media: None,
        features: Some(vec![
            MediaFeature::new("prefers-color-scheme", setup.theme.as_str()),
            MediaFeature::new("prefers-reduced-motion", "reduce"),
        ]),
    })
    .await?;
    if !setup.cookies.is_empty() {
        page.execute(SetCookiesParams::new(setup.cookies.to_vec()))
            .await?;
    }
    if let Some(key) = setup.storage_theme_key {
        let source = call(
            THEME_STORAGE,
            &json!({ "key": key, "value": setup.theme.as_str() }),
        );
        page.execute(AddScriptToEvaluateOnNewDocumentParams::new(source))
            .await?;
    }
    Ok(())
}

async fn set_viewport(page: &Page, setup: &ShotSetup<'_>, height: u32) -> Result<(), CdpError> {
    page.execute(SetDeviceMetricsOverrideParams::new(
        i64::from(setup.viewport.width),
        i64::from(height),
        setup.dpr,
        setup.mobile,
    ))
    .await?;
    Ok(())
}

/// Loads `url` and waits for `load`. Returns the main document's HTTP status.
async fn navigate(
    page: &Page,
    url: &Url,
    timeout: Option<Duration>,
) -> Result<Option<i64>, String> {
    let mut responses = page
        .event_listener::<EventResponseReceived>()
        .await
        .map_err(message)?;
    let navigation = page.execute(NavigateParams::new(url.as_str()));
    let response = match timeout {
        Some(t) => tokio::time::timeout(t, navigation)
            .await
            .map_err(|_| format!("Timeout {}ms exceeded loading {url}", t.as_millis()))?,
        None => navigation.await,
    };
    let nav = response.map_err(message)?.result;
    if let Some(error) = nav.error_text {
        return Err(format!("{error} at {url}"));
    }
    // The main document's request id is the navigation's loader id; the response
    // event arrives before `load`, so it is already queued.
    let mut status = None;
    while let Some(Some(event)) = responses.next().now_or_never() {
        if event.r#type == ResourceType::Document
            && nav.loader_id.as_ref().map(|l| l.inner()) == Some(event.request_id.inner())
        {
            status = Some(event.response.status);
        }
    }
    Ok(status)
}

/// Grows the viewport to the content height, captures it and restores the viewport.
async fn full_page_png(page: &Page, setup: &ShotSetup<'_>) -> Result<Vec<u8>, CdpError> {
    let metrics = page.execute(GetLayoutMetricsParams::default()).await?;
    let height = metrics.result.css_content_size.height.ceil().max(1.0) as u32;
    set_viewport(page, setup, height).await?;
    let png = page
        .screenshot(
            ScreenshotParams::builder()
                .format(CaptureScreenshotFormat::Png)
                .capture_beyond_viewport(true)
                .from_surface(true)
                .build(),
        )
        .await;
    set_viewport(page, setup, setup.viewport.height).await?;
    png
}

/// `asset` is a function expression; the result is a call with `args` as JSON.
fn call(asset: &str, args: &Value) -> String {
    format!("{}({args})", asset.trim())
}

/// Runs an asset in the page and awaits its promise.
async fn evaluate(page: &Page, asset: &str, args: Value) -> Result<(), String> {
    let mut params = EvaluateParams::new(call(asset, &args));
    params.await_promise = Some(true);
    params.return_by_value = Some(true);
    let res = page.execute(params).await.map_err(message)?.result;
    match res.exception_details {
        None => Ok(()),
        Some(ex) => Err(first_line(
            ex.exception.and_then(|e| e.description).unwrap_or(ex.text),
        )),
    }
}

fn message(e: CdpError) -> String {
    first_line(e.to_string())
}

fn first_line(s: String) -> String {
    match s.lines().next() {
        Some(line) if line.len() < s.len() => line.to_string(),
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_are_callable_function_expressions() {
        for asset in [
            ADD_STYLE,
            THEME_STORAGE,
            SETTLE_DOWN,
            SETTLE_WAIT,
            SETTLE_UP,
            PIN_SCROLL,
            FREEZE_ANIMATIONS,
        ] {
            let body = asset
                .trim()
                .lines()
                .skip_while(|l| l.starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(body.starts_with("(async (args) => {"), "{asset}");
            assert!(body.ends_with("})"), "{asset}");
        }
        assert_eq!(
            call("(async (args) => {})\n", &json!({ "a": 1 })),
            r#"(async (args) => {})({"a":1})"#
        );
    }

    #[test]
    fn scroll_cap_reaches_the_scripts() {
        assert!(SETTLE_DOWN.contains("args.maxMs") && SETTLE_DOWN.contains("args.maxY"));
        assert!(SETTLE_UP.contains("args.maxMs") && SETTLE_UP.contains("args.maxY"));
    }

    #[test]
    fn hide_css_has_no_site_specific_selector() {
        assert!(!HIDE_CSS.contains("x-data"), "no site-specific selector");
        assert!(HIDE_CSS.contains("#CybotCookiebotDialog"));
    }

    #[test]
    fn first_line_only() {
        assert_eq!(first_line("a\nb".into()), "a");
        assert_eq!(first_line("a".into()), "a");
    }
}
