//! One screenshot: a fresh page in the shot's browser context, driven over CDP
//! through the steps of `shoot.mjs`.

use std::path::Path;
use std::time::Duration;

use base64::Engine as _;

use chromiumoxide::cdp::browser_protocol::browser::BrowserContextId;
use chromiumoxide::cdp::browser_protocol::emulation::{
    MediaFeature, SetDeviceMetricsOverrideParams, SetEmulatedMediaParams,
    SetTouchEmulationEnabledParams,
};
use chromiumoxide::cdp::browser_protocol::network::{
    CookieParam, EventResponseReceived, ResourceType, SetCookiesParams,
};
use chromiumoxide::cdp::browser_protocol::page::{
    AddScriptToEvaluateOnNewDocumentParams, CaptureScreenshotFormat, CaptureScreenshotParams,
    EventJavascriptDialogOpening, HandleJavaScriptDialogParams, NavigateParams, SetBypassCspParams,
    Viewport as Clip,
};
use chromiumoxide::cdp::browser_protocol::target::{CloseTargetParams, CreateTargetParams};
use chromiumoxide::cdp::js_protocol::runtime::EvaluateParams;
use chromiumoxide::error::CdpError;
use chromiumoxide::{Browser, Page};
use futures_util::{FutureExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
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
const FULL_PAGE_SIZE: &str = include_str!("assets/full_page_size.js");
/// Playwright hides the text caret in screenshots (`caret: 'hide'`).
const HIDE_CARET_CSS: &str = "* { caret-color: transparent !important; }\n";

/// Endless pages: the settle scrolling (down and up together) stops after this long ...
pub(crate) const SCROLL_CAP: Duration = Duration::from_secs(60);
/// ... or this far down (CSS px).
pub(crate) const SCROLL_CAP_PX: u64 = 50_000;

const NETWORK_QUIET: Duration = Duration::from_millis(500);
const NETWORK_IDLE_MAX: Duration = Duration::from_secs(15);
const SETTLE_DELAY_MS: u64 = 800;
/// Upper bound for closing a shot's page.
const PAGE_CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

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
///
/// Returns `None` when `cancel` fired first: the shot is aborted wherever it
/// was, and its page is closed.
pub(crate) async fn capture(
    browser: &Browser,
    context: &BrowserContextId,
    url: &Url,
    file: &Path,
    setup: &ShotSetup<'_>,
    warn: impl FnMut(String),
    cancel: &CancellationToken,
) -> Option<Result<(), String>> {
    let params = match CreateTargetParams::builder()
        .url("about:blank")
        .browser_context_id(context.clone())
        .build()
    {
        Ok(params) => params,
        Err(e) => return Some(Err(e)),
    };
    let page = tokio::select! {
        biased;
        _ = cancel.cancelled() => return None,
        page = browser.new_page(params) => match page {
            Ok(page) => page,
            Err(e) => return Some(Err(message(e))),
        },
    };
    let result = tokio::select! {
        biased;
        _ = cancel.cancelled() => None,
        result = run(&page, url, file, setup, warn) => Some(result),
    };
    // Target.closeTarget skips beforeunload handlers, like Playwright's page.close().
    let close = browser.execute(CloseTargetParams::new(page.target_id().clone()));
    let _ = tokio::time::timeout(PAGE_CLOSE_TIMEOUT, close).await;
    result
}

async fn run(
    page: &Page,
    url: &Url,
    file: &Path,
    setup: &ShotSetup<'_>,
    mut warn: impl FnMut(String),
) -> Result<(), String> {
    let _dialogs = DialogDismisser::watch(page).await.map_err(message)?;
    let network = NetworkIdle::watch(page).await.map_err(message)?;
    prepare(page, setup).await.map_err(message)?;

    if let Some(status) = navigate(page, url, setup.timeout).await?
        && status >= 400
    {
        warn(format!("HTTP {status}"));
    }

    evaluate(
        page,
        ADD_STYLE,
        json!({ "css": format!("{HIDE_CSS}{HIDE_CARET_CSS}"), "rules": setup.hide_rules }),
    )
    .await?;
    // One scroll budget for both passes (Review Focus 1).
    let scroll_deadline = Instant::now() + SCROLL_CAP;
    evaluate(
        page,
        SETTLE_DOWN,
        scroll_args(scroll_deadline, Instant::now()),
    )
    .await?;
    network.wait(NETWORK_QUIET, NETWORK_IDLE_MAX).await;
    evaluate(page, SETTLE_WAIT, json!({})).await?;
    evaluate(
        page,
        SETTLE_UP,
        scroll_args(scroll_deadline, Instant::now()),
    )
    .await?;
    tokio::time::sleep(Duration::from_millis(SETTLE_DELAY_MS) + setup.wait).await;
    evaluate(page, PIN_SCROLL, json!({})).await?;
    evaluate(page, FREEZE_ANIMATIONS, json!({})).await?;

    let png = full_page_png(page, setup).await?;
    tokio::fs::write(file, png)
        .await
        .map_err(|e| format!("cannot write {}: {e}", file.display()))
}

/// Dismisses every JavaScript dialog (`alert`, `confirm`, `prompt`,
/// `beforeunload`) as Playwright does without a dialog listener. An open dialog
/// would block the page until the navigation times out.
struct DialogDismisser {
    task: JoinHandle<()>,
}

impl DialogDismisser {
    async fn watch(page: &Page) -> chromiumoxide::Result<Self> {
        let mut dialogs = page
            .event_listener::<EventJavascriptDialogOpening>()
            .await?;
        let page = page.clone();
        let task = tokio::spawn(async move {
            while dialogs.next().await.is_some() {
                let _ = page.execute(HandleJavaScriptDialogParams::new(false)).await;
            }
        });
        Ok(DialogDismisser { task })
    }
}

impl Drop for DialogDismisser {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// CSP bypass, viewport, touch, media features, cookies and the theme storage script.
async fn prepare(page: &Page, setup: &ShotSetup<'_>) -> Result<(), CdpError> {
    // A strict `style-src` would block the injected hiding styles, silently.
    page.execute(SetBypassCspParams::new(true)).await?;
    set_viewport(page, setup).await?;
    if setup.mobile {
        enable_touch(page).await?;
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

async fn set_viewport(page: &Page, setup: &ShotSetup<'_>) -> Result<(), CdpError> {
    page.execute(SetDeviceMetricsOverrideParams::new(
        i64::from(setup.viewport.width),
        i64::from(setup.viewport.height),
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

/// Scroll budget left until `deadline`, and the depth cap, as asset args.
fn scroll_args(deadline: Instant, now: Instant) -> Value {
    let left = deadline.saturating_duration_since(now).as_millis() as u64;
    json!({ "maxMs": left, "maxY": SCROLL_CAP_PX })
}

async fn enable_touch(page: &Page) -> Result<(), CdpError> {
    let mut touch = SetTouchEmulationEnabledParams::new(true);
    touch.max_touch_points = Some(5);
    page.execute(touch).await?;
    Ok(())
}

#[derive(Deserialize)]
struct Size {
    width: f64,
    height: f64,
}

/// Playwright's Chromium full-page capture: clip to the document size and
/// capture beyond the viewport, without resizing it (so `100vh` stays put).
async fn full_page_png(page: &Page, setup: &ShotSetup<'_>) -> Result<Vec<u8>, String> {
    let size: Size = serde_json::from_value(evaluate_value(page, FULL_PAGE_SIZE, json!({})).await?)
        .map_err(|_| "the page has no document body to capture".to_string())?;
    let fits = size.width <= f64::from(setup.viewport.width)
        && size.height <= f64::from(setup.viewport.height);
    let params = CaptureScreenshotParams {
        format: Some(CaptureScreenshotFormat::Png),
        clip: Some(Clip {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
            scale: 1.0,
        }),
        capture_beyond_viewport: Some(!fits),
        ..Default::default()
    };
    let data = page.execute(params).await.map_err(message)?.result.data;
    // Capturing beyond the viewport drops touch emulation; Playwright re-enables it.
    if !fits && setup.mobile {
        enable_touch(page).await.map_err(message)?;
    }
    base64::engine::general_purpose::STANDARD
        .decode(AsRef::<str>::as_ref(&data))
        .map_err(|e| format!("invalid screenshot data: {e}"))
}

/// `asset` is a function expression; the result is a call with `args` as JSON.
fn call(asset: &str, args: &Value) -> String {
    format!("{}({args})", asset.trim())
}

/// Runs an asset in the page and awaits its promise.
async fn evaluate(page: &Page, asset: &str, args: Value) -> Result<(), String> {
    evaluate_value(page, asset, args).await.map(drop)
}

/// Runs an asset in the page and returns its awaited result as JSON.
async fn evaluate_value(page: &Page, asset: &str, args: Value) -> Result<Value, String> {
    let mut params = EvaluateParams::new(call(asset, &args));
    params.await_promise = Some(true);
    params.return_by_value = Some(true);
    let res = page.execute(params).await.map_err(message)?.result;
    match res.exception_details {
        None => Ok(res.result.value.unwrap_or(Value::Null)),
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
            FULL_PAGE_SIZE,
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
    fn one_scroll_budget_for_both_passes() {
        let t0 = Instant::now();
        let deadline = t0 + SCROLL_CAP;
        assert_eq!(scroll_args(deadline, t0)["maxMs"], 60_000);
        assert_eq!(
            scroll_args(deadline, t0 + Duration::from_secs(45))["maxMs"],
            15_000
        );
        assert_eq!(
            scroll_args(deadline, t0 + Duration::from_secs(90))["maxMs"],
            0
        );
        assert_eq!(scroll_args(deadline, t0)["maxY"], 50_000);
    }

    #[test]
    fn caret_is_hidden() {
        assert!(HIDE_CARET_CSS.contains("caret-color: transparent !important"));
    }

    #[test]
    fn first_line_only() {
        assert_eq!(first_line("a\nb".into()), "a");
        assert_eq!(first_line("a".into()), "a");
    }
}
