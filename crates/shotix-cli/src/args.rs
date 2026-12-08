//! Command line arguments and their merge into a capture `Job`.

use std::path::{Path, PathBuf};

use clap::{Parser, ValueEnum};
use shotix_core::engine::Job;
use shotix_core::exchange::{ExchangeBody, ExchangeError, read_exchange};
use shotix_core::library::Library;
use shotix_core::settings::{Settings, SettingsError, Theme, parse_cookie, parse_size};
use shotix_core::urls::{UrlError, collect_urls};

#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// Invalid combination or value: exit code 2.
    #[error("{0}")]
    Usage(String),
    /// Anything that fails at run time: exit code 1.
    #[error("{0}")]
    Runtime(String),
}

impl From<SettingsError> for CliError {
    fn from(e: SettingsError) -> Self {
        CliError::Usage(e.to_string())
    }
}

impl From<UrlError> for CliError {
    fn from(e: UrlError) -> Self {
        CliError::Usage(e.to_string())
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum ThemeArg {
    Light,
    Dark,
}

impl From<ThemeArg> for Theme {
    fn from(t: ThemeArg) -> Theme {
        match t {
            ThemeArg::Light => Theme::Light,
            ThemeArg::Dark => Theme::Dark,
        }
    }
}

/// Full-page screenshots of websites at several viewport sizes, light and dark.
#[derive(Parser, Debug, Default)]
#[command(name = "shotix", version, about)]
pub struct Args {
    /// URLs, or text files with one URL per line.
    #[arg(value_name = "URL|FILE")]
    pub inputs: Vec<String>,
    /// Viewports as WIDTHxHEIGHT, comma separated [default: 1520x949,390x774].
    #[arg(
        long,
        value_delimiter = ',',
        value_name = "LIST",
        conflicts_with = "widths"
    )]
    pub sizes: Option<Vec<String>>,
    /// Widths instead of --sizes; the height comes from --height.
    #[arg(long, value_delimiter = ',', value_name = "LIST")]
    pub widths: Option<Vec<u32>>,
    /// Viewport height for --widths [default: 900].
    #[arg(long, value_name = "N", requires = "widths")]
    pub height: Option<u32>,
    /// Device pixel ratio [default: 1].
    #[arg(long, value_name = "N")]
    pub dpr: Option<f64>,
    /// Colour scheme(s), comma separated [default: light].
    #[arg(long, value_delimiter = ',', value_name = "LIST")]
    pub theme: Option<Vec<ThemeArg>>,
    /// Output folder [default: ./shots].
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
    /// Touch/mobile emulation for widths below 768.
    #[arg(long)]
    pub mobile: bool,
    /// Hide extra elements by CSS selector (repeatable).
    #[arg(long, value_name = "SEL")]
    pub hide: Vec<String>,
    /// Cookie to set before loading, NAME=VALUE (repeatable).
    #[arg(long, value_name = "NAME=VALUE")]
    pub cookie: Vec<String>,
    /// localStorage key that receives the chosen theme.
    #[arg(long, value_name = "KEY")]
    pub storage_theme_key: Option<String>,
    /// Extra delay in ms before each capture [default: 0].
    #[arg(long, value_name = "MS")]
    pub wait: Option<u64>,
    /// Navigation timeout in ms [default: 60000].
    #[arg(long, value_name = "MS")]
    pub timeout: Option<u64>,
    /// Collection: an exchange file or the name of a library collection.
    #[arg(long, value_name = "FILE|NAME")]
    pub collection: Option<String>,
    /// Preset: an exchange file or the name of a library preset.
    #[arg(long, value_name = "FILE|NAME")]
    pub preset: Option<String>,
    /// Browser executable (overrides SHOTIX_CHROME and the library setting).
    #[arg(long, value_name = "PATH")]
    pub chrome: Option<PathBuf>,
    /// Print every event as one JSON line on stdout.
    #[arg(long)]
    pub json: bool,
}

