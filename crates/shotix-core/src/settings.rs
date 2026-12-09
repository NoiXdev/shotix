use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SettingsError {
    #[error("invalid size `{0}` (expected WIDTHxHEIGHT, both greater than 0)")]
    InvalidSize(String),
    #[error("invalid cookie `{0}` (expected name=value)")]
    InvalidCookie(String),
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Cookie {
    pub name: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub sizes: Vec<String>,
    pub themes: Vec<Theme>,
    pub dpr: f64,
    pub mobile: bool,
    pub hide: Vec<String>,
    pub cookies: Vec<Cookie>,
    pub storage_theme_key: Option<String>,
    pub wait: u64,
    pub timeout: u64,
    pub out: PathBuf,
    /// Write each run to a folder of its own inside `out`.
    pub subfolder: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sizes: vec!["1520x949".into(), "390x774".into()],
            themes: vec![Theme::Light],
            dpr: 1.0,
            mobile: false,
            hide: Vec::new(),
            cookies: Vec::new(),
            storage_theme_key: None,
            wait: 0,
            timeout: 60_000,
            out: PathBuf::from("./shots"),
            subfolder: false,
        }
    }
}

impl Settings {
    pub fn gui_default(pictures_dir: &Path) -> Settings {
        Settings {
            themes: vec![Theme::Light, Theme::Dark],
            mobile: true,
            subfolder: true,
            out: pictures_dir.join("Shotix"),
            ..Settings::default()
        }
    }

    /// Checks what a run needs: a finite pixel ratio above 0, at least one
    /// size, all of them valid, and at least one theme. The error is a
    /// message for the user.
    pub fn validate(&self) -> Result<(), String> {
        if !(self.dpr.is_finite() && self.dpr > 0.0) {
            return Err(format!(
                "invalid device pixel ratio {} (expected a number greater than 0)",
                self.dpr
            ));
        }
        if self.sizes.is_empty() {
            return Err("no size selected (expected at least one WIDTHxHEIGHT)".into());
        }
        for size in &self.sizes {
            parse_size(size).map_err(|e| e.to_string())?;
        }
        if self.themes.is_empty() {
            return Err("no colour theme selected (expected light, dark or both)".into());
        }
        Ok(())
    }

    pub fn viewports(&self) -> Result<Vec<Viewport>, SettingsError> {
        self.sizes.iter().map(|s| parse_size(s)).collect()
    }

    /// Expands a leading `~` in the output folder to the user's home folder,
    /// as a shell would (`"out": "~/Pictures/Shotix"`).
    pub fn expand_out_home(&mut self) {
        self.out = expand_home(&self.out, dirs::home_dir().as_deref());
    }
}

/// `path` with a leading `~` component (`~` or `~/…`) replaced by `home`.
/// Other paths, and every path without a `home`, stay as they are.
pub fn expand_home(path: &Path, home: Option<&Path>) -> PathBuf {
    match (home, path.strip_prefix("~")) {
        (Some(home), Ok(rest)) if rest.as_os_str().is_empty() => home.to_path_buf(),
        (Some(home), Ok(rest)) => home.join(rest),
        _ => path.to_path_buf(),
    }
}

pub fn parse_size(s: &str) -> Result<Viewport, SettingsError> {
    let err = || SettingsError::InvalidSize(s.to_string());
    let (w, h) = s.split_once(['x', 'X', '×', '*']).ok_or_else(err)?;
    let width: u32 = w.trim().parse().map_err(|_| err())?;
    let height: u32 = h.trim().parse().map_err(|_| err())?;
    if width == 0 || height == 0 {
        return Err(err());
    }
    Ok(Viewport { width, height })
}

pub fn parse_cookie(s: &str) -> Result<Cookie, SettingsError> {
    let err = || SettingsError::InvalidCookie(s.to_string());
    let (name, value) = s.split_once('=').ok_or_else(err)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(err());
    }
    Ok(Cookie {
        name: name.to_string(),
        value: value.trim().to_string(),
    })
}

