//! Command line arguments and their merge into a capture `Job`.

use std::path::{Path, PathBuf};

use clap::{Parser, ValueEnum};
use shotix_core::engine::Job;
use shotix_core::exchange::{ExchangeBody, ExchangeError, read_exchange};
use shotix_core::library::Library;
use shotix_core::settings::{Settings, SettingsError, Theme, parse_cookie};
use shotix_core::urls::{UrlError, collect_urls, parse_url};
use url::Url;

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
#[command(
    name = "shotix",
    version,
    about,
    after_help = "Explicit flags override the values of --collection and --preset. \
                  List flags (--sizes, --widths, --theme, --hide, --cookie) replace \
                  those lists; they do not add to them."
)]
pub struct Args {
    /// URLs, or text files with one URL per line.
    #[arg(value_name = "URL|FILE")]
    pub inputs: Vec<String>,
    /// Viewports as WIDTHxHEIGHT, comma separated; replaces the preset's sizes
    /// [default: 1520x949,390x774].
    #[arg(
        long,
        value_delimiter = ',',
        value_name = "LIST",
        conflicts_with = "widths"
    )]
    pub sizes: Option<Vec<String>>,
    /// Widths instead of --sizes, comma separated; replaces the preset's sizes.
    /// The height comes from --height.
    #[arg(long, value_delimiter = ',', value_name = "LIST")]
    pub widths: Option<Vec<u32>>,
    /// Viewport height for --widths [default: 900].
    #[arg(long, value_name = "N", requires = "widths")]
    pub height: Option<u32>,
    /// Device pixel ratio [default: 1].
    #[arg(long, value_name = "N")]
    pub dpr: Option<f64>,
    /// Colour scheme(s), comma separated; replaces the preset's themes
    /// [default: light].
    #[arg(long, value_delimiter = ',', value_name = "LIST")]
    pub theme: Option<Vec<ThemeArg>>,
    /// Output folder [default: ./shots].
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
    /// Touch/mobile emulation for widths below 768.
    #[arg(long, conflicts_with = "no_mobile")]
    pub mobile: bool,
    /// No touch/mobile emulation, even if the preset turns it on.
    #[arg(long)]
    pub no_mobile: bool,
    /// Write each run to a subfolder named after the collection and the time.
    #[arg(long, conflicts_with = "no_subfolder")]
    pub subfolder: bool,
    /// No subfolder, even if the preset or collection turns it on.
    #[arg(long)]
    pub no_subfolder: bool,
    /// Hide extra elements by CSS selector (repeatable); replaces the preset's
    /// selectors.
    #[arg(long, value_name = "SEL")]
    pub hide: Vec<String>,
    /// Cookie to set before loading, NAME=VALUE (repeatable); replaces the
    /// preset's cookies.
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

/// True for an entry that names a local file rather than a host: a path from
/// the root, home or current folder, a drive, a network share or a `file:` URL.
fn is_local_path(entry: &str) -> bool {
    let bytes = entry.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\');
    drive
        || entry.starts_with(['/', '\\', '~', '.'])
        || entry
            .get(..5)
            .is_some_and(|head| head.eq_ignore_ascii_case("file:"))
}

/// The URLs of a collection. Unlike the command line's inputs, an entry is
/// never read as a URL file: a collection may come from an import, and must
/// not make a run read local files. Blank entries are skipped, as in the app.
fn collection_urls(entries: &[String]) -> Result<Vec<Url>, CliError> {
    entries
        .iter()
        .map(|entry| entry.trim())
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            if is_local_path(entry) {
                return Err(CliError::Usage(format!(
                    "collection entry `{entry}` is not a URL"
                )));
            }
            Ok(parse_url(entry)?)
        })
        .collect()
}

/// The library for looking up the `what` named `name`.
fn lookup<'a>(
    library: &impl Fn() -> Result<&'a Library, CliError>,
    what: &str,
    name: &str,
) -> Result<&'a Library, CliError> {
    library().map_err(|e| CliError::Runtime(format!("cannot look up the {what} `{name}`: {e}")))
}