fn exchange(path: &Path) -> Result<ExchangeBody, CliError> {
    match read_exchange(path) {
        Ok(f) => Ok(f.body),
        Err(e @ ExchangeError::Io(_)) => Err(CliError::Runtime(format!(
            "cannot read {}: {e}",
            path.display()
        ))),
        Err(e) => Err(CliError::Usage(format!("{}: {e}", path.display()))),
    }
}

fn need_library<'a>(lib: Option<&'a Library>, what: &str) -> Result<&'a Library, CliError> {
    lib.ok_or_else(|| CliError::Runtime(format!("no library available to look up the {what}")))
}

impl Args {
    /// Merges defaults, collection/preset and explicit flags into a job.
    ///
    /// `lib` is only consulted for names given to `--collection` or `--preset`.
    pub fn into_job(self, lib: Option<&Library>) -> Result<Job, CliError> {
        let mut settings = Settings::default();
        let mut inputs: Vec<String> = Vec::new();

        let mut preset_settings: Option<Settings> = None;
        let mut collection_settings: Option<Settings> = None;

        if let Some(value) = &self.preset {
            let path = Path::new(value);
            preset_settings = Some(if path.is_file() {
                match exchange(path)? {
                    ExchangeBody::Preset { settings, .. } => settings,
                    ExchangeBody::Collection { .. } => {
                        return Err(CliError::Usage(format!(
                            "{value} is a collection file, not a preset"
                        )));
                    }
                }
            } else {
                need_library(lib, "preset")?
                    .find_preset_by_name(value)
                    .map(|p| p.settings.clone())
                    .ok_or_else(|| CliError::Runtime(format!("preset `{value}` not found")))?
            });
        }

        if let Some(value) = &self.collection {
            let path = Path::new(value);
            let (urls, s) = if path.is_file() {
                match exchange(path)? {
                    ExchangeBody::Collection { urls, settings, .. } => (urls, settings),
                    ExchangeBody::Preset { .. } => {
                        return Err(CliError::Usage(format!(
                            "{value} is a preset file, not a collection"
                        )));
                    }
                }
            } else {
                let lib = need_library(lib, "collection")?;
                let c = lib
                    .find_collection_by_name(value)
                    .ok_or_else(|| CliError::Runtime(format!("collection `{value}` not found")))?;
                (c.urls.clone(), lib.effective_settings(c))
            };
            inputs.extend(urls);
            collection_settings = Some(s);
        }

        if let Some(s) = preset_settings.or(collection_settings) {
            settings = s;
        }

        inputs.extend(self.inputs);

        if let Some(widths) = self.widths {
            let height = self.height.unwrap_or(900);
            settings.sizes = widths.iter().map(|w| format!("{w}x{height}")).collect();
        } else if let Some(sizes) = self.sizes {
            settings.sizes = sizes;
        }
        if let Some(dpr) = self.dpr {
            settings.dpr = dpr;
        }
        if let Some(themes) = self.theme {
            settings.themes = themes.into_iter().map(Theme::from).collect();
        }
        if let Some(out) = self.out {
            settings.out = out;
        }
        if self.mobile {
            settings.mobile = true;
        }
        if !self.hide.is_empty() {
            settings.hide = self.hide;
        }
        if !self.cookie.is_empty() {
            settings.cookies = self
                .cookie
                .iter()
                .map(|c| parse_cookie(c))
                .collect::<Result<_, _>>()?;
        }
        if let Some(key) = self.storage_theme_key {
            settings.storage_theme_key = Some(key);
        }
        if let Some(wait) = self.wait {
            settings.wait = wait;
        }
        if let Some(timeout) = self.timeout {
            settings.timeout = timeout;
        }

        for size in &settings.sizes {
            parse_size(size)?;
        }
        let urls = collect_urls(&inputs)?;
        Ok(Job { urls, settings })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Args {
        Args::try_parse_from(std::iter::once("shotix").chain(args.iter().copied())).unwrap()
    }

    fn write(dir: &Path, name: &str, json: &str) -> String {
        let p = dir.join(name);
        std::fs::write(&p, json).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn defaults_without_flags() {
        let job = parse(&["https://a.test/"]).into_job(None).unwrap();
        assert_eq!(job.settings, Settings::default());
        assert_eq!(job.urls.len(), 1);
    }

    #[test]
    fn flags_override_preset_file() {
        let dir = tempfile::tempdir().unwrap();
        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"dpr":2,"mobile":true}}"#,
        );
        let job = parse(&["https://a.test/", "--preset", &preset])
            .into_job(None)
            .unwrap();
        assert_eq!(job.settings.dpr, 2.0);
        assert!(job.settings.mobile);
        let job = parse(&["https://a.test/", "--preset", &preset, "--dpr", "3"])
            .into_job(None)
            .unwrap();
        assert_eq!(job.settings.dpr, 3.0);
        assert!(job.settings.mobile);
    }

    #[test]
    fn widths_use_height() {
        let job = parse(&["https://a.test/", "--widths", "1920,390", "--height", "800"])
            .into_job(None)
            .unwrap();
        assert_eq!(job.settings.sizes, ["1920x800", "390x800"]);
        let job = parse(&["https://a.test/", "--widths", "1920"])
            .into_job(None)
            .unwrap();
        assert_eq!(job.settings.sizes, ["1920x900"]);
    }

    #[test]
    fn widths_conflict_with_sizes_and_height_needs_widths() {
        assert!(Args::try_parse_from(["shotix", "--widths", "1", "--sizes", "1x1"]).is_err());
        assert!(Args::try_parse_from(["shotix", "--height", "5"]).is_err());
    }

    #[test]
    fn preset_file_example() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/example.shotix.json");
        let job = parse(&["https://a.test/", "--preset", path.to_str().unwrap()])
            .into_job(None)
            .unwrap();
        assert_eq!(job.settings.cookies.len(), 1);
        assert_eq!(job.settings.cookies[0].name, "intro_seen");
        assert_eq!(job.settings.storage_theme_key.as_deref(), Some("site-theme"));
    }

    #[test]
    fn collection_by_name_from_library() {
        let mut lib = Library::default_for(Path::new("/tmp"));
        lib.collections.push(shotix_core::library::Collection {
            id: "c".into(),
            name: "Site".into(),
            urls: vec!["https://c.test/x".into()],
            settings: None,
            preset_id: Some("standard".into()),
        });
        let job = parse(&["https://a.test/", "--collection", "Site"])
            .into_job(Some(&lib))
            .unwrap();
        let urls: Vec<_> = job.urls.iter().map(|u| u.as_str()).collect();
        assert_eq!(urls, ["https://c.test/x", "https://a.test/"]);
        assert_eq!(job.settings.themes.len(), 2); // from the standard preset
        assert!(job.settings.mobile);
    }

    #[test]
    fn unknown_names_are_runtime_errors_and_wrong_kind_is_usage() {
        let lib = Library::default_for(Path::new("/tmp"));
        let e = parse(&["--collection", "nope"]).into_job(Some(&lib));
        assert!(matches!(e, Err(CliError::Runtime(m)) if m.contains("nope")));
        let dir = tempfile::tempdir().unwrap();
        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{}}"#,
        );
        let e = parse(&["--collection", &preset]).into_job(Some(&lib));
        assert!(matches!(e, Err(CliError::Usage(_))));
    }

    #[test]
    fn collection_and_preset_combine() {
        let dir = tempfile::tempdir().unwrap();
        let c = write(
            dir.path(),
            "c.json",
            r#"{"schema":1,"kind":"collection","name":"c","urls":["https://c.test/"],"settings":{"dpr":2},"presetName":null}"#,
        );
        let p = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"dpr":4}}"#,
        );
        let job = parse(&["--collection", &c, "--preset", &p])
            .into_job(None)
            .unwrap();
        assert_eq!(job.urls.len(), 1);
        assert_eq!(job.settings.dpr, 4.0);
    }
}
