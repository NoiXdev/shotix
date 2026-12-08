use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const LATEST_ENDPOINT: &str = "https://api.github.com/repos/NoiXdev/shotix/releases/latest";

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("invalid release data: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("latest release is a draft or prerelease")]
    NotStable,
    #[error("request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("unexpected HTTP status {0}")]
    Status(u16),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Release {
    /// Version without a leading `v`.
    pub version: String,
    pub url: String,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
}

pub fn parse_latest(json: &str) -> Result<Release, UpdateError> {
    let raw: RawRelease = serde_json::from_str(json)?;
    if raw.prerelease || raw.draft {
        return Err(UpdateError::NotStable);
    }
    Ok(Release {
        version: strip_v(&raw.tag_name).to_string(),
        url: raw.html_url,
    })
}

fn strip_v(v: &str) -> &str {
    v.strip_prefix('v').unwrap_or(v)
}

/// True when `candidate` is a stable version strictly newer than `current`.
pub fn is_newer(current: &str, candidate: &str) -> bool {
    let (Ok(cur), Ok(cand)) = (
        semver::Version::parse(strip_v(current)),
        semver::Version::parse(strip_v(candidate)),
    ) else {
        return false;
    };
    cand.pre.is_empty() && cand > cur
}

pub fn should_notify(
    current: &str,
    latest: &Release,
    dismissed: Option<&str>,
    enabled: bool,
) -> bool {
    enabled
        && is_newer(current, &latest.version)
        && dismissed.is_none_or(|d| strip_v(d) != latest.version)
}

pub async fn fetch_latest(endpoint: &str, current_version: &str) -> Result<Release, UpdateError> {
    crate::net::install_crypto_provider();
    let resp = reqwest::Client::new()
        .get(endpoint)
        .header("User-Agent", format!("Shotix/{current_version}"))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(UpdateError::Status(resp.status().as_u16()));
    }
    parse_latest(&resp.text().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_newer_cases() {
        assert!(is_newer("1.2.1", "v1.3.0"));
        assert!(!is_newer("1.3.0", "1.3.0"));
        assert!(!is_newer("1.3.0", "1.2.9"));
        assert!(!is_newer("1.2.0", "1.3.0-beta.1"));
        assert!(!is_newer("1.2.0", "garbage"));
    }

    #[test]
    fn should_notify_respects_dismiss_and_toggle() {
        let latest = Release {
            version: "1.3.0".into(),
            url: "u".into(),
        };
        assert!(should_notify("1.2.0", &latest, None, true));
        assert!(!should_notify("1.2.0", &latest, None, false));
        assert!(!should_notify("1.2.0", &latest, Some("1.3.0"), true));
        assert!(!should_notify("1.2.0", &latest, Some("v1.3.0"), true));
        assert!(should_notify("1.2.0", &latest, Some("1.2.5"), true));
        assert!(!should_notify("1.3.0", &latest, None, true));
    }

    #[test]
    fn release_json_shape() {
        let r = Release {
            version: "1.3.0".into(),
            url: "https://example.test/r".into(),
        };
        assert_eq!(
            serde_json::to_value(r).unwrap(),
            serde_json::json!({"version": "1.3.0", "url": "https://example.test/r"})
        );
    }

    #[test]
    fn parse_latest_reads_tag_and_url() {
        let r = parse_latest(
            r#"{"tag_name":"v1.4.0","html_url":"https://x/r","prerelease":false,"draft":false}"#,
        )
        .unwrap();
        assert_eq!(
            r,
            Release {
                version: "1.4.0".into(),
                url: "https://x/r".into()
            }
        );
        assert!(parse_latest(r#"{"tag_name":"v1.4.0","html_url":"u","prerelease":true}"#).is_err());
        assert!(parse_latest(r#"{"tag_name":"v1.4.0","html_url":"u","draft":true}"#).is_err());
        assert!(parse_latest("not json").is_err());
    }

    #[tokio::test]
    async fn fetch_latest_against_local_server() {
        use axum::{Router, http::HeaderMap, routing::get};
        let app = Router::new()
            .route(
                "/ok",
                get(|h: HeaderMap| async move {
                    assert_eq!(h.get("user-agent").unwrap(), "Shotix/1.0.0");
                    r#"{"tag_name":"v2.0.0","html_url":"https://x/2"}"#
                }),
            )
            .route(
                "/missing",
                get(|| async { (axum::http::StatusCode::NOT_FOUND, "no") }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let r = fetch_latest(&format!("http://{addr}/ok"), "1.0.0")
            .await
            .unwrap();
        assert_eq!(r.version, "2.0.0");
        assert!(
            fetch_latest(&format!("http://{addr}/missing"), "1.0.0")
                .await
                .is_err()
        );
    }
}