pub fn parse_cookie_list(s: &str) -> Result<Vec<Cookie>, SettingsError> {
    s.split([';', '\n', '\r'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(parse_cookie)
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn subfolder_defaults() {
        let s: super::Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.subfolder);
        assert!(!super::Settings::default().subfolder);
        assert!(super::Settings::gui_default(std::path::Path::new("/p")).subfolder);
    }

    use super::*;

    #[test]
    fn parse_size_variants() {
        assert_eq!(
            parse_size("1520x949").unwrap(),
            Viewport {
                width: 1520,
                height: 949
            }
        );
        assert_eq!(
            parse_size(" 390 × 774 ").unwrap(),
            Viewport {
                width: 390,
                height: 774
            }
        );
        assert_eq!(
            parse_size("1280*800").unwrap(),
            Viewport {
                width: 1280,
                height: 800
            }
        );
        assert_eq!(
            parse_size("1280X800").unwrap(),
            Viewport {
                width: 1280,
                height: 800
            }
        );
        assert!(parse_size("0x900").is_err());
        assert!(parse_size("wide").is_err());
    }

    #[test]
    fn cookie_parsing() {
        assert_eq!(
            parse_cookie("intro_seen=1").unwrap(),
            Cookie {
                name: "intro_seen".into(),
                value: "1".into()
            }
        );
        assert_eq!(parse_cookie("t=a=b").unwrap().value, "a=b");
        assert_eq!(parse_cookie_list("a=1; b=2\nc=3").unwrap().len(), 3);
        assert!(parse_cookie("novalue").is_err());
    }

    #[test]
    fn settings_json_round_trip_uses_camel_case() {
        let s = Settings {
            storage_theme_key: Some("site-theme".into()),
            ..Settings::default()
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["storageThemeKey"], "site-theme");
        assert_eq!(v["themes"][0], "light");
        assert_eq!(
            serde_json::from_value::<Settings>(serde_json::json!({})).unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn validate_accepts_the_defaults() {
        assert_eq!(Settings::default().validate(), Ok(()));
        assert_eq!(Settings::gui_default(Path::new("/p")).validate(), Ok(()));
    }

    #[test]
    fn validate_rejects_bad_dpr() {
        for dpr in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let s = Settings {
                dpr,
                ..Settings::default()
            };
            let e = s.validate().unwrap_err();
            assert!(e.contains("pixel ratio"), "{dpr}: {e}");
        }
    }

    #[test]
    fn validate_rejects_bad_sizes() {
        for size in ["0x900", "900x0", "wide", ""] {
            let s = Settings {
                sizes: vec!["1520x949".into(), size.into()],
                ..Settings::default()
            };
            assert_eq!(
                s.validate(),
                Err(SettingsError::InvalidSize(size.into()).to_string())
            );
        }
    }

    #[test]
    fn validate_needs_a_size() {
        let s = Settings {
            sizes: vec![],
            ..Settings::default()
        };
        assert!(s.validate().unwrap_err().contains("size"));
    }

    #[test]
    fn validate_needs_a_theme() {
        let s = Settings {
            themes: vec![],
            ..Settings::default()
        };
        assert!(s.validate().unwrap_err().contains("theme"));
    }

    #[test]
    fn a_leading_tilde_means_the_home_folder() {
        let home = Path::new("/home/me");
        let expand = |p: &str| expand_home(Path::new(p), Some(home));
        assert_eq!(expand("~"), Path::new("/home/me"));
        assert_eq!(
            expand("~/Pictures/Shotix"),
            Path::new("/home/me/Pictures/Shotix")
        );
        // Only a whole leading `~` component: `~user` and inner tildes stay.
        assert_eq!(expand("~other/x"), Path::new("~other/x"));
        assert_eq!(expand("/a/~/b"), Path::new("/a/~/b"));
        assert_eq!(expand("shots"), Path::new("shots"));
        assert_eq!(expand(""), Path::new(""));
        // Without a home folder nothing changes.
        assert_eq!(expand_home(Path::new("~/x"), None), Path::new("~/x"));
    }

    #[test]
    fn expand_out_home_uses_the_users_home_folder() {
        let Some(home) = dirs::home_dir() else { return };
        let mut s = Settings {
            out: "~/Shotix".into(),
            ..Settings::default()
        };
        s.expand_out_home();
        assert_eq!(s.out, home.join("Shotix"));
    }

    #[test]
    fn gui_default_and_viewports() {
        let s = Settings::gui_default(Path::new("/p"));
        assert_eq!(s.themes, [Theme::Light, Theme::Dark]);
        assert!(s.mobile);
        assert_eq!(s.out, Path::new("/p/Shotix"));
        assert_eq!(s.viewports().unwrap().len(), 2);
    }
}
