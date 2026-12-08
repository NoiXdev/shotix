//! The app menu on macOS: Tauri's default menu, with a Quit item of its own
//! that closes the main window, and Show All added. The predefined Quit
//! (`terminate:`) would end the app at once, before the front end saves and
//! runs are cancelled.
//!
//! The menu starts out in English (macOS's own labels; Quit is named after
//! the app). The front end then sends the labels of its catalogues, in the UI
//! language, and the menu is rebuilt with them whenever the language changes.

use serde::Deserialize;
#[cfg(target_os = "macos")]
use tauri::menu::{AboutMetadata, HELP_SUBMENU_ID, PredefinedMenuItem, Submenu, WINDOW_SUBMENU_ID};
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Runtime};

/// The id of the Quit item.
pub const QUIT_ID: &str = "quit";

/// Every label of the app menu, in the UI language; the front end sends them
/// from its catalogues (`menu` in `src/locales/*.ts`).
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MenuLabels {
    pub about: String,
    pub services: String,
    pub hide: String,
    pub hide_others: String,
    pub show_all: String,
    pub quit: String,
    pub file: String,
    pub close_window: String,
    pub edit: String,
    pub undo: String,
    pub redo: String,
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
    pub view: String,
    pub fullscreen: String,
    pub window: String,
    pub minimize: String,
    pub zoom: String,
    pub help: String,
}

/// The app menu with its English default labels (see `menu`).
#[cfg(target_os = "macos")]
pub fn app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    menu(app, None)
}

/// Tauri's default menu (application, File, Edit, View, Window, Help), with
/// Quit (⌘Q) as `QUIT_ID`, which the app handles itself, and Show All in the
/// application menu. Without `labels` the items keep macOS's English labels
/// and Quit is named after the app.
#[cfg(target_os = "macos")]
fn menu<R: Runtime>(app: &AppHandle<R>, labels: Option<&MenuLabels>) -> tauri::Result<Menu<R>> {
    let label = |pick: fn(&MenuLabels) -> &String| labels.map(|l| pick(l).as_str());
    let name = app.package_info().name.clone();
    // As in Tauri's default menu.
    let config = app.config();
    let about = AboutMetadata {
        name: Some(name.clone()),
        version: Some(app.package_info().version.to_string()),
        copyright: config.bundle.copyright.clone(),
        authors: config.bundle.publisher.clone().map(|p| vec![p]),
        ..Default::default()
    };
    let quit = MenuItem::with_id(
        app,
        QUIT_ID,
        label(|l| &l.quit).unwrap_or(&name),
        true,
        Some("CmdOrCtrl+Q"),
    )?;
    let separator = || PredefinedMenuItem::separator(app);
    let app_submenu = Submenu::with_items(
        app,
        &name,
        true,
        &[
            &PredefinedMenuItem::about(app, label(|l| &l.about), Some(about))?,
            &separator()?,
            &PredefinedMenuItem::services(app, label(|l| &l.services))?,
            &separator()?,
            &PredefinedMenuItem::hide(app, label(|l| &l.hide))?,
            &PredefinedMenuItem::hide_others(app, label(|l| &l.hide_others))?,
            &PredefinedMenuItem::show_all(app, label(|l| &l.show_all))?,
            &separator()?,
            &quit,
        ],
    )?;
    let file = Submenu::with_items(
        app,
        label(|l| &l.file).unwrap_or("File"),
        true,
        &[&PredefinedMenuItem::close_window(
            app,
            label(|l| &l.close_window),
        )?],
    )?;
    let edit = Submenu::with_items(
        app,
        label(|l| &l.edit).unwrap_or("Edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, label(|l| &l.undo))?,
            &PredefinedMenuItem::redo(app, label(|l| &l.redo))?,
            &separator()?,
            &PredefinedMenuItem::cut(app, label(|l| &l.cut))?,
            &PredefinedMenuItem::copy(app, label(|l| &l.copy))?,
            &PredefinedMenuItem::paste(app, label(|l| &l.paste))?,
            &PredefinedMenuItem::select_all(app, label(|l| &l.select_all))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        label(|l| &l.view).unwrap_or("View"),
        true,
        &[&PredefinedMenuItem::fullscreen(
            app,
            label(|l| &l.fullscreen),
        )?],
    )?;
    // The ids make macOS treat these as its Window and Help menus.
    let window = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        label(|l| &l.window).unwrap_or("Window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, label(|l| &l.minimize))?,
            &PredefinedMenuItem::maximize(app, label(|l| &l.zoom))?,
            &separator()?,
            &PredefinedMenuItem::close_window(app, label(|l| &l.close_window))?,
        ],
    )?;
    let help = Submenu::with_id_and_items(
        app,
        HELP_SUBMENU_ID,
        label(|l| &l.help).unwrap_or("Help"),
        true,
        &[],
    )?;
    Menu::with_items(app, &[&app_submenu, &file, &edit, &view, &window, &help])
}

/// The Quit item of `menu`, in whichever submenu it is.
pub fn quit_item<R: Runtime>(menu: &Menu<R>) -> Option<MenuItem<R>> {
    menu.items()
        .ok()?
        .iter()
        .filter_map(|item| item.as_submenu())
        .find_map(|submenu| submenu.get(QUIT_ID))
        .and_then(|item| item.as_menuitem().cloned())
}

/// Rebuilds the app menu with `labels`, the UI language's. Without an app
/// menu (only macOS has one) there is nothing to name.
#[tauri::command]
pub async fn set_menu_labels<R: Runtime>(
    app: AppHandle<R>,
    labels: MenuLabels,
) -> Result<(), String> {
    if app.menu().is_none() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        let rebuilt = menu(&app, Some(&labels)).map_err(|e| e.to_string())?;
        app.set_menu(rebuilt).map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = labels;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::MenuLabels;

    /// The labels the front end sends (`src/locales/locales.test.ts` checks
    /// the fixture against the catalogues) are exactly what `MenuLabels`
    /// reads: no key missing, none unknown. Runs on every platform; building
    /// the menu from them is macOS-only (`tests/menu.rs`).
    #[test]
    fn the_front_end_labels_deserialise_in_every_language() {
        let catalogues: BTreeMap<String, MenuLabels> =
            serde_json::from_str(include_str!("../tests/fixtures/menu-labels.json")).unwrap();
        assert_eq!(
            catalogues.keys().collect::<Vec<_>>(),
            ["de", "en", "fr", "pl"]
        );
        assert_eq!(catalogues["de"].quit, "Shotix beenden");
        assert_eq!(catalogues["fr"].about, "À propos de Shotix");
    }
}
