//! Per-run job folder: a safe, time-stamped name and collision-free creation.

use std::io;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;

const MAX_NAME_CHARS: usize = 80;

/// A collection name made safe as a folder name, or `None` if nothing is left.
pub fn safe_name(name: &str) -> Option<String> {
    let unsafe_char = |c: char| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    };
    // A name made of nothing but replaced characters says nothing.
    if name.chars().all(|c| c.is_whitespace() || unsafe_char(c)) {
        return None;
    }
    let replaced: String = name
        .chars()
        .map(|c| if unsafe_char(c) { '-' } else { c })
        .collect();
    let trimmed = replaced.trim().trim_start_matches('.');
    let limited: String = trimmed.chars().take(MAX_NAME_CHARS).collect();
    let limited = limited.trim_end_matches(['.', ' ']);
    (!limited.is_empty()).then(|| limited.to_string())
}

/// `<name> YYYY-MM-DD HH-MM-SS`, or the time alone without a usable name.
pub fn dir_name(name: Option<&str>, at: NaiveDateTime) -> String {
    let time = at.format("%Y-%m-%d %H-%M-%S").to_string();
    match name.and_then(safe_name) {
        Some(name) => format!("{name} {time}"),
        None => time,
    }
}

/// Creates `base/dir_name` (and `base`), appending ` (2)`, ` (3)`, … when the
/// folder exists already. Returns the created folder.
pub async fn create_unique(base: &Path, dir_name: &str) -> io::Result<PathBuf> {
    tokio::fs::create_dir_all(base).await?;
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
            Err(e) => return Err(e),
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
    }

    #[test]
    fn dir_name_formats_time_and_name() {
        assert_eq!(dir_name(Some("Shop"), at()), "Shop 2026-12-09 14-32-05");
        assert_eq!(dir_name(None, at()), "2026-12-09 14-32-05");
        assert_eq!(dir_name(Some("/"), at()), "2026-12-09 14-32-05");
    }

    #[tokio::test]
    async fn create_unique_appends_a_counter() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("out");
        let a = create_unique(&base, "X").await.unwrap();
        let b = create_unique(&base, "X").await.unwrap();
        let c = create_unique(&base, "X").await.unwrap();
        assert_eq!(a, base.join("X"));
        assert_eq!(b, base.join("X (2)"));
        assert_eq!(c, base.join("X (3)"));
        assert!(a.is_dir() && b.is_dir() && c.is_dir());
    }
}
