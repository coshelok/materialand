use super::*;
fn app(index: usize) -> AppEntry {
    AppEntry {
        name: format!("App {index}"),
        exec: "/bin/true".into(),
        icon: "apps".into(),
        terminal: false,
        actions: Default::default(),
        search_terms: Default::default(),
        desktop_id: None,
        desktop_file: Some(format!("/applications/app-{index}.desktop").into()),
    }
}
fn center(r: RectF) -> Point<f64, Logical> {
    (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into()
}
#[test]
fn sparse_positions_and_missing_apps_survive_restart_without_compaction() {
    let dir = std::env::temp_dir().join(format!("materialand-workspace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("home-apps");
    std::fs::write(
        &path,
        "desktop:app-0.desktop\ndesktop:missing.desktop\ndesktop:app-1.desktop\n",
    )
    .unwrap();
    let mut s = Shell::new((0..6).map(app).collect(), ThemeSpec::default());
    s.load_home_at(path.clone()).unwrap();
    let layout = home_layout(1920.0, 1080.0);
    let far = layout.per_page - 1;
    s.place_home_app(app(0), far).unwrap();
    let position = s.home_tile_rect(1920.0, 1080.0, 0);
    s.toggle_home_app(app(1)).unwrap();
    let mut restarted = Shell::new((0..6).map(app).collect(), ThemeSpec::default());
    restarted.load_home_at(path.clone()).unwrap();
    assert_eq!(restarted.home.apps.len(), 1);
    assert_eq!(position, restarted.home_tile_rect(1920.0, 1080.0, 0));
    assert_eq!(
        restarted.home_drop_index(1920.0, 1080.0, center(position)),
        Some(far)
    );
    assert!(restarted.home.workspace.contains("desktop:missing.desktop"));
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        "desktop:app-0.desktop\ndesktop:missing.desktop\ndesktop:app-1.desktop\n"
    );
    assert!(dir.join("workspace.json").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn full_hd_workspace_fits_three_rows_and_preserves_saved_cells() {
    let layout = home_layout(1920.0, 1080.0);
    assert_eq!((layout.columns, layout.rows), (8, 3));
    let mut shell = Shell::new(vec![], ThemeSpec::default());
    shell.set_reduce_motion(true);
    for i in 0..32 {
        shell.toggle_home_app(app(i)).unwrap();
    }
    assert_eq!(shell.home_pages(1920.0, 1080.0), 2);
    for i in 0..24 {
        let tile = shell.home_tile_rect(1920.0, 1080.0, i);
        assert!(tile.y >= layout.grid.y && tile.bottom() <= layout.grid.bottom());
        assert_eq!(
            shell.home_hit(1920.0, 1080.0, center(tile)),
            Some(HomeHit::App(i))
        );
    }
}
#[test]
fn occupied_drop_swaps_only_two_apps_and_failed_write_changes_nothing() {
    let mut s = Shell::new(vec![], ThemeSpec::default());
    for i in 0..3 {
        s.toggle_home_app(app(i)).unwrap();
    }
    let old = s.home_reorder_snapshot(1920.0, 1080.0);
    let target = s
        .home_drop_index(1920.0, 1080.0, center(old[&app(1).identity()]))
        .unwrap();
    s.place_home_app(app(0), target).unwrap();
    assert_eq!(s.home_tile_rect(1920.0, 1080.0, 0), old[&app(1).identity()]);
    assert_eq!(s.home_tile_rect(1920.0, 1080.0, 1), old[&app(0).identity()]);
    assert_eq!(s.home_tile_rect(1920.0, 1080.0, 2), old[&app(2).identity()]);
    let saved = s.home_reorder_snapshot(1920.0, 1080.0);
    s.home.workspace.set_path("/dev/null/workspace.json".into());
    assert!(s.place_home_app(app(2), target).is_err());
    assert!(s.toggle_home_app(app(3)).is_err());
    assert_eq!(s.home_reorder_snapshot(1920.0, 1080.0), saved);
    assert!(!s.is_on_home(&app(3)));
}
#[test]
fn bounded_grid_keeps_shortcuts_reachable_after_output_resize() {
    let mut s = Shell::new(vec![], ThemeSpec::default());
    s.set_reduce_motion(true);
    for i in 0..95 {
        s.toggle_home_app(app(i)).unwrap();
    }
    for (w, h) in [
        (320.0, 640.0),
        (640.0, 480.0),
        (1920.0, 1080.0),
        (1920.0, 1080.0),
    ] {
        let layout = home_layout(w, h);
        assert!(layout.grid.w <= config::design().home.max_width + 0.01);
        assert!((layout.grid.x + layout.grid.w / 2.0 - w / 2.0).abs() < 0.01);
        if layout.glance.h > 0.0 {
            assert_eq!(s.home_hit(w, h, center(layout.glance)), None);
            assert_eq!(s.home_drop_index(w, h, center(layout.glance)), None);
        }
        let cells = s.home.cells(layout);
        let unique: std::collections::HashSet<_> = cells.values().collect();
        assert_eq!(unique.len(), cells.len());
        for i in 0..s.home.apps.len() {
            let cell = cells[&s.home.apps[i].identity()];
            s.turn_home_page(w, h, cell.page as i32 - s.home.page as i32);
            let rect = s.home_tile_rect(w, h, i);
            assert!(rect.x >= layout.grid.x - 0.01 && rect.right() <= layout.grid.right() + 0.01);
            assert!(rect.y >= layout.grid.y - 0.01 && rect.bottom() <= layout.grid.bottom() + 0.01);
            assert_eq!(s.home_hit(w, h, center(rect)), Some(HomeHit::App(i)));
        }
    }
}
#[test]
fn dragging_can_create_a_page_and_empty_pages_clamp_after_cancel() {
    let mut s = Shell::new(vec![], ThemeSpec::default());
    s.set_reduce_motion(true);
    s.toggle_home_app(app(0)).unwrap();
    s.dragged_identity = Some(app(0).identity());
    s.turn_home_page(1920.0, 1080.0, 1);
    assert_eq!(s.home.page, 1);
    s.clamp_home_page(1920.0, 1080.0);
    assert_eq!(s.home.page, 1);
    let layout = home_layout(1920.0, 1080.0);
    s.place_home_app(app(0), layout.per_page + layout.columns + 3)
        .unwrap();
    s.dragged_identity = None;
    s.clamp_home_page(1920.0, 1080.0);
    assert_eq!(s.home.page, 1);
    assert_eq!(s.home_pages(1920.0, 1080.0), 2);
    s.dragged_identity = Some(app(0).identity());
    s.turn_home_page(1920.0, 1080.0, 1);
    assert_eq!(s.home.page, 2);
    s.dragged_identity = None;
    s.clamp_home_page(1920.0, 1080.0);
    assert_eq!(s.home.page, 1);
}
#[test]
fn former_clock_cells_accept_shortcuts_without_reserving_space() {
    let mut s = Shell::new(vec![], ThemeSpec::default());
    s.toggle_home_app(app(0)).unwrap();
    s.place_home_app(app(0), 0).unwrap();
    let r = s.home_tile_rect(1920.0, 1080.0, 0);
    assert_eq!(s.home_drop_index(1920.0, 1080.0, center(r)), Some(0));
    assert_eq!(s.home_hit(1920.0, 1080.0, center(r)), Some(HomeHit::App(0)));
}

#[test]
fn drawer_choreography_reuses_home_rasters_and_reverses_with_progress() {
    let mut shell = Shell::new(vec![], ThemeSpec::default());
    shell.toggle_home_app(app(0)).unwrap();
    let mut fonts = Fonts::load().unwrap();
    let theme = ThemeSpec::default().light();
    let rest = shell.render_home(&theme, &mut fonts, 1920.0, 1080.0);
    let original = rest.pieces[0].0.loc;
    let cache = shell
        .home
        .cache
        .as_ref()
        .unwrap()
        .surface
        .pixmap
        .data()
        .as_ptr();
    let mut held = None;
    for progress in [0.25, 0.6, 0.25, 1.0, 0.0] {
        shell.drag_launcher(progress);
        let frame = shell.render_home(&theme, &mut fonts, 1920.0, 1080.0);
        assert_eq!(
            cache,
            shell
                .home
                .cache
                .as_ref()
                .unwrap()
                .surface
                .pixmap
                .data()
                .as_ptr()
        );
        for (_, alpha) in &frame.pieces {
            assert!((*alpha - (1.0 - crate::motion::smooth_opacity(progress))).abs() < 0.0001);
        }
        let pose = (frame.pieces[0].0.loc, frame.pieces[0].0.size);
        if progress == 0.25 {
            if let Some(before) = held {
                assert_eq!(pose, before);
            }
            held = Some(pose);
        }
        if progress == 0.0 {
            assert_eq!(pose.0, original);
        }
    }
}

#[test]
fn android_home_drawer_motion_full_hd() {
    if !config::android_test() {
        return;
    }
    let (w, h) = (1920., 1080.);
    let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
    shell.sync_home_context(w, h, true, false);
    let layout = home_layout(w, h);
    let middle = layout.columns / 2;
    for (index, slot) in [0, middle, layout.per_page - layout.columns + middle]
        .into_iter()
        .enumerate()
    {
        shell.place_home_app(app(index), slot).unwrap();
    }
    let theme = shell.spec.dark();
    let mut fonts = Fonts::load().unwrap();
    let mut frame = |s: &mut Shell, progress| {
        s.drag_launcher(progress);
        s.render_home(&theme, &mut fonts, w, h)
            .pieces
            .into_iter()
            .map(|(layer, alpha)| (layer.loc, layer.size, alpha))
            .collect::<Vec<_>>()
    };
    let rest = frame(&mut shell, 0.);
    let tile = |s: &Shell| {
        s.app_tiles[&app(1).identity()][0]
            .surface
            .pixmap
            .data()
            .as_ptr()
    };
    let cached = tile(&shell);
    let held = frame(&mut shell, 0.30);
    // The bottom row leads, the center of the next row follows, then
    // the outer icon and finally the timer card.
    assert!(held[3].2 < held[2].2 && held[2].2 < held[1].2 && held[1].2 < held[4].2);
    assert!(held[3].1.unwrap().w < held[2].1.unwrap().w);
    assert!(frame(&mut shell, 0.55)[2].2 < held[2].2);
    assert_eq!(frame(&mut shell, 0.30), held);
    assert_eq!(tile(&shell), cached);
    assert!(frame(&mut shell, 1.).is_empty());
    assert_eq!(frame(&mut shell, 0.), rest);
    shell.set_reduce_motion(true);
    for (layer, native) in frame(&mut shell, 0.30).iter().zip(&rest) {
        assert_eq!((layer.0, layer.1), (native.0, native.1));
    }
}

#[test]
fn wide_home_search_shares_the_taskbar_row_and_input_follows_retargeting() {
    let items: Vec<_> = std::iter::once(DockItem::Launcher)
        .chain((0..12).map(|i| DockItem::Launch(app(i))))
        .collect();
    for (w, h) in [(900.0, 650.0), (1920.0, 1080.0), (1920.0, 1080.0)] {
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        shell.sync_home_context(w, h, true, false);
        shell.sync_dock(w, &items);
        let layout = home_layout(w, h);
        let dock = shell.dock_rect(w, h, items.len());
        assert!(layout.search.right() + 24.0 <= dock.x);
        assert!((center(layout.search).y - center(dock).y).abs() < 0.01);
        assert!(dock.right() <= w && layout.search.x >= 0.0);
        assert!(layout.grid.bottom() <= layout.search.y);
        assert_eq!(
            shell.home_hit(w, h, center(layout.search)),
            Some(HomeHit::Search)
        );
        for i in 0..items.len() {
            let icon = shell.dock_item_rect(w, h, items.len(), i);
            assert_eq!(shell.dock_hit(w, h, items.len(), center(icon)), Some(i));
        }
        // App mode starts from the same pose and hides Home's old hit targets.
        shell.sync_home_context(w, h, false, false);
        shell.sync_dock(w, &items);
        assert_eq!(shell.dock_rect(w, h, items.len()), dock);
        assert_eq!(shell.home_hit(w, h, center(layout.search)), None);
        shell.tick(0.05);
        let moving = shell.dock_rect(w, h, items.len());
        assert!(moving.x < dock.x);
        shell.sync_home_context(w, h, true, false);
        shell.sync_dock(w, &items);
        assert_eq!(shell.dock_rect(w, h, items.len()), moving);
        shell.set_reduce_motion(true);
        assert_eq!(shell.dock_rect(w, h, items.len()), dock);
        assert_eq!(shell.home_visibility.value(), 1.0);
        // A short/portrait output gets a centered taskbar below search.
        shell.set_reduce_motion(false);
        shell.reflow_dock(640.0, 480.0, true, false, &items);
        let dock = shell.dock_rect(640.0, 480.0, items.len());
        assert!((center(dock).x - 320.0).abs() < 0.01);
        assert!(home_layout(640.0, 480.0).search.bottom() < dock.y);
    }
}

#[test]
fn recents_keeps_home_ready_under_its_own_crossfade() {
    let mut shell = Shell::new(vec![], ThemeSpec::default());
    shell.sync_home_context(1920.0, 1080.0, true, false);
    shell.sync_home_context(1920.0, 1080.0, true, true);
    for _ in 0..100 {
        shell.tick(1.0 / 60.0);
    }
    assert!(!shell.home_active && !shell.home_taskbar);
    assert_eq!(shell.home_visibility.value(), 1.0);
    assert!((shell.taskbar_surface.value() - 1.0).abs() < 0.001);
    shell.sync_home_context(1920.0, 1080.0, true, false);
    assert_eq!(
        shell.home_visibility.value(),
        1.0,
        "no blank frame after recents closes"
    );
    assert!(shell.home_active && shell.home_taskbar);
}

#[test]
fn smart_dock_calendar_and_taskbar_targets_follow_the_painted_geometry() {
    // A child process owns the live design. Parallel tablet tests keep theirs.
    const FIXTURE: &str = "MATERIALAND_SMART_DOCK_TEST";
    if std::env::var_os(FIXTURE).is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(std::thread::current().name().unwrap())
            .env(FIXTURE, "1")
            .status()
            .unwrap();
        assert!(result.success());
        return;
    }
    let mut shell = Shell::new(vec![], ThemeSpec::default());
    config::install_design(config::Design::smart_dock_fixture());
    shell.home.date_width = 154.0;
    for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let layout = home_layout(w, h);
        let (cx, cy, r) = layout.clock_geometry();
        let hit = |x: f32, y: f32| {
            shell.home_hit(
                w,
                h,
                (f64::from(layout.area.x + x), f64::from(layout.area.y + y)).into(),
            )
        };
        assert!(layout.clock_visible());
        assert_eq!(hit(cx, cy), Some(HomeHit::Calendar));
        assert_eq!(hit(0.0, cy), None);
        assert_eq!(hit(cx - r, cy - r), None);
        let a = std::f32::consts::PI / 12.0;
        assert_eq!(hit(cx + r * 0.98 * a.cos(), cy + r * 0.98 * a.sin()), None);
        assert_eq!(
            hit(cx + r * 0.9 * a.cos(), cy + r * 0.9 * a.sin()),
            Some(HomeHit::Calendar)
        );
        assert_eq!(hit(32.0, 38.0), Some(HomeHit::Calendar));
        assert_eq!(hit(180.0, 38.0), None);
        assert_eq!(top_inset(), 0.0);
        let bar = h - bottom_inset();
        for panel in [
            launcher_card(w, h),
            quick_settings_rect(w, h),
            calendar_rect(w, h),
        ] {
            assert!(
                panel.x >= 0.0 && panel.y >= 0.0 && panel.right() <= w && panel.bottom() <= bar
            );
        }
        let (x, y) = tray_origin(w, h);
        for action in [StatusAction::Clock, StatusAction::Wifi, StatusAction::Shade] {
            let local = center(statusbar_button(tray_width(w), action));
            assert_eq!(
                system_area_hit(w, h, (local.x + x, local.y + y).into()),
                Some(action)
            );
        }
    }
}

#[test]
fn android_only_suggests_shortcuts_for_a_new_workspace() {
    if !config::android_test() {
        return;
    }
    let path =
        std::env::temp_dir().join(format!("materialand-android-home-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let legacy = path.join("home-apps");
    let ws = path.join("workspace.json");
    let apps = crate::shell::previews::tablet_preview_apps();
    let mut shell = Shell::new_pending_icons(apps, ThemeSpec::default());
    shell.load_home_at(legacy.clone()).unwrap();
    let defaults = shell.home.apps.clone();
    assert!(!defaults.is_empty());
    assert!(!ws.exists());
    shell.set_reduce_motion(true);
    for (w, h) in [
        (1920., 1080.),
        (1280., 720.),
        (800., 600.),
        (1024., 768.),
        (640., 480.),
        (1920., 1080.),
    ] {
        let layout = home_layout(w, h);
        let cells = shell.home.cells(layout);
        for (i, app) in defaults.iter().enumerate() {
            shell.turn_home_page(w, h, -100);
            let page = cells[&app.identity()].page;
            if w == 1920. {
                assert_eq!(page, 0);
            }
            shell.turn_home_page(w, h, page as i32);
            let rect = shell.home_tile_rect(w, h, i);
            let p = ((rect.x + rect.w / 2.) as f64, (rect.y + rect.h / 2.) as f64).into();
            assert!(layout.grid.contains(p));
            assert_eq!(shell.home_hit(w, h, p), Some(HomeHit::App(i)));
        }
        let p = (
            (layout.search.x + layout.search.w / 2.) as f64,
            (layout.search.y + layout.search.h / 2.) as f64,
        )
            .into();
        assert_eq!(shell.home_hit(w, h, p), Some(HomeHit::Search));
        let items: Vec<_> = std::iter::once(DockItem::Launcher)
            .chain(defaults.iter().cloned().map(DockItem::Launch))
            .collect();
        shell.reflow_dock(w, h, true, false, &items);
        let dock = shell.dock_rect(w, h, items.len());
        let search = shell.home_search_rect(w, h);
        assert_eq!(shell.home_hit(w, h, center(search)), Some(HomeHit::Search));
        if w >= 1080. {
            assert_eq!(center(dock).y, center(search).y);
            assert!(search.right() + 24. <= dock.x);
            assert!(layout.previous.bottom() <= dock.y);
        } else {
            assert!(layout.search.bottom() <= h - bottom_inset());
        }
        for i in 0..items.len() {
            let icon = shell.dock_item_rect(w, h, items.len(), i);
            assert_eq!(shell.dock_hit(w, h, items.len(), center(icon)), Some(i));
            assert_ne!(shell.home_hit(w, h, center(icon)), Some(HomeHit::Search));
        }
    }
    for app in defaults {
        shell.toggle_home_app(app).unwrap();
    }
    let saved = std::fs::read_to_string(&ws).unwrap();
    shell.load_home_at(legacy.clone()).unwrap();
    shell.replace_apps(shell.apps.clone(), shell.terminal_app.clone());
    assert!(shell.home.apps.is_empty());
    assert_eq!(std::fs::read_to_string(&ws).unwrap(), saved);
    std::fs::remove_file(ws).unwrap();
    std::fs::write(&legacy, "").unwrap();
    shell.load_home_at(legacy).unwrap();
    assert!(shell.home.apps.is_empty());
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn android_widget_layers_full_hd() {
    if !config::android_test() {
        return;
    }
    use crate::system::media::{Command, Player};
    let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
    let mut fonts = Fonts::load().unwrap();
    let (w, h) = (1920., 1080.);
    let theme = shell.spec.dark();
    shell.sync_home_context(w, h, true, false);
    assert!(shell.home_player_visible(w, h));
    assert_eq!(shell.home_hit(w, h, (1160., 231.).into()), None);
    shell.player = Some(Player {
        title: "One".into(),
        enabled: [false, true, true],
        ..Default::default()
    });
    shell.invalidate_media();
    assert_eq!(
        shell.home_hit(w, h, (1160., 231.).into()),
        None,
        "not yet visible"
    );
    for _ in 0..90 {
        shell.tick(1. / 60.);
    }
    assert_eq!(shell.home_hit(w, h, (1044., 231.).into()), None);
    let hit = |s: &Shell| s.home_hit(w, h, (1160., 231.).into());
    let play = hit(&shell);
    assert_eq!(
        play,
        Some(HomeHit::Player(Command::PlayPause, shell.media_revision))
    );
    let now = std::time::Instant::now();
    shell.home.timer.apply(FocusAction::Toggle, now);
    shell.render_home(&theme, &mut fonts, w, h);
    let pixels = |cache: &LayerCache| cache.as_ref().unwrap().surface.pixmap.data().as_ptr();
    let home = pixels(&shell.home.cache);
    let music = pixels(&shell.home.music_cache);
    let timer = pixels(&shell.home.timer_cache);
    shell
        .home
        .timer
        .tick(now + std::time::Duration::from_secs(2));
    shell.render_home(&theme, &mut fonts, w, h);
    assert_eq!(home, pixels(&shell.home.cache));
    assert_eq!(music, pixels(&shell.home.music_cache));
    assert_ne!(timer, pixels(&shell.home.timer_cache));
    let s = &shell.home.timer_cache.as_ref().unwrap().surface;
    assert_eq!((s.width(), s.pixmap.height()), (392, 200));
    shell.player.as_mut().unwrap().owner = "replacement".into();
    shell.invalidate_media();
    assert_ne!(
        hit(&shell),
        play,
        "never send a release to a replacement player"
    );
    shell.launcher_open = true;
    assert!(!shell.home_player_visible(w, h));
}

#[test]
fn android_home_custom_layout_and_drop_overlay_share_geometry() {
    if !config::android_test() {
        return;
    }
    let mut d = (*config::design()).clone();
    d.home.clock_side = "right".into();
    d.home.show_search = false;
    d.home.timer_first = true;
    config::install_design(d);
    let mut s = Shell::new_pending_icons((0..4).map(app).collect(), ThemeSpec::default());
    let mut fonts = Fonts::load().unwrap();
    let (w, h) = (1920., 1080.);
    s.sync_home_context(w, h, true, false);
    let layout = home_layout(w, h);
    assert_eq!(layout.search.h, 0.);
    assert!(!s.home_taskbar);
    s.place_home_app(app(0), 0).unwrap();
    s.place_home_app(app(1), 1).unwrap();
    let t = s.spec.dark();
    s.render_home(&t, &mut fonts, w, h);
    let glance = (
        f64::from(layout.area.x + layout.clock_offset() + 30.),
        f64::from(layout.area.y + 62.),
    )
        .into();
    assert_eq!(s.home_hit(w, h, glance), Some(HomeHit::Calendar));
    assert_ne!(
        s.home_hit(w, h, (f64::from(layout.area.x + 30.), glance.y).into()),
        Some(HomeHit::Calendar)
    );
    let before = s.home_reorder_snapshot(w, h);
    assert!(s.place_home_app(app(1), layout.per_page * 4097).is_err());
    assert_eq!(before, s.home_reorder_snapshot(w, h));
    s.dragged_identity = Some(app(0).identity());
    s.home.remove_target = true;
    let mut hover = |slot| {
        s.home.drop_hint = Some(slot);
        s.render_home(&t, &mut fonts, w, h);
        let pixels = |layer: &LayerCache| layer.as_ref().unwrap().surface.pixmap.data().as_ptr();
        (pixels(&s.home.cache), pixels(&s.home.drop_cache))
    };
    let empty = hover(2);
    assert_eq!(hover(3), empty);
    let swap = hover(1);
    assert_eq!(empty.0, swap.0);
    assert_ne!(empty.1, swap.1);
}

#[test]
fn released_shortcut_stays_above_the_displaced_icon_for_paint_and_hits() {
    let (w, h) = (1920., 1080.);
    let mut shell = Shell::new(vec![], ThemeSpec::default());
    for i in 0..3 {
        shell.toggle_home_app(app(i)).unwrap();
    }
    for (drag, other) in [(0, 1), (2, 1)] {
        let target = shell.home_tile_rect(w, h, other);
        let source = shell.home_tile_rect(w, h, drag);
        let mut before = shell.home_reorder_snapshot(w, h);
        let id = app(drag).identity();
        shell.dragged_identity = Some(id.clone());
        assert_eq!(shell.home_hit(w, h, center(source)), None);
        before.insert(id, target);
        let slot = shell.home_drop_index(w, h, center(target)).unwrap();
        shell.place_home_app(app(drag), slot).unwrap();
        shell.animate_home_reorder(w, h, before);
        assert!(shell.dragged_identity.is_none());
        for dt in [0., 1. / 144., 1. / 60.] {
            shell.tick(dt);
            assert_eq!(shell.home_icon_order().next_back(), Some(drag));
            assert_eq!(
                shell.home_hit(w, h, center(target)),
                Some(HomeHit::App(drag))
            );
        }
        // Re-grabbing the top icon exposes the moving neighbour.
        shell.dragged_identity = Some(app(drag).identity());
        assert_eq!(
            shell.home_hit(w, h, center(target)),
            Some(HomeHit::App(other))
        );
        shell.dragged_identity = None;
        if drag == 0 {
            shell.tick(1.);
        } else {
            shell.set_reduce_motion(true);
        }
        assert!(shell.home.released.is_none());
        assert!(shell.home.icon_motion.is_empty());
        assert_eq!(
            shell.home_hit(w, h, center(source)),
            Some(HomeHit::App(other))
        );
    }
}

#[test]
fn android_dock_insertion_preserves_neighbour_edges_and_picking() {
    if !config::android_test() {
        return;
    }
    let (w, h) = (1920., 1080.);
    for hz in [60., 144., 240.] {
        let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
        shell.sync_home_context(w, h, true, false);
        let items: Vec<_> = std::iter::once(DockItem::Launcher)
            .chain((0..8).map(|i| DockItem::Launch(app(i))))
            .collect();
        shell.sync_dock(w, &items[..6]);
        for (len, seconds) in [(7, 0.045), (6, 0.02), (9, 0.5), (5, 0.1), (6, 0.5)] {
            shell.sync_dock(w, &items[..len]);
            for _ in 0..((seconds * hz) as usize) {
                shell.tick(1. / hz);
                let mut right = 0.;
                for i in 0..len {
                    let rect = shell.dock_item_rect(w, h, len, i);
                    assert!(
                        rect.x >= right - 0.01,
                        "overlap at {hz}Hz, {len} items, slot {i}: {} vs {right}",
                        rect.x
                    );
                    if rect.w > 8. {
                        assert_eq!(shell.dock_hit(w, h, len, center(rect)), Some(i));
                    }
                    right = rect.right();
                }
            }
        }
        shell.sync_dock(w, &items);
        shell.tick(1. / hz);
        shell.set_reduce_motion(true);
        assert!(!shell.dock_animating());
        for i in 0..items.len() {
            let rect = shell.dock_item_rect(w, h, items.len(), i);
            assert_eq!(shell.dock_hit(w, h, items.len(), center(rect)), Some(i));
        }
    }
}

#[test]
fn android_widget_order_only_changes_when_both_cards_fit() {
    if !config::android_test() {
        return;
    }
    let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
    shell.sync_home_context(1280., 1080., true, false);
    for side in ["left", "right"] {
        for first in [false, true] {
            let mut d = (*config::design()).clone();
            d.home.clock_side = side.into();
            d.home.timer_first = first;
            d.home.show_clock = true;
            d.home.show_date = true;
            config::install_design(d.clone());
            assert!(shell.home_timer_visible(1280., 1080.));
            assert!(!shell.home_player_visible(1280., 1080.));
            d.home.show_clock = false;
            d.home.show_date = false;
            config::install_design(d);
            assert!(shell.home_timer_visible(1280., 1080.));
            assert!(shell.home_player_visible(1280., 1080.));
            let l = home_layout(1280., 1080.);
            let x = (1280. - 392. - 360. - 20.) / 2. + if first { 0. } else { 380. };
            let click = |dx: f64| (x + dx, f64::from(l.glance.y) + 147.).into();
            let hit = Some(HomeHit::Focus(FocusAction::Toggle));
            assert_eq!(shell.home_hit(1280., 1080., click(248.)), hit);
            shell.set_reduce_motion(true);
            shell.press_begin(PressKey::Timer, (248., 147.), 60., 0.75);
            assert_ne!(shell.home_hit(1280., 1080., click(295.)), hit);
            assert_eq!(shell.home_hit(1280., 1080., click(235.)), hit);
            shell.cancel_presses();
        }
    }
}

#[test]
fn android_glance_and_cells_move_together_through_display_margins() {
    if !config::android_test() {
        return;
    }
    let (w, h) = (1920., 1080.);
    let mut s = Shell::new_pending_icons(vec![], ThemeSpec::default());
    let mut fonts = Fonts::load().unwrap();
    let t = s.spec.dark();
    let l = home_layout(w, h);
    s.sync_home_context(w, h, true, false);
    s.place_home_app(app(0), 0).unwrap();
    s.place_home_app(app(1), l.per_page).unwrap();
    let first = s.render_home(&t, &mut fonts, w, h);
    // Look up the clock by its geometry. The fixed search field and the
    // notification dots have their own layers, independent of page motion.
    let clock_location = |frame: &OverlayFrame| {
        frame
            .pieces
            .iter()
            .find(|(piece, _)| piece.loc.y == f64::from(l.glance.y))
            .expect("clock on the first page")
            .0
            .loc
    };
    let at = clock_location(&first);
    let search = first.pieces.last().unwrap().0.loc;
    let field = s.home_search_rect(w, h);
    assert!(field.contains((search.x + 40., search.y + 32.).into()));
    let fixed = first.pieces.first().unwrap().0.loc;
    let tile = center(s.home_tile_rect(w, h, 0));
    let image = |cache: &LayerCache| cache.as_ref().unwrap().surface.pixmap.data().as_ptr();
    let footer = image(&s.home.cache);
    let clock = image(&s.home.glance);
    assert!(s.home.cache.as_ref().unwrap().surface.pixmap.height() < 240);
    let dx = 180.;
    s.drag_home_page(dx / l.page_pitch(config::design().home.page_gap));
    let progress = s.render_home(&t, &mut fonts, w, h);
    let moved = clock_location(&progress);
    assert_eq!(progress.pieces.last().unwrap().0.loc, search);
    assert!((moved.x - at.x + dx as f64).abs() < 0.1);
    assert_eq!(progress.pieces.first().unwrap().0.loc, fixed);
    assert_eq!(
        s.home_hit(w, h, (tile.x - dx as f64, tile.y).into()),
        Some(HomeHit::App(0))
    );
    assert_eq!(
        s.home_hit(w, h, (moved.x + 60., moved.y + 52.).into()),
        Some(HomeHit::Calendar)
    );
    assert_eq!(image(&s.home.glance), clock);
    s.drag_home_page(1.);
    s.render_home(&t, &mut fonts, w, h);
    assert_eq!(s.home_hit(w, h, (at.x + 60., at.y + 52.).into()), None);
    assert!(!s.home_timer_visible(w, h));
    assert!(!s.home_player_visible(w, h));
    s.drag_home_page(0.);
    s.clock = "08:47".into();
    s.render_home(&t, &mut fonts, w, h);
    assert_eq!(image(&s.home.cache), footer);
    assert_ne!(image(&s.home.glance), clock);
}

#[test]
fn android_dock_animation_reuses_art_and_keeps_caps_round() {
    if !config::android_test() {
        return;
    }
    let (w, h) = (1920., 1080.);
    let mut s = Shell::new_pending_icons(vec![], ThemeSpec::default());
    let t = s.spec.light();
    let mut fonts = Fonts::load().unwrap();
    let items = [
        DockItem::Launcher,
        DockItem::Launch(app(1)),
        DockItem::Launch(app(2)),
    ];
    s.sync_home_context(w, h, false, false);
    s.sync_dock(w, &items[..2]);
    s.tick(2.);
    let draw = |shell: &mut Shell, fonts: &mut Fonts, count| {
        shell.render_dock(&t, fonts, w, h, &items[..count], None)
    };
    draw(&mut s, &mut fonts, 2);
    let cached = s
        .dock_cache
        .iter()
        .map(|p| p.surface.pixmap.data().as_ptr())
        .collect::<Vec<_>>();
    s.sync_dock(w, &items);
    for _ in 0..30 {
        s.tick(1. / 144.);
        let frame = draw(&mut s, &mut fonts, 3);
        for index in [0, 2] {
            let layer = &frame.pieces[index].0;
            assert_eq!(layer.size.unwrap().w as f32, layer.source.unwrap().w);
        }
        assert_eq!(s.dock_cache.len(), cached.len());
        assert!(s
            .dock_cache
            .iter()
            .all(|p| cached.contains(&p.surface.pixmap.data().as_ptr())));
        let last = &frame.pieces.last().unwrap().0;
        if s.dock_item_rect(w, h, 3, 2).w > 8. {
            let size = last.size.unwrap();
            let at = (
                last.loc.x + size.w as f64 / 2.,
                last.loc.y + size.h as f64 / 2.,
            )
                .into();
            assert_eq!(s.dock_hit(w, h, 3, at), Some(2));
        }
    }
    s.sync_home_context(w, h, true, false);
    s.sync_dock(w, &items);
    for _ in 0..64 {
        s.tick(1. / 144.);
        draw(&mut s, &mut fonts, 3);
    }
    assert_eq!(s.dock_cache.len(), cached.len());
}
