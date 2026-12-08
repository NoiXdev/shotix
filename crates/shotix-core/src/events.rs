use crate::settings::Theme;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShotInfo {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub theme: Theme,
    pub file: PathBuf,
    pub done: usize,
    pub total: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total: usize,
    pub done: usize,
    pub failed: usize,
    pub out: PathBuf,
    pub aborted: bool,
}

/// Progress stream shared by the engine, the CLI (`--json`) and the app.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    Start {
        total: usize,
        out: PathBuf,
    },
    BrowserDownload {
        received: u64,
        total: Option<u64>,
    },
    Shot(ShotInfo),
    Ok(ShotInfo),
    Warn {
        #[serde(flatten)]
        shot: ShotInfo,
        message: String,
    },
    Error {
        #[serde(flatten)]
        shot: ShotInfo,
        message: String,
    },
    Fatal {
        message: String,
    },
    End(Summary),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Theme;
    use std::path::PathBuf;

    fn info() -> ShotInfo {
        ShotInfo {
            url: "https://a.test/".into(),
            width: 1520,
            height: 949,
            theme: Theme::Light,
            file: PathBuf::from("a.png"),
            done: 1,
            total: 2,
        }
    }

    #[test]
    fn event_json_shape() {
        let v = serde_json::to_value(Event::Ok(info())).unwrap();
        assert_eq!(v["type"], "ok");
        assert_eq!(v["url"], "https://a.test/");
        assert_eq!(v["done"], 1);
        assert_eq!(v["theme"], "light");

        let v = serde_json::to_value(Event::BrowserDownload {
            received: 5,
            total: None,
        })
        .unwrap();
        assert_eq!(v["type"], "browser-download");
        assert_eq!(v["received"], 5);

        let v = serde_json::to_value(Event::Warn {
            shot: info(),
            message: "m".into(),
        })
        .unwrap();
        assert_eq!(v["type"], "warn");
        assert_eq!(v["url"], "https://a.test/");
        assert_eq!(v["message"], "m");
    }
}
