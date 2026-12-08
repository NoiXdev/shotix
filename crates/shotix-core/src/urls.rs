use std::collections::HashSet;
use std::path::Path;

use url::Url;

use crate::settings::Theme;

#[derive(Debug, thiserror::Error)]
pub enum UrlError {
    #[error("invalid URL `{input}`: {source}")]
    Invalid {
        input: String,
        #[source]
        source: url::ParseError,
    },
    #[error("cannot read URL file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// True when `input` starts with `http://` or `https://`, in any case
/// (like `shoot.mjs`'s `/^https?:\/\//i`).
fn has_http_scheme(input: &str) -> bool {
    let starts = |prefix: &str| {
        input
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    };
    starts("http://") || starts("https://")
}

fn parse(input: &str) -> Result<Url, UrlError> {
    let full = if has_http_scheme(input) {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    Url::parse(&full).map_err(|source| UrlError::Invalid {
        input: input.to_string(),
        source,
    })
}

/// One URL: `http(s)://` is optional, `https://` is assumed. Never reads a
/// file, unlike `collect_urls`.
pub fn parse_url(input: &str) -> Result<Url, UrlError> {
    parse(input.trim())
}

/// The entries of a URL list file: one per line, trimmed, without blank
/// lines and `#` comments; a leading BOM and CRLF line ends are fine.
pub fn url_list_lines(text: &str) -> Vec<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect()
}

/// The URLs of the CLI's inputs: each one a URL, or a text file with one URL
/// per line (see `url_list_lines`).
pub fn collect_urls(inputs: &[String]) -> Result<Vec<Url>, UrlError> {
    let mut urls = Vec::new();
    for input in inputs {
        let input = input.trim();
        if has_http_scheme(input) {
            urls.push(parse(input)?);
        } else if Path::new(input).is_file() {
            let text = std::fs::read_to_string(input).map_err(|source| UrlError::Io {
                path: input.to_string(),
                source,
            })?;
            for line in url_list_lines(&text) {
                urls.push(parse(&line)?);
            }
        } else {
            urls.push(parse(input)?);
        }
    }
    Ok(urls)
}

pub fn slug(url: &Url) -> String {
    let path = url.path().trim_matches('/').to_lowercase();
    let mut out = String::new();
    let mut pending_dash = false;
    for c in path.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(c);
        } else {
            pending_dash = true;
        }
    }
    if out.is_empty() { "home".into() } else { out }
}

/// `<host>[-<port>]_<slug>_<width>_<theme>.png`, as `shoot.mjs` names its
/// files. An IPv6 host (`[::1]`) has its `[`, `]` and `:` replaced by `-`,
/// which Windows does not allow in file names; other hosts never hold them.
pub fn file_name(url: &Url, width: u32, theme: Theme) -> String {
    let mut host = url
        .host_str()
        .unwrap_or("unknown")
        .replace(['[', ']', ':'], "-");
    if let Some(port) = url.port() {
        host.push_str(&format!("-{port}"));
    }
    format!("{}_{}_{}_{}.png", host, slug(url), width, theme.as_str())
}

#[derive(Default)]
pub struct FileNamer {
    used: HashSet<String>,
}

