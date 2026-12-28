use super::*;
use std::fs;

#[test]
fn catalog_wakes_for_nested_install_replace_icons_and_remove_even_if_root_was_missing() {
    let root =
        std::env::temp_dir().join(format!("materialand-live-catalog-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let applications = root.join("share/applications");
    let nested = applications.join("tools");
    let entry = nested.join("draw.desktop");
    let icon = nested.join("art.png");

    let mut event_loop = calloop::EventLoop::<bool>::try_new().unwrap();
    let (ping, source) = calloop::ping::make_ping().unwrap();
    event_loop
        .handle()
        .insert_source(source, |_, _, notified| *notified = true)
        .unwrap();
    let (initial, catalog) = Catalog::start(vec![applications.clone()], Wake(Some(ping))).unwrap();
    let mut next = || {
        let mut notified = false;
        event_loop
            .dispatch(Duration::from_secs(8), &mut notified)
            .unwrap();
        assert!(notified, "catalog update did not wake the loop");
        catalog.updates.try_recv().unwrap()
    };
    assert_eq!(initial, next().apps);
    fs::create_dir_all(&nested).unwrap();
    let desktop = |name| {
        format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec=/bin/true\nIcon={}\n",
            icon.display()
        )
    };
    fs::write(&entry, desktop("Draw")).unwrap();
    let installed = next();
    let app = installed.apps.iter().find(|a| a.name == "Draw").unwrap();
    assert_eq!(app.identity(), "desktop:tools-draw.desktop");
    assert!(installed.icons.get(&app.icon).is_none());
    tiny_skia::Pixmap::new(8, 8)
        .unwrap()
        .save_png(&icon)
        .unwrap();
    let artwork = next();
    assert_eq!(artwork.apps, installed.apps);
    assert!(artwork.icons.get(&app.icon).is_some());
    let tmp = root.join("new");
    fs::write(&tmp, desktop("Sketch")).unwrap();
    fs::rename(tmp, &entry).unwrap();
    let renamed = next();
    assert!(renamed.apps.iter().any(|a| a.name == "Sketch"));
    assert!(!renamed.apps.iter().any(|a| a.name == "Draw"));
    fs::remove_dir_all(&applications).unwrap();
    assert_eq!(next().apps, initial);
    drop(catalog);
    fs::remove_dir_all(root).unwrap();
}
