//! Per-run job folder: a safe, time-stamped name and collision-free creation.

use std::io;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;

const MAX_NAME_CHARS: usize = 80;

/// Names Windows reserves for devices, whatever follows their first dot.
const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A collection name made safe as a folder name, or `None` if nothing is left:
/// characters file systems reject become `-`, leading dots and spaces and
/// trailing ones go, at most 80 characters stay, and a Windows device name
/// gets a leading `_`.
pub fn safe_name(name: &str) -> Option<String> {
    let unsafe_char = |c: char| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    };
    // A name made of nothing but replaced characters says nothing.
    if name.chars().all(|c| c.is_whitespace() || unsafe_char(c)) {
        return None;
    }
    let dot_or_space = |c: char| c == '.' || c.is_whitespace();
    let limit = |s: &str| -> String {
        let limited: String = s.chars().take(MAX_NAME_CHARS).collect();
        limited.trim_end_matches(dot_or_space).to_string()
    };
    let replaced: String = name
        .chars()
        .map(|c| if unsafe_char(c) { '-' } else { c })
        .collect();
    let mut safe = limit(replaced.trim_start_matches(dot_or_space));
    let stem = safe.split('.').next().unwrap_or_default().trim();
    if RESERVED_NAMES.iter().any(|r| stem.eq_ignore_ascii_case(r)) {
        safe = limit(&format!("_{safe}"));
    }
    (!safe.is_empty()).then_some(safe)
}

/// `<name> YYYY-MM-DD HH-MM-SS`, or the time alone without a usable name.
pub fn dir_name(name: Option<&str>, at: NaiveDateTime) -> String {
    let time = at.format("%Y-%m-%d %H-%M-%S").to_string();
    match name.and_then(safe_name) {
        Some(name) => format!("{name} {time}"),
        None => time,
    }
}

/// Creates `base/dir_name` in the existing folder `base`, appending ` (2)`,
/// ` (3)`, … when the folder exists already. Returns the created folder, or
/// the folder it could not create and why.
pub async fn create_unique(base: &Path, dir_name: &str) -> Result<PathBuf, (PathBuf, io::Error)> {
    let mut n = 1u32;
    loop {
        let candidate = if n == 1 {
            base.join(dir_name)
        } else {
            base.join(format!("{dir_name} ({n})"))
        };
        match tokio::fs::create_dir(&candidate).await {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err((candidate, e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 9)
            .unwrap()
            .and_hms_opt(14, 32, 5)
            .unwrap()
    }

    #[test]
    fn safe_name_cleans_names() {
        assert_eq!(safe_name("Kunde/Shop").as_deref(), Some("Kunde-Shop"));
        assert_eq!(safe_name("  a:b  ").as_deref(), Some("a-b"));
        assert_eq!(safe_name(".."), None);
        assert_eq!(safe_name("  "), None);
        assert_eq!(safe_name("x. ").as_deref(), Some("x"));
        assert_eq!(safe_name(&"é".repeat(100)).unwrap().chars().count(), 80);
        assert_eq!(safe_name(&"😀".repeat(100)).unwrap().chars().count(), 80);
        assert_eq!(safe_name("a/../b").as_deref(), Some("a-..-b"));
        assert_eq!(safe_name("a\tb*?\"<>|\\c").as_deref(), Some("a-b-------c"));
    }

    #[test]
    fn safe_name_strips_leading_dots_and_spaces_together() {
        assert_eq!(safe_name(". Shop").as_deref(), Some("Shop"));
        assert_eq!(safe_name(" . .Shop").as_deref(), Some("Shop"));
        assert_eq!(safe_name("Shop . .").as_deref(), Some("Shop"));
    }

    #[test]
    fn safe_name_prefixes_reserved_device_names() {
        for name in [
            "CON", "con", "Prn", "aux", "NUL", "COM1", "com9", "LPT1", "lpt9",
        ] {
            assert_eq!(safe_name(name), Some(format!("_{name}")), "{name}");
        }
        assert_eq!(safe_name("nul.txt").as_deref(), Some("_nul.txt"));
        assert_eq!(safe_name("CON .x").as_deref(), Some("_CON .x"));
        for name in ["CONSOLE", "COM0", "COM10", "LPT", "Shop.CON", "AUX-1"] {
            assert_eq!(safe_name(name).as_deref(), Some(name), "{name}");
        }
        // The prefix keeps the name within the limit.
        let long = format!("con.{}", "x".repeat(100));
        let safe = safe_name(&long).unwrap();
        assert!(safe.starts_with("_con."), "{safe}");
        assert_eq!(safe.chars().count(), 80);
    }

    #[test]
    fn dir_name_formats_time_and_name() {
        assert_eq!(dir_name(Some("Shop"), at()), "Shop 2026-12-09 14-32-05");
        assert_eq!(dir_name(None, at()), "2026-12-09 14-32-05");
        assert_eq!(dir_name(Some("/"), at()), "2026-12-09 14-32-05");
        assert_eq!(dir_name(Some(".."), at()), "2026-12-09 14-32-05");
    }

    #[tokio::test]
    async fn create_unique_appends_a_counter() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("out");
        std::fs::create_dir(&base).unwrap();
        let a = create_unique(&base, "X").await.unwrap();
        let b = create_unique(&base, "X").await.unwrap();
        let c = create_unique(&base, "X").await.unwrap();
        assert_eq!(a, base.join("X"));
        assert_eq!(b, base.join("X (2)"));
        assert_eq!(c, base.join("X (3)"));
        assert!(a.is_dir() && b.is_dir() && c.is_dir());
    }

    #[tokio::test]
    async fn create_unique_names_the_folder_it_could_not_create() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("missing");
        let (path, e) = create_unique(&base, "X").await.unwrap_err();
        assert_eq!(path, base.join("X"));
        assert_eq!(e.kind(), io::ErrorKind::NotFound);
    }
}