impl FileNamer {
    pub fn name(&mut self, url: &Url, width: u32, theme: Theme) -> String {
        let base = file_name(url, width, theme);
        if self.used.insert(base.clone()) {
            return base;
        }
        let stem = base.trim_end_matches(".png");
        let mut n = 2;
        loop {
            let candidate = format!("{stem}-{n}.png");
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
            n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_matches_shoot_mjs() {
        let u = Url::parse("https://www.example.com/").unwrap();
        assert_eq!(
            file_name(&u, 1520, Theme::Light),
            "www.example.com_home_1520_light.png"
        );
        let u = Url::parse("https://a.test/Über/Team%20A/?q=1").unwrap();
        assert_eq!(
            file_name(&u, 390, Theme::Dark),
            "a.test_c3-9cber-team-20a_390_dark.png"
        );
    }

    #[test]
    fn file_name_keeps_non_default_port() {
        let u = Url::parse("http://localhost:8080/x").unwrap();
        assert_eq!(
            file_name(&u, 390, Theme::Light),
            "localhost-8080_x_390_light.png"
        );
        let u = Url::parse("https://a.test:443/").unwrap();
        assert_eq!(
            file_name(&u, 390, Theme::Light),
            "a.test_home_390_light.png"
        );
    }

    #[test]
    fn ipv6_hosts_make_portable_file_names() {
        // `[`, `]` and `:` are not allowed in Windows file names.
        let u = Url::parse("http://[::1]:8080/").unwrap();
        assert_eq!(
            file_name(&u, 390, Theme::Light),
            "---1--8080_home_390_light.png"
        );
        let u = Url::parse("https://[2001:db8::1]/a").unwrap();
        assert_eq!(
            file_name(&u, 1520, Theme::Dark),
            "-2001-db8--1-_a_1520_dark.png"
        );
    }

    #[test]
    fn file_names_deduplicate_within_run() {
        let mut n = FileNamer::default();
        let a = n.name(
            &Url::parse("https://x.test/a/b").unwrap(),
            390,
            Theme::Light,
        );
        let b = n.name(
            &Url::parse("https://x.test/a-b").unwrap(),
            390,
            Theme::Light,
        );
        let c = n.name(
            &Url::parse("https://x.test/a_b").unwrap(),
            390,
            Theme::Light,
        );
        assert_eq!(a, "x.test_a-b_390_light.png");
        assert_eq!(b, "x.test_a-b_390_light-2.png");
        assert_eq!(c, "x.test_a-b_390_light-3.png");
    }

    #[test]
    fn url_file_handles_crlf_and_bom() {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            f.path(),
            "\u{feff}https://a.test/\r\n# c\r\n\r\n  b.test/x  \r\n",
        )
        .unwrap();
        let urls = collect_urls(&[f.path().to_string_lossy().into()]).unwrap();
        assert_eq!(
            urls.iter().map(|u| u.as_str()).collect::<Vec<_>>(),
            ["https://a.test/", "https://b.test/x"]
        );
    }

    #[test]
    fn scheme_prefix_is_case_insensitive() {
        let urls = collect_urls(&["HTTPS://A.test/x".into(), "Http://b.test/".into()]).unwrap();
        assert_eq!(
            urls.iter().map(|u| u.as_str()).collect::<Vec<_>>(),
            ["https://a.test/x", "http://b.test/"]
        );
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), "HTTP://c.test/\n").unwrap();
        let urls = collect_urls(&[f.path().to_string_lossy().into()]).unwrap();
        assert_eq!(urls[0].as_str(), "http://c.test/");
    }

    #[test]
    fn bare_host_gets_https() {
        let urls = collect_urls(&["example.com/x".into()]).unwrap();
        assert_eq!(urls[0].as_str(), "https://example.com/x");
    }

    #[test]
    fn url_list_lines_skip_comments_and_blank_lines() {
        assert_eq!(
            url_list_lines("\u{feff}https://a.test/\r\n# staging\r\n\r\n  b.test/x  \r\n\t#x\n"),
            ["https://a.test/", "b.test/x"]
        );
        assert!(url_list_lines("").is_empty());
        assert!(url_list_lines("# only a comment\n").is_empty());
    }

    #[test]
    fn parse_url_never_reads_a_file() {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), "https://from-the-file.test/\n").unwrap();
        let path = f.path().to_string_lossy().into_owned();
        // A path is taken for a URL, as any other text without a scheme.
        let url = parse_url(&path).unwrap();
        assert!(!url.as_str().contains("from-the-file"), "{url}");
        assert_eq!(
            parse_url(" HTTP://b.test/ ").unwrap().as_str(),
            "http://b.test/"
        );
        assert!(matches!(
            parse_url("exa mple.test"),
            Err(UrlError::Invalid { .. })
        ));
    }
}
