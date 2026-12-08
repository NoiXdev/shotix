//! `*.shotix.json` exchange files for sharing collections and presets.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize, Serializer};

use crate::library::{Collection, Library, Preset};
use crate::settings::Settings;

pub const EXCHANGE_SCHEMA: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum ExchangeError {
    #[error("could not read the file: {0}")]
    Io(#[from] io::Error),
    #[error("not a valid shotix file: {0}")]
    Invalid(#[from] serde_json::Error),
    #[error("the file uses schema {found}, which is newer than this version supports")]
    TooNew { found: u32 },
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImportError {
    #[error("the chosen option does not apply to this kind of conflict")]
    InvalidChoice,
    #[error("the item to replace no longer exists")]
    TargetMissing,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum ExchangeBody {
    Collection {
        name: String,
        urls: Vec<String>,
        #[serde(serialize_with = "without_out")]
        settings: Settings,
        preset_name: Option<String>,
    },
    Preset {
        name: String,
        #[serde(serialize_with = "without_out")]
        settings: Settings,
    },
}

/// The output folder is machine-specific, like the browser path, so exchange
/// files never carry it. A file that has one is still read (the CLI honours it).
fn without_out<S: Serializer>(settings: &Settings, serializer: S) -> Result<S::Ok, S::Error> {
    let mut value = serde_json::to_value(settings).map_err(serde::ser::Error::custom)?;
    if let Some(fields) = value.as_object_mut() {
        fields.remove("out");
    }
    value.serialize(serializer)
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ExchangeFile {
    pub schema: u32,
    #[serde(flatten)]
    pub body: ExchangeBody,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Conflict {
    None,
    /// A collection file names a preset that already exists.
    PresetNameExists {
        preset_id: String,
    },
    /// A collection file's name is already taken by a collection. When the
    /// preset it names exists too, `preset_id` is that preset: the import
    /// may then link it (see `apply_import_linking`).
    CollectionNameExists {
        collection_id: String,
        preset_id: Option<String>,
    },
    /// A preset file's name is already taken by a preset.
    PresetFileNameExists {
        preset_id: String,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportChoice {
    LinkToExistingPreset,
    KeepOwnSettings,
    Replace,
    KeepBoth,
}

pub fn export_collection(lib: &Library, id: &str) -> Option<ExchangeFile> {
    let c = lib.collections.iter().find(|c| c.id == id)?;
    let preset_name = c
        .preset_id
        .as_deref()
        .and_then(|pid| lib.presets.iter().find(|p| p.id == pid))
        .map(|p| p.name.clone());
    Some(ExchangeFile {
        schema: EXCHANGE_SCHEMA,
        body: ExchangeBody::Collection {
            name: c.name.clone(),
            urls: c.urls.clone(),
            settings: lib.effective_settings(c),
            preset_name,
        },
    })
}

pub fn export_preset(lib: &Library, id: &str) -> Option<ExchangeFile> {
    let p = lib.presets.iter().find(|p| p.id == id)?;
    Some(ExchangeFile {
        schema: EXCHANGE_SCHEMA,
        body: ExchangeBody::Preset {
            name: p.name.clone(),
            settings: p.settings.clone(),
        },
    })
}

pub fn read_exchange(path: &Path) -> Result<ExchangeFile, ExchangeError> {
    let bytes = std::fs::read(path)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes)
        && let Some(found) = v.get("schema").and_then(|s| s.as_u64())
        && found > u64::from(EXCHANGE_SCHEMA)
    {
        let found = u32::try_from(found).unwrap_or(u32::MAX);
        return Err(ExchangeError::TooNew { found });
    }
    Ok(serde_json::from_slice(bytes)?)
}

pub fn write_exchange(path: &Path, f: &ExchangeFile) -> io::Result<()> {
    let mut json = serde_json::to_vec_pretty(f).map_err(io::Error::other)?;
    json.push(b'\n');
    std::fs::write(path, json)
}

/// Reports what an import would collide with. A collection name clash comes
/// first because it is the destructive one; it also carries a preset name
/// clash, if there is one.
pub fn check_import(lib: &Library, f: &ExchangeFile) -> Conflict {
    match &f.body {
        ExchangeBody::Collection {
            name, preset_name, ..
        } => {
            let preset_id = preset_name
                .as_deref()
                .and_then(|n| lib.find_preset_by_name(n))
                .map(|p| p.id.clone());
            match (lib.find_collection_by_name(name), preset_id) {
                (Some(c), preset_id) => Conflict::CollectionNameExists {
                    collection_id: c.id.clone(),
                    preset_id,
                },
                (None, Some(preset_id)) => Conflict::PresetNameExists { preset_id },
                (None, None) => Conflict::None,
            }
        }
        ExchangeBody::Preset { name, .. } => match lib.find_preset_by_name(name) {
            Some(p) => Conflict::PresetFileNameExists {
                preset_id: p.id.clone(),
            },
            None => Conflict::None,
        },
    }
}

fn unique_name<'a>(base: &str, existing: impl Iterator<Item = &'a str> + Clone) -> String {
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|candidate| !existing.clone().any(|e| e == candidate))
        .expect("unbounded range")
}

/// Applies an import and returns the id of the new or replaced item. Without a
/// conflict the item is added as-is and `choice` is ignored. With a conflict,
/// the choice must fit the conflict kind, otherwise nothing changes and an
/// error is returned.
///
/// The imported settings always get `default_out` as their output folder; an
/// `out` in the file is ignored because it belongs to another machine.
pub fn apply_import(
    lib: &mut Library,
    f: ExchangeFile,
    choice: ImportChoice,
    default_out: &Path,
) -> Result<String, ImportError> {
    apply_import_linking(lib, f, choice, false, default_out)
}

/// `apply_import`, also answering the second question of a collection name
/// clash whose preset name exists too: with `link`, the collection (replaced
/// or kept as well) links that preset instead of keeping its own settings.
/// `link` fits no other conflict: it is then an `InvalidChoice`.
pub fn apply_import_linking(
    lib: &mut Library,
    mut f: ExchangeFile,
    choice: ImportChoice,
    link: bool,
    default_out: &Path,
) -> Result<String, ImportError> {
    use ImportChoice::*;
    match &mut f.body {
        ExchangeBody::Collection { settings, .. } | ExchangeBody::Preset { settings, .. } => {
            settings.out = default_out.to_path_buf();
        }
    }
    let conflict = check_import(lib, &f);
    let linkable = matches!(
        conflict,
        Conflict::CollectionNameExists {
            preset_id: Some(_),
            ..
        }
    );
    if link && !linkable {
        return Err(ImportError::InvalidChoice);
    }
    match (f.body, conflict, choice) {
        (
            ExchangeBody::Collection {
                name,
                urls,
                settings,
                ..
            },
            conflict,
            choice,
        ) => {
            let (name, id, link) = match (conflict, choice) {
                (Conflict::None, _) | (Conflict::PresetNameExists { .. }, KeepOwnSettings) => {
                    (name, Library::new_id(), None)
                }
                (Conflict::PresetNameExists { preset_id }, LinkToExistingPreset) => {
                    (name, Library::new_id(), Some(preset_id))
                }
                (
                    Conflict::CollectionNameExists {
                        collection_id,
                        preset_id,
                    },
                    Replace,
                ) => {
                    let c = lib
                        .collections
                        .iter_mut()
                        .find(|c| c.id == collection_id)
                        .ok_or(ImportError::TargetMissing)?;
                    c.urls = urls;
                    (c.settings, c.preset_id) = match preset_id.filter(|_| link) {
                        Some(pid) => (None, Some(pid)),
                        None => (Some(settings), None),
                    };
                    return Ok(collection_id);
                }
                (Conflict::CollectionNameExists { preset_id, .. }, KeepBoth) => {
                    let name = unique_name(&name, lib.collections.iter().map(|c| c.name.as_str()));
                    (name, Library::new_id(), preset_id.filter(|_| link))
                }
                _ => return Err(ImportError::InvalidChoice),
            };
            let (settings, preset_id) = match link {
                Some(pid) => (None, Some(pid)),
                None => (Some(settings), None),
            };
            lib.collections.push(Collection {
                id: id.clone(),
                name,
                urls,
                settings,
                preset_id,
            });
            Ok(id)
        }
        (ExchangeBody::Preset { name, settings }, conflict, choice) => match (conflict, choice) {
            (Conflict::None, _) => Ok(push_preset(lib, name, settings)),
            (Conflict::PresetFileNameExists { preset_id }, Replace) => {
                let p = lib
                    .presets
                    .iter_mut()
                    .find(|p| p.id == preset_id)
                    .ok_or(ImportError::TargetMissing)?;
                p.settings = settings;
                Ok(preset_id)
            }
            (Conflict::PresetFileNameExists { .. }, KeepBoth) => {
                let name = unique_name(&name, lib.presets.iter().map(|p| p.name.as_str()));
                Ok(push_preset(lib, name, settings))
            }
            _ => Err(ImportError::InvalidChoice),
        },
    }
}

fn push_preset(lib: &mut Library, name: String, settings: Settings) -> String {
    let id = Library::new_id();
    lib.presets.push(Preset {
        id: id.clone(),
        name,
        settings,
    });
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Collection, Library, Preset};
    use crate::settings::Settings;
    use std::path::Path;

    fn lib() -> Library {
        Library::default_for(Path::new("/pics"))
    }

    fn s(dpr: f64) -> Settings {
        Settings {
            dpr,
            ..Settings::default()
        }
    }

    /// The importer's output folder, passed to every import.
    fn here() -> &'static Path {
        Path::new("/importer/Shotix")
    }

    /// `s(dpr)` as stored by an import: with the importer's output folder.
    fn imported(dpr: f64) -> Settings {
        Settings {
            out: here().to_path_buf(),
            ..s(dpr)
        }
    }

    fn preset_file(name: &str, dpr: f64) -> ExchangeFile {
        ExchangeFile {
            schema: 1,
            body: ExchangeBody::Preset {
                name: name.into(),
                settings: s(dpr),
            },
        }
    }

    fn collection_file(name: &str, preset_name: Option<&str>) -> ExchangeFile {
        ExchangeFile {
            schema: 1,
            body: ExchangeBody::Collection {
                name: name.into(),
                urls: vec!["https://a.test".into()],
                settings: s(9.0),
                preset_name: preset_name.map(Into::into),
            },
        }
    }

    #[test]
    fn collection_export_is_self_contained() {
        let mut l = lib();
        l.presets.push(Preset {
            id: "p2".into(),
            name: "Two".into(),
            settings: s(2.0),
        });
        l.collections.push(Collection {
            id: "c".into(),
            name: "c".into(),
            urls: vec!["https://a.test".into()],
            settings: None,
            preset_id: Some("p2".into()),
        });
        let f = export_collection(&l, "c").unwrap();
        assert_eq!(f.schema, 1);
        let ExchangeBody::Collection {
            settings,
            preset_name,
            urls,
            ..
        } = f.body
        else {
            panic!("expected collection");
        };
        assert_eq!(settings, s(2.0));
        assert_eq!(preset_name.as_deref(), Some("Two"));
        assert_eq!(urls, vec!["https://a.test"]);
        assert!(export_collection(&l, "nope").is_none());
    }

    #[test]
    fn preset_round_trip_through_file() {
        let mut l = lib();
        l.presets[0].settings = s(3.0);
        let f = export_preset(&l, "standard").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.shotix.json");
        write_exchange(&path, &f).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.ends_with('\n'));
        assert!(text.contains("\"kind\": \"preset\""));
        assert_eq!(read_exchange(&path).unwrap(), f);
    }

    #[test]
    fn exports_never_carry_the_output_folder() {
        let mut l = lib();
        let own = Settings {
            out: "/Users/someone/Pictures/Shotix".into(),
            ..s(2.0)
        };
        l.presets[0].settings = own.clone();
        l.collections.push(Collection {
            id: "c".into(),
            name: "c".into(),
            urls: vec![],
            settings: Some(own),
            preset_id: None,
        });
        for f in [
            export_preset(&l, "standard").unwrap(),
            export_collection(&l, "c").unwrap(),
        ] {
            let v = serde_json::to_value(&f).unwrap();
            assert_eq!(v["settings"]["dpr"], 2.0);
            assert!(v["settings"].get("out").is_none(), "{v}");
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("x.shotix.json");
            write_exchange(&path, &f).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(!text.contains("\"out\""), "{text}");
            assert!(!text.contains("someone"), "{text}");
        }
    }

    #[test]
    fn import_always_uses_the_callers_output_folder() {
        let elsewhere = Settings {
            out: "/exporter/Pictures/Shotix".into(),
            ..s(6.0)
        };
        let mut l = lib();
        let f = ExchangeFile {
            schema: 1,
            body: ExchangeBody::Preset {
                name: "P".into(),
                settings: elsewhere.clone(),
            },
        };
        let id = apply_import(&mut l, f.clone(), ImportChoice::KeepBoth, here()).unwrap();
        let p = |l: &Library, id: &str| l.presets.iter().find(|p| p.id == id).unwrap().clone();
        assert_eq!(p(&l, &id).settings, imported(6.0));
        let id = apply_import(&mut l, f, ImportChoice::Replace, here()).unwrap();
        assert_eq!(p(&l, &id).settings, imported(6.0));

        let f = ExchangeFile {
            schema: 1,
            body: ExchangeBody::Collection {
                name: "C".into(),
                urls: vec![],
                settings: elsewhere,
                preset_name: None,
            },
        };
        let id = apply_import(&mut l, f.clone(), ImportChoice::KeepOwnSettings, here()).unwrap();
        let c = |l: &Library, id: &str| l.collections.iter().find(|c| c.id == id).unwrap().clone();
        assert_eq!(c(&l, &id).settings, Some(imported(6.0)));
        let id = apply_import(&mut l, f, ImportChoice::Replace, here()).unwrap();
        assert_eq!(c(&l, &id).settings, Some(imported(6.0)));
    }

    #[test]
    fn example_file_parses_as_preset() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/example.shotix.json");
        let f = read_exchange(&path).unwrap();
        let ExchangeBody::Preset { name, settings } = f.body else {
            panic!("expected preset");
        };
        assert_eq!(name, "Example sites");
        assert_eq!(settings.cookies[0].name, "intro_seen");
        assert!(settings.mobile);
    }

    #[test]
    fn import_conflicts_detected() {
        let mut l = lib();
        l.collections.push(Collection {
            id: "c1".into(),
            name: "Shop".into(),
            urls: vec![],
            settings: None,
            preset_id: None,
        });
        assert_eq!(
            check_import(&l, &collection_file("New", None)),
            Conflict::None
        );
        assert_eq!(
            check_import(&l, &collection_file("New", Some("Missing"))),
            Conflict::None
        );
        assert_eq!(
            check_import(&l, &collection_file("New", Some("Standard"))),
            Conflict::PresetNameExists {
                preset_id: "standard".into()
            }
        );
        assert_eq!(
            check_import(&l, &collection_file("Shop", None)),
            Conflict::CollectionNameExists {
                collection_id: "c1".into(),
                preset_id: None,
            }
        );
        assert_eq!(
            check_import(&l, &collection_file("Shop", Some("Missing"))),
            Conflict::CollectionNameExists {
                collection_id: "c1".into(),
                preset_id: None,
            }
        );
        // Both names exist: both clashes are reported.
        assert_eq!(
            check_import(&l, &collection_file("Shop", Some("Standard"))),
            Conflict::CollectionNameExists {
                collection_id: "c1".into(),
                preset_id: Some("standard".into()),
            }
        );
        assert_eq!(
            check_import(&l, &preset_file("Standard", 1.0)),
            Conflict::PresetFileNameExists {
                preset_id: "standard".into()
            }
        );
        assert_eq!(check_import(&l, &preset_file("Fresh", 1.0)), Conflict::None);
    }

    #[test]
    fn import_without_conflict_keeps_own_settings() {
        let mut l = lib();
        let id = apply_import(
            &mut l,
            collection_file("New", None),
            ImportChoice::KeepOwnSettings,
            here(),
        )
        .unwrap();
        let c = l.collections.iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.settings, Some(imported(9.0)));
        assert_eq!(c.preset_id, None);
        let pid = apply_import(
            &mut l,
            preset_file("Fresh", 4.0),
            ImportChoice::Replace,
            here(),
        )
        .unwrap();
        assert_eq!(
            l.presets.iter().find(|p| p.id == pid).unwrap().settings,
            imported(4.0)
        );
    }

    #[test]
    fn import_link_to_existing_preset_drops_own_settings() {
        let mut l = lib();
        let id = apply_import(
            &mut l,
            collection_file("New", Some("Standard")),
            ImportChoice::LinkToExistingPreset,
            here(),
        )
        .unwrap();
        let c = l.collections.iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.settings, None);
        assert_eq!(c.preset_id.as_deref(), Some("standard"));
    }

    #[test]
    fn import_keep_own_settings_with_preset_name_clash() {
        let mut l = lib();
        let id = apply_import(
            &mut l,
            collection_file("New", Some("Standard")),
            ImportChoice::KeepOwnSettings,
            here(),
        )
        .unwrap();
        let c = l.collections.iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.settings, Some(imported(9.0)));
        assert_eq!(c.preset_id, None);
    }

    #[test]
    fn import_keep_both_renames() {
        let mut l = lib();
        apply_import(
            &mut l,
            collection_file("Shop", None),
            ImportChoice::KeepOwnSettings,
            here(),
        )
        .unwrap();
        let second = apply_import(
            &mut l,
            collection_file("Shop", None),
            ImportChoice::KeepBoth,
            here(),
        )
        .unwrap();
        let third = apply_import(
            &mut l,
            collection_file("Shop", None),
            ImportChoice::KeepBoth,
            here(),
        )
        .unwrap();
        let name = |id: &str| {
            l.collections
                .iter()
                .find(|c| c.id == id)
                .unwrap()
                .name
                .clone()
        };
        assert_eq!(name(&second), "Shop (2)");
        assert_eq!(name(&third), "Shop (3)");
        assert_eq!(l.collections.len(), 3);

        let p = apply_import(
            &mut l,
            preset_file("Standard", 5.0),
            ImportChoice::KeepBoth,
            here(),
        )
        .unwrap();
        assert_eq!(
            l.presets.iter().find(|x| x.id == p).unwrap().name,
            "Standard (2)"
        );
        assert_eq!(
            l.presets[0].settings,
            Settings::gui_default(Path::new("/pics"))
        );
    }

    #[test]
    fn import_replace_overwrites_in_place() {
        let mut l = lib();
        let first = apply_import(
            &mut l,
            collection_file("Shop", None),
            ImportChoice::KeepOwnSettings,
            here(),
        )
        .unwrap();
        let mut f = collection_file("Shop", None);
        if let ExchangeBody::Collection { urls, .. } = &mut f.body {
            *urls = vec!["https://b.test".into()];
        }
        let replaced = apply_import(&mut l, f, ImportChoice::Replace, here()).unwrap();
        assert_eq!(replaced, first);
        assert_eq!(l.collections.len(), 1);
        assert_eq!(l.collections[0].urls, vec!["https://b.test"]);

        let pid = apply_import(
            &mut l,
            preset_file("Standard", 7.0),
            ImportChoice::Replace,
            here(),
        )
        .unwrap();
        assert_eq!(pid, "standard");
        assert_eq!(l.presets.len(), 1);
        assert_eq!(l.presets[0].settings, imported(7.0));
    }

    /// A library with the collection "Shop" (own settings) and the preset "Standard".
    fn lib_with_shop() -> Library {
        let mut l = lib();
        l.collections.push(Collection {
            id: "c1".into(),
            name: "Shop".into(),
            urls: vec![],
            settings: Some(s(1.0)),
            preset_id: None,
        });
        l
    }

    #[test]
    fn a_name_clash_can_still_link_the_existing_preset() {
        let file = || collection_file("Shop", Some("Standard"));
        let find = |l: &Library, id: &str| l.collections.iter().find(|c| c.id == id).cloned();

        let mut l = lib_with_shop();
        let id = apply_import_linking(&mut l, file(), ImportChoice::Replace, true, here()).unwrap();
        assert_eq!(id, "c1");
        let c = find(&l, "c1").unwrap();
        assert_eq!(c.urls, vec!["https://a.test"]);
        assert_eq!(
            (c.settings, c.preset_id.as_deref()),
            (None, Some("standard"))
        );

        let mut l = lib_with_shop();
        let id =
            apply_import_linking(&mut l, file(), ImportChoice::KeepBoth, true, here()).unwrap();
        let c = find(&l, &id).unwrap();
        assert_eq!(c.name, "Shop (2)");
        assert_eq!(
            (c.settings, c.preset_id.as_deref()),
            (None, Some("standard"))
        );
        assert_eq!(find(&l, "c1").unwrap().settings, Some(s(1.0)), "untouched");

        // Without the link, the collection keeps its own settings, as before.
        let mut l = lib_with_shop();
        let id =
            apply_import_linking(&mut l, file(), ImportChoice::Replace, false, here()).unwrap();
        let c = find(&l, &id).unwrap();
        assert_eq!((c.settings, c.preset_id), (Some(imported(9.0)), None));
        let mut l = lib_with_shop();
        let id = apply_import(&mut l, file(), ImportChoice::KeepBoth, here()).unwrap();
        let c = find(&l, &id).unwrap();
        assert_eq!((c.settings, c.preset_id), (Some(imported(9.0)), None));
    }

    #[test]
    fn a_link_needs_a_preset_name_clash_alongside_the_name_clash() {
        let mut l = lib_with_shop();
        let before = l.clone();
        for (file, choice) in [
            // No preset of that name: nothing to link.
            (
                collection_file("Shop", Some("Missing")),
                ImportChoice::Replace,
            ),
            (collection_file("Shop", None), ImportChoice::KeepBoth),
            // A preset clash alone is answered by the choice itself.
            (
                collection_file("New", Some("Standard")),
                ImportChoice::KeepOwnSettings,
            ),
            (collection_file("New", None), ImportChoice::KeepBoth),
            (preset_file("Standard", 1.0), ImportChoice::Replace),
        ] {
            assert_eq!(
                apply_import_linking(&mut l, file, choice, true, here()),
                Err(ImportError::InvalidChoice)
            );
        }
        assert_eq!(l, before, "nothing changed");
    }

    #[test]
    fn mismatched_choice_is_an_error_not_a_panic() {
        let mut l = lib();
        // PresetNameExists conflict only accepts Link/KeepOwn.
        assert!(
            apply_import(
                &mut l,
                collection_file("New", Some("Standard")),
                ImportChoice::Replace,
                here()
            )
            .is_err()
        );
        assert!(
            apply_import(
                &mut l,
                collection_file("New", Some("Standard")),
                ImportChoice::KeepBoth,
                here()
            )
            .is_err()
        );
        // Name clashes only accept Replace/KeepBoth.
        assert!(
            apply_import(
                &mut l,
                preset_file("Standard", 1.0),
                ImportChoice::KeepOwnSettings,
                here()
            )
            .is_err()
        );
        assert!(
            apply_import(
                &mut l,
                preset_file("Standard", 1.0),
                ImportChoice::LinkToExistingPreset,
                here()
            )
            .is_err()
        );
        assert_eq!(l.presets.len(), 1);
        assert!(l.collections.is_empty());
    }

    #[test]
    fn newer_schema_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        std::fs::write(
            &path,
            r#"{"schema":2,"kind":"preset","name":"n","settings":{}}"#,
        )
        .unwrap();
        assert!(matches!(
            read_exchange(&path),
            Err(ExchangeError::TooNew { found: 2 })
        ));
    }

    #[test]
    fn conflict_and_choice_json_shapes() {
        let json = |c: Conflict| serde_json::to_value(c).unwrap();
        assert_eq!(json(Conflict::None), serde_json::json!({"kind": "none"}));
        assert_eq!(
            json(Conflict::PresetNameExists {
                preset_id: "p".into()
            }),
            serde_json::json!({"kind": "preset-name-exists", "presetId": "p"})
        );
        assert_eq!(
            json(Conflict::CollectionNameExists {
                collection_id: "c".into(),
                preset_id: None,
            }),
            serde_json::json!({"kind": "collection-name-exists", "collectionId": "c", "presetId": null})
        );
        assert_eq!(
            json(Conflict::CollectionNameExists {
                collection_id: "c".into(),
                preset_id: Some("p".into()),
            }),
            serde_json::json!({"kind": "collection-name-exists", "collectionId": "c", "presetId": "p"})
        );
        assert_eq!(
            json(Conflict::PresetFileNameExists {
                preset_id: "p".into()
            }),
            serde_json::json!({"kind": "preset-file-name-exists", "presetId": "p"})
        );
        for (text, choice) in [
            (
                "link-to-existing-preset",
                ImportChoice::LinkToExistingPreset,
            ),
            ("keep-own-settings", ImportChoice::KeepOwnSettings),
            ("replace", ImportChoice::Replace),
            ("keep-both", ImportChoice::KeepBoth),
        ] {
            let parsed: ImportChoice = serde_json::from_value(serde_json::json!(text)).unwrap();
            assert_eq!(parsed, choice);
        }
    }
}
