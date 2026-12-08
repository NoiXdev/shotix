//! The macOS app menu. Runs without libtest (`harness = false`): menus can
//! only be built on the main thread.

#[cfg(target_os = "macos")]
fn main() {
    use shotix_app::menu::{MenuLabels, QUIT_ID, app_menu, quit_item, set_menu_labels};
    use tauri::test::mock_app;

    // Quit is our own item, and the Edit menu (copy, paste, undo in the URL
    // field) stays.
    let app = mock_app();
    let menu = app_menu(app.handle()).unwrap();
    let quit = quit_item(&menu).expect("a quit item");
    assert_eq!(quit.id().as_ref(), QUIT_ID);
    assert_eq!(quit.text().unwrap(), app.package_info().name);
    let edit = menu
        .items()
        .unwrap()
        .into_iter()
        .filter_map(|i| i.as_submenu().cloned())
        .find(|s| s.text().unwrap() == "Edit")
        .expect("the Edit menu");
    assert_eq!(edit.items().unwrap().len(), 7);
    println!("test quit_is_our_own_item_and_the_edit_menu_stays ... ok");

    // The front end names the Quit item in the UI language.
    app.set_menu(menu.clone()).unwrap();
    let labels = MenuLabels {
        quit: "Shotix beenden".into(),
    };
    tauri::async_runtime::block_on(set_menu_labels(app.handle().clone(), labels)).unwrap();
    assert_eq!(quit_item(&menu).unwrap().text().unwrap(), "Shotix beenden");
    println!("test the_front_end_names_the_quit_item ... ok");

    // Without an app menu there is nothing to name.
    let bare = mock_app();
    let labels = MenuLabels {
        quit: "Quit".into(),
    };
    assert!(tauri::async_runtime::block_on(set_menu_labels(bare.handle().clone(), labels)).is_ok());
    println!("test labels_without_a_menu_are_ignored ... ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("the app menu exists on macOS only");
}