impl Args {
    /// Merges defaults, collection/preset and explicit flags into a job.
    ///
    /// `library` is only called for names given to `--collection` or `--preset`.
    pub fn into_job<'a>(
        self,
        library: impl Fn() -> Result<&'a Library, CliError>,
    ) -> Result<Job, CliError> {
        let mut settings = Settings::default();
        let mut collection: Vec<Url> = Vec::new();
        let mut job_name: Option<String> = None;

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
                lookup(&library, "preset", value)?
                    .find_preset_by_name(value)
                    .map(|p| p.settings.clone())
                    .ok_or_else(|| CliError::Runtime(format!("preset `{value}` not found")))?
            });
        }

        if let Some(value) = &self.collection {
            let path = Path::new(value);
            let (urls, s) = if path.is_file() {
                match exchange(path)? {
                    ExchangeBody::Collection {
                        name,
                        urls,
                        settings,
                        ..
                    } => {
                        job_name = Some(name);
                        (urls, settings)
                    }
                    ExchangeBody::Preset { .. } => {
                        return Err(CliError::Usage(format!(
                            "{value} is a preset file, not a collection"
                        )));
                    }
                }
            } else {
                let lib = lookup(&library, "collection", value)?;
                let c = lib
                    .find_collection_by_name(value)
                    .ok_or_else(|| CliError::Runtime(format!("collection `{value}` not found")))?;
                job_name = Some(c.name.clone());
                (c.urls.clone(), lib.effective_settings(c))
            };
            collection = collection_urls(&urls)?;
            collection_settings = Some(s);
        }

        if let Some(s) = preset_settings.or(collection_settings) {
            settings = s;
        }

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
        if self.no_mobile {
            settings.mobile = false;
        }
        if self.subfolder {
            settings.subfolder = true;
        }
        if self.no_subfolder {
            settings.subfolder = false;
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

        settings.expand_out_home();
        settings.validate().map_err(CliError::Usage)?;
        let mut urls = collection;
        urls.extend(collect_urls(&self.inputs)?);
        Ok(Job {
            urls,
            settings,
            name: job_name,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Args {
        Args::try_parse_from(std::iter::once("shotix").chain(args.iter().copied())).unwrap()
    }

    /// For runs that must not read the library at all.
    fn no_library<'a>() -> Result<&'a Library, CliError> {
        panic!("the library must not be read")
    }

    fn write(dir: &Path, name: &str, json: &str) -> String {
        let p = dir.join(name);
        std::fs::write(&p, json).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn defaults_without_flags() {
        let job = parse(&["https://a.test/"]).into_job(no_library).unwrap();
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
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.dpr, 2.0);
        assert!(job.settings.mobile);
        let job = parse(&["https://a.test/", "--preset", &preset, "--dpr", "3"])
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.dpr, 3.0);
        assert!(job.settings.mobile);
    }

    #[test]
    fn a_leading_tilde_in_the_output_folder_is_the_home_folder() {
        let Some(home) = dirs::home_dir() else { return };
        // `--out=~/x` reaches the CLI unexpanded; so does an `out` from a file.
        let job = parse(&["https://a.test/", "--out=~/shots"])
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.out, home.join("shots"));
        let dir = tempfile::tempdir().unwrap();
        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"out":"~/Pictures/Shotix"}}"#,
        );
        let job = parse(&["https://a.test/", "--preset", &preset])
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.out, home.join("Pictures/Shotix"));
        // Relative folders stay relative to the working directory.
        let job = parse(&["https://a.test/"]).into_job(no_library).unwrap();
        assert_eq!(job.settings.out, Path::new("./shots"));
    }

    #[test]
    fn widths_use_height() {
        let job = parse(&["https://a.test/", "--widths", "1920,390", "--height", "800"])
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.sizes, ["1920x800", "390x800"]);
        let job = parse(&["https://a.test/", "--widths", "1920"])
            .into_job(no_library)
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
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.cookies.len(), 1);
        assert_eq!(job.settings.cookies[0].name, "intro_seen");
        assert_eq!(
            job.settings.storage_theme_key.as_deref(),
            Some("site-theme")
        );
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
            .into_job(|| Ok(&lib))
            .unwrap();
        let urls: Vec<_> = job.urls.iter().map(|u| u.as_str()).collect();
        assert_eq!(urls, ["https://c.test/x", "https://a.test/"]);
        assert_eq!(job.settings.themes.len(), 2); // from the standard preset
        assert!(job.settings.mobile);
    }

    fn library_with(urls: &[&str]) -> Library {
        let mut lib = Library::default_for(Path::new("/tmp"));
        lib.collections.push(shotix_core::library::Collection {
            id: "c".into(),
            name: "Site".into(),
            urls: urls.iter().map(|u| u.to_string()).collect(),
            settings: None,
            preset_id: Some("standard".into()),
        });
        lib
    }

    #[test]
    fn collection_entries_are_urls_never_files() {
        // A collection (an imported one, say) naming a local file must not
        // make the run read it: only the command line may name URL files.
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("list.txt");
        std::fs::write(&list, "https://from-the-file.test/\n").unwrap();
        let list = list.to_string_lossy().into_owned();

        let lib = library_with(&["https://c.test/", &list]);
        let e = parse(&["--collection", "Site"]).into_job(|| Ok(&lib));
        assert!(
            matches!(&e, Err(CliError::Usage(m)) if m.contains(&list) && !m.contains("from-the-file")),
            "{e:?}"
        );

        let file = write(
            dir.path(),
            "c.json",
            &format!(
                r#"{{"schema":1,"kind":"collection","name":"c","urls":[{}],"settings":{{}},"presetName":null}}"#,
                serde_json::to_string(&list).unwrap()
            ),
        );
        let e = parse(&["--collection", &file]).into_job(no_library);
        assert!(
            matches!(&e, Err(CliError::Usage(m)) if m.contains(&list)),
            "{e:?}"
        );

        for entry in [
            "~/list.txt",
            "./list.txt",
            "../list.txt",
            r"C:\list.txt",
            "d:/list.txt",
            r"\\server\list.txt",
            "file:///tmp/list.txt",
        ] {
            let lib = library_with(&[entry]);
            let e = parse(&["--collection", "Site"]).into_job(|| Ok(&lib));
            assert!(
                matches!(&e, Err(CliError::Usage(m)) if m.contains(entry)),
                "{entry}: {e:?}"
            );
        }
    }

    #[test]
    fn collection_entries_parse_as_the_app_parses_them() {
        // `https://` is assumed, blank entries are skipped, the command line
        // follows the collection; an invalid entry is named.
        let lib = library_with(&["c.test/x", "  ", "HTTP://d.test/"]);
        let job = parse(&["https://a.test/", "--collection", "Site"])
            .into_job(|| Ok(&lib))
            .unwrap();
        let urls: Vec<_> = job.urls.iter().map(|u| u.as_str()).collect();
        assert_eq!(
            urls,
            ["https://c.test/x", "http://d.test/", "https://a.test/"]
        );

        let lib = library_with(&["exa mple.test"]);
        let e = parse(&["--collection", "Site"]).into_job(|| Ok(&lib));
        assert!(
            matches!(&e, Err(CliError::Usage(m)) if m.contains("exa mple.test")),
            "{e:?}"
        );
    }

    #[test]
    fn unknown_names_are_runtime_errors_and_wrong_kind_is_usage() {
        let lib = Library::default_for(Path::new("/tmp"));
        let e = parse(&["--collection", "nope"]).into_job(|| Ok(&lib));
        assert!(matches!(e, Err(CliError::Runtime(m)) if m.contains("nope")));
        let dir = tempfile::tempdir().unwrap();
        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{}}"#,
        );
        let e = parse(&["--collection", &preset]).into_job(|| Ok(&lib));
        assert!(matches!(e, Err(CliError::Usage(_))));
    }

    #[test]
    fn invalid_settings_are_usage_errors() {
        let e = parse(&["https://a.test/", "--dpr", "0"]).into_job(no_library);
        assert!(matches!(e, Err(CliError::Usage(m)) if m.contains("pixel ratio")));
        let e = parse(&["https://a.test/", "--dpr", "NaN"]).into_job(no_library);
        assert!(matches!(e, Err(CliError::Usage(m)) if m.contains("pixel ratio")));
        let dir = tempfile::tempdir().unwrap();
        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"themes":[]}}"#,
        );
        let e = parse(&["https://a.test/", "--preset", &preset]).into_job(no_library);
        assert!(matches!(e, Err(CliError::Usage(m)) if m.contains("theme")));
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
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.urls.len(), 1);
        assert_eq!(job.settings.dpr, 4.0);
    }

    #[test]
    fn unreadable_library_is_an_error_only_for_names() {
        let broken = || Err(CliError::Runtime("cannot use the library: broken".into()));
        let e = parse(&["--preset", "Standard"]).into_job(broken);
        assert!(matches!(e, Err(CliError::Runtime(m)) if m.contains("broken")));
        let e = parse(&["--collection", "Site"]).into_job(broken);
        assert!(matches!(e, Err(CliError::Runtime(m)) if m.contains("broken")));
        assert!(parse(&["https://a.test/"]).into_job(broken).is_ok());
    }

    #[test]
    fn preset_file_out_is_honoured_and_defaults_to_shots() {
        let dir = tempfile::tempdir().unwrap();
        let with_out = write(
            dir.path(),
            "with.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"out":"/elsewhere"}}"#,
        );
        let without = write(
            dir.path(),
            "without.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"dpr":2}}"#,
        );
        let job = parse(&["https://a.test/", "--preset", &with_out])
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.out, Path::new("/elsewhere"));
        let job = parse(&["https://a.test/", "--preset", &without])
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.settings.out, Path::new("./shots"));
    }

    #[test]
    fn no_mobile_overrides_the_preset() {
        let dir = tempfile::tempdir().unwrap();
        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"mobile":true}}"#,
        );
        let job = parse(&["https://a.test/", "--preset", &preset, "--no-mobile"])
            .into_job(no_library)
            .unwrap();
        assert!(!job.settings.mobile);
        assert!(Args::try_parse_from(["shotix", "--mobile", "--no-mobile"]).is_err());
    }

    #[test]
    fn subfolder_flags_and_job_name() {
        let dir = tempfile::tempdir().unwrap();
        let job = parse(&["https://a.test/"]).into_job(no_library).unwrap();
        assert!(!job.settings.subfolder);
        assert_eq!(job.name, None);
        let job = parse(&["https://a.test/", "--subfolder"])
            .into_job(no_library)
            .unwrap();
        assert!(job.settings.subfolder);

        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"subfolder":true}}"#,
        );
        let job = parse(&["https://a.test/", "--preset", &preset])
            .into_job(no_library)
            .unwrap();
        assert!(job.settings.subfolder);
        assert_eq!(job.name, None);
        let job = parse(&["https://a.test/", "--preset", &preset, "--no-subfolder"])
            .into_job(no_library)
            .unwrap();
        assert!(!job.settings.subfolder);
        assert!(Args::try_parse_from(["shotix", "--subfolder", "--no-subfolder"]).is_err());

        let lib = library_with(&["https://c.test/x"]);
        let job = parse(&["--collection", "Site"])
            .into_job(|| Ok(&lib))
            .unwrap();
        assert_eq!(job.name.as_deref(), Some("Site"));

        let file = write(
            dir.path(),
            "c.json",
            r#"{"schema":1,"kind":"collection","name":"From file","urls":["https://c.test/"],"settings":{"subfolder":true},"presetName":null}"#,
        );
        let job = parse(&["--collection", &file])
            .into_job(no_library)
            .unwrap();
        assert_eq!(job.name.as_deref(), Some("From file"));
        assert!(job.settings.subfolder);
    }

    #[test]
    fn library_collection_keeps_its_subfolder() {
        let mut lib = library_with(&["https://c.test/x"]);
        lib.collections[0].preset_id = None;
        lib.collections[0].settings = Some(Settings {
            subfolder: true,
            ..Settings::default()
        });
        let job = parse(&["--collection", "Site"])
            .into_job(|| Ok(&lib))
            .unwrap();
        assert!(job.settings.subfolder);
        let job = parse(&["--collection", "Site", "--no-subfolder"])
            .into_job(|| Ok(&lib))
            .unwrap();
        assert!(!job.settings.subfolder);
    }

    #[test]
    fn subfolder_flag_overrides_a_preset_without_it() {
        let dir = tempfile::tempdir().unwrap();
        let preset = write(
            dir.path(),
            "p.json",
            r#"{"schema":1,"kind":"preset","name":"p","settings":{"subfolder":false}}"#,
        );
        let job = parse(&["https://a.test/", "--preset", &preset])
            .into_job(no_library)
            .unwrap();
        assert!(!job.settings.subfolder);
        let job = parse(&["https://a.test/", "--preset", &preset, "--subfolder"])
            .into_job(no_library)
            .unwrap();
        assert!(job.settings.subfolder);
    }

    #[test]
    fn help_says_list_flags_replace_preset_values() {
        use clap::CommandFactory;
        let help = Args::command().render_long_help().to_string();
        for flag in ["--sizes", "--theme", "--hide", "--cookie"] {
            let line = help
                .lines()
                .skip_while(|l| !l.trim_start().starts_with(flag))
                .take(3)
                .collect::<Vec<_>>()
                .join(" ");
            assert!(line.contains("replaces"), "{flag}: {line}");
        }
        assert!(help.contains("--no-mobile"));
        assert!(help.contains("--subfolder"));
        assert!(help.contains("--no-subfolder"));
    }
}
