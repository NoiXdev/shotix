//! The macOS app menu. Runs without libtest (`harness = false`): menus can
//! only be built on the main thread.

#[cfg(target_os = "macos")]
fn main() {
    use std::collections::BTreeMap;

    use shotix_app::menu::{MenuLabels, QUIT_ID, app_menu, quit_item, set_menu_labels};
    use tauri::menu::{Menu, MenuItemKind};
    use tauri::test::{MockRuntime, mock_app};

    /// Every submenu as `(title, item texts)`, separators as `""`.
    fn texts(menu: &Menu<MockRuntime>) -> Vec<(String, Vec<String>)> {
        menu.items()
            .unwrap()
            .into_iter()
            .filter_map(|item| item.as_submenu().cloned())
            .map(|submenu| {
                let items = submenu
                    .items()
                    .unwrap()
                    .iter()
                    .map(|item| match item {
                        MenuItemKind::MenuItem(i) => i.text().unwrap(),
                        MenuItemKind::Predefined(i) => i.text().unwrap(),
                        other => panic!("unexpected item {:?}", other.id()),
                    })
                    .collect();
                (submenu.text().unwrap(), items)
            })
            .collect()
    }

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

    // The front end sends the labels of its catalogues (the fixture is
    // checked against them in src/locales/locales.test.ts); every item of
    // the rebuilt menu carries them, in each language.
    let catalogues: BTreeMap<String, MenuLabels> =
        serde_json::from_str(include_str!("fixtures/menu-labels.json")).unwrap();
    assert_eq!(
        catalogues.keys().collect::<Vec<_>>(),
        ["de", "en", "fr", "pl"]
    );
    app.set_menu(menu.clone()).unwrap();
    for (lang, l) in &catalogues {
        tauri::async_runtime::block_on(set_menu_labels(app.handle().clone(), l.clone())).unwrap();
        let menu = app.menu().expect("a menu");
        let name = app.package_info().name.clone();
        let expected: Vec<(&str, Vec<&str>)> = vec![
            (
                &name,
                vec![
                    &l.about,
                    "",
                    &l.services,
                    "",
                    &l.hide,
                    &l.hide_others,
                    &l.show_all,
                    "",
                    &l.quit,
                ],
            ),
            (&l.file, vec![&l.close_window]),
            (
                &l.edit,
                vec![
                    &l.undo,
                    &l.redo,
                    "",
                    &l.cut,
                    &l.copy,
                    &l.paste,
                    &l.select_all,
                ],
            ),
            (&l.view, vec![&l.fullscreen]),
            (&l.window, vec![&l.minimize, &l.zoom, "", &l.close_window]),
            (&l.help, vec![]),
        ];
        let expected: Vec<(String, Vec<String>)> = expected
            .into_iter()
            .map(|(title, items)| {
                (
                    title.to_string(),
                    items.into_iter().map(str::to_string).collect(),
                )
            })
            .collect();
        assert_eq!(texts(&menu), expected, "{lang}");
        assert_eq!(quit_item(&menu).unwrap().id().as_ref(), QUIT_ID, "{lang}");
    }
    assert_eq!(
        quit_item(&app.menu().unwrap()).unwrap().text().unwrap(),
        catalogues["pl"].quit
    );
    println!("test the_menu_is_rebuilt_in_each_language ... ok");

    // Without an app menu there is nothing to name.
    let bare = mock_app();
    let labels = catalogues["en"].clone();
    assert!(tauri::async_runtime::block_on(set_menu_labels(bare.handle().clone(), labels)).is_ok());
    assert!(bare.menu().is_none());
    println!("test labels_without_a_menu_are_ignored ... ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("the app menu exists on macOS only");
}
