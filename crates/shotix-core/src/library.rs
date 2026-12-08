//! Library model (presets, collections, working state) with atomic,
//! versioned persistence.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::settings::Settings;

pub const LIBRARY_SCHEMA: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("the last remaining preset cannot be deleted")]
    LastPreset,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub settings: Settings,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub urls: Vec<String>,
    pub settings: Option<Settings>,
    pub preset_id: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Working {
    pub collection_id: Option<String>,
    pub preset_id: Option<String>,
    pub urls: String,
    pub settings: Settings,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum BrowserChoice {
    #[default]
    Builtin,
    Custom {
        path: PathBuf,
    },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub schema: u32,
    pub presets: Vec<Preset>,
    pub collections: Vec<Collection>,
    pub size_chips: Vec<String>,
    pub working: Working,
    pub language: Option<String>,
    pub update_check: bool,
    pub dismissed_update: Option<String>,
    pub browser: BrowserChoice,
}

#[derive(Debug)]
pub enum LoadOutcome {
    Fresh,
    Loaded,
    Recovered {
        moved_to: PathBuf,
    },
    /// The file was written by a newer version; the caller must not save.
    TooNew {
        found: u32,
    },
    /// The file is unreadable and could not be moved aside; the caller must not save.
    RecoveryFailed {
        error: String,
    },
}

impl Library {
    pub fn new_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    pub fn default_for(pictures_dir: &Path) -> Library {
        let settings = Settings::gui_default(pictures_dir);
        Library {
            schema: LIBRARY_SCHEMA,
            presets: vec![Preset {
                id: "standard".into(),
                name: "Standard".into(),
                settings: settings.clone(),
            }],
            collections: vec![],
            size_chips: vec!["1520x949".into(), "390x774".into(), "1920x1080".into()],
            working: Working {
                collection_id: None,
                preset_id: Some("standard".into()),
                urls: String::new(),
                settings,
            },
            language: None,
            update_check: true,
            dismissed_update: None,
            browser: BrowserChoice::Builtin,
        }
    }

    pub fn load(path: &Path, pictures_dir: &Path) -> (Library, LoadOutcome) {
        let default = || Library::default_for(pictures_dir);
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return (default(), LoadOutcome::Fresh);
            }
            Err(_) => return (default(), Self::recover(path)),
        };
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes)
            && let Some(found) = v.get("schema").and_then(|s| s.as_u64())
            && found > u64::from(LIBRARY_SCHEMA)
        {
            let found = u32::try_from(found).unwrap_or(u32::MAX);
            return (default(), LoadOutcome::TooNew { found });
        }
        match serde_json::from_slice::<Library>(&bytes) {
            Ok(lib) => (lib, LoadOutcome::Loaded),
            Err(_) => (default(), Self::recover(path)),
        }
    }

    /// Moves an unreadable library aside to a fresh `.broken-<ts>` name so neither it
    /// nor an earlier backup is ever overwritten.
    fn recover(path: &Path) -> LoadOutcome {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut moved_to = path.with_file_name(format!("{name}.broken-{ts}"));
        let mut n = 2;
        while moved_to.symlink_metadata().is_ok() {
            moved_to = path.with_file_name(format!("{name}.broken-{ts}-{n}"));
            n += 1;
        }
        match std::fs::rename(path, &moved_to) {
            Ok(()) => LoadOutcome::Recovered { moved_to },
            Err(e) => LoadOutcome::RecoveryFailed {
                error: e.to_string(),
            },
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
        tmp_name.push(".tmp");
        let tmp = path.with_file_name(tmp_name);
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    pub fn effective_settings(&self, c: &Collection) -> Settings {
        if let Some(s) = &c.settings {
            return s.clone();
        }
        c.preset_id
            .as_deref()
            .and_then(|id| self.presets.iter().find(|p| p.id == id))
            .unwrap_or(&self.presets[0])
            .settings
            .clone()
    }

    pub fn find_preset_by_name(&self, name: &str) -> Option<&Preset> {
        self.presets.iter().find(|p| p.name == name)
    }

    pub fn find_collection_by_name(&self, name: &str) -> Option<&Collection> {
        self.collections.iter().find(|c| c.name == name)
    }

    pub fn delete_preset(&mut self, id: &str) -> Result<(), LibraryError> {
        if self.presets.len() <= 1 && self.presets.iter().any(|p| p.id == id) {
            return Err(LibraryError::LastPreset);
        }
        let Some(pos) = self.presets.iter().position(|p| p.id == id) else {
            return Ok(());
        };
        let removed = self.presets.remove(pos);
        for c in &mut self.collections {
            if c.preset_id.as_deref() == Some(id) {
                if c.settings.is_none() {
                    c.settings = Some(removed.settings.clone());
                }
                c.preset_id = None;
            }
        }
        if self.working.preset_id.as_deref() == Some(id) {
            self.working.preset_id = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use std::path::Path;

    fn pics() -> &'static Path {
        Path::new("/pics")
    }

    #[test]
    fn load_missing_gives_default() {
        let dir = tempfile::tempdir().unwrap();
        let (lib, outcome) = Library::load(&dir.path().join("library.json"), pics());
        assert!(matches!(outcome, LoadOutcome::Fresh));
        assert_eq!(lib.presets.len(), 1);
        assert_eq!(lib.presets[0].name, "Standard");
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/library.json");
        let mut lib = Library::default_for(pics());
        lib.language = Some("de".into());
        lib.collections.push(Collection {
            id: Library::new_id(),
            name: "c".into(),
            urls: vec!["https://a.test".into()],
            settings: None,
            preset_id: Some("standard".into()),
        });
        lib.save(&path).unwrap();
        let (loaded, outcome) = Library::load(&path, pics());
        assert!(matches!(outcome, LoadOutcome::Loaded));
        assert_eq!(loaded, lib);
    }

    #[test]
    fn corrupt_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        std::fs::write(&path, "{oops").unwrap();
        let (lib, outcome) = Library::load(&path, pics());
        let LoadOutcome::Recovered { moved_to } = outcome else {
            panic!("expected Recovered");
        };
        assert!(moved_to.exists());
        assert!(!path.exists());
        assert_eq!(lib.presets.len(), 1);
    }

    #[test]
    fn repeated_recovery_keeps_distinct_backups() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut backups = vec![];
        for body in ["{one", "{two"] {
            std::fs::write(&path, body).unwrap();
            let (_, outcome) = Library::load(&path, pics());
            let LoadOutcome::Recovered { moved_to } = outcome else {
                panic!("expected Recovered");
            };
            backups.push((moved_to, body));
        }
        assert_ne!(backups[0].0, backups[1].0);
        for (p, body) in &backups {
            assert_eq!(std::fs::read_to_string(p).unwrap(), *body);
        }
    }

    #[cfg(unix)]
    #[test]
    fn failed_move_aside_reports_recovery_failed() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        std::fs::write(&path, "{oops").unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        let (_, outcome) = Library::load(&path, pics());
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(outcome, LoadOutcome::RecoveryFailed { .. }));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{oops");
    }

    #[test]
    fn newer_schema_is_not_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        std::fs::write(&path, r#"{"schema":2}"#).unwrap();
        let (_, outcome) = Library::load(&path, pics());
        assert!(matches!(outcome, LoadOutcome::TooNew { found: 2 }));
        assert!(path.exists());
    }

    #[test]
    fn effective_settings_prefers_own_then_preset() {
        let mut lib = Library::default_for(pics());
        let custom = Settings {
            dpr: 1234.0,
            ..Settings::default()
        };
        lib.presets.push(Preset {
            id: "p2".into(),
            name: "Two".into(),
            settings: custom.clone(),
        });
        let own = Settings {
            dpr: 555.0,
            ..Settings::default()
        };
        let mut c = Collection {
            id: "c".into(),
            name: "c".into(),
            urls: vec![],
            settings: Some(own.clone()),
            preset_id: Some("p2".into()),
        };
        assert_eq!(lib.effective_settings(&c), own);
        c.settings = None;
        assert_eq!(lib.effective_settings(&c), custom);
        c.preset_id = Some("missing".into());
        assert_eq!(lib.effective_settings(&c), lib.presets[0].settings);
    }

    #[test]
    fn deleting_linked_preset_copies_settings_into_collections() {
        let mut lib = Library::default_for(pics());
        let s = Settings {
            dpr: 777.0,
            ..Settings::default()
        };
        lib.presets.push(Preset {
            id: "p2".into(),
            name: "Two".into(),
            settings: s.clone(),
        });
        lib.collections.push(Collection {
            id: "c".into(),
            name: "c".into(),
            urls: vec![],
            settings: None,
            preset_id: Some("p2".into()),
        });
        lib.delete_preset("p2").unwrap();
        assert_eq!(lib.presets.len(), 1);
        assert_eq!(lib.collections[0].settings, Some(s));
        assert_eq!(lib.collections[0].preset_id, None);
    }

    #[test]
    fn last_preset_cannot_be_deleted() {
        let mut lib = Library::default_for(pics());
        assert!(matches!(
            lib.delete_preset("standard"),
            Err(LibraryError::LastPreset)
        ));
        assert_eq!(lib.presets.len(), 1);
    }

    #[test]
    fn save_is_atomic_no_tmp_left() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        Library::default_for(pics()).save(&path).unwrap();
        Library::default_for(pics()).save(&path).unwrap();
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["library.json"]);
    }

    #[test]
    fn find_by_name() {
        let lib = Library::default_for(pics());
        assert!(lib.find_preset_by_name("Standard").is_some());
        assert!(lib.find_collection_by_name("nope").is_none());
    }
}
