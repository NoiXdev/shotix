//! The app menu on macOS: Tauri's default menu, with a Quit item of its own
//! that closes the main window. The predefined Quit (`terminate:`) would end
//! the app at once, before the front end saves and runs are cancelled.

use serde::Deserialize;
#[cfg(target_os = "macos")]
use tauri::menu::{AboutMetadata, PredefinedMenuItem, Submenu};
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Runtime};

/// The id of the Quit item.
pub const QUIT_ID: &str = "quit";

/// Tauri's default menu with the application submenu rebuilt: the same
/// items, but Quit (⌘Q) is `QUIT_ID`, which the app handles itself. Its
/// label is the app's name until the front end sends the translated one.
#[cfg(target_os = "macos")]
pub fn app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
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
    let quit = MenuItem::with_id(app, QUIT_ID, &name, true, Some("CmdOrCtrl+Q"))?;
    let app_submenu = Submenu::with_items(
        app,
        &name,
        true,
        &[
            &PredefinedMenuItem::about(app, None, Some(about))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    // The first submenu is the application menu on macOS.
    menu.remove_at(0)?;
    menu.insert(&app_submenu, 0)?;
    Ok(menu)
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

/// Menu labels in the UI language; the front end sends them from its catalogues.
#[derive(Deserialize, Debug)]
pub struct MenuLabels {
    pub quit: String,
}

/// Names the menu items in the UI language. Without an app menu (only macOS
/// has one) there is nothing to name.
#[tauri::command]
pub async fn set_menu_labels<R: Runtime>(
    app: AppHandle<R>,
    labels: MenuLabels,
) -> Result<(), String> {
    let Some(quit) = app.menu().as_ref().and_then(quit_item) else {
        return Ok(());
    };
    quit.set_text(labels.quit).map_err(|e| e.to_string())
}
