//! Locations of the config and data directories.

use std::path::PathBuf;

const APP_DIR: &str = "dev.noix.shotix";

fn config_dir_with(home: Option<&str>) -> PathBuf {
    match home {
        Some(h) => PathBuf::from(h).join("config"),
        None => dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(APP_DIR),
    }
}

fn data_dir_with(home: Option<&str>) -> PathBuf {
    match home {
        Some(h) => PathBuf::from(h).join("data"),
        None => dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(APP_DIR),
    }
}

fn home_override() -> Option<String> {
    std::env::var("SHOTIX_HOME").ok().filter(|s| !s.is_empty())
}

pub fn config_dir() -> PathBuf {
    config_dir_with(home_override().as_deref())
}

pub fn data_dir() -> PathBuf {
    data_dir_with(home_override().as_deref())
}

pub fn library_path() -> PathBuf {
    config_dir().join("library.json")
}

pub fn browser_root() -> PathBuf {
    data_dir().join("browser")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shotix_home_overrides_both_dirs() {
        assert_eq!(config_dir_with(Some("/x")), PathBuf::from("/x/config"));
        assert_eq!(data_dir_with(Some("/x")), PathBuf::from("/x/data"));
    }

    #[test]
    fn defaults_use_app_identity_dir() {
        assert!(config_dir_with(None).ends_with(APP_DIR));
        assert!(data_dir_with(None).ends_with(APP_DIR));
    }
}
