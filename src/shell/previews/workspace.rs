//! CPU inspection frames for real shell layers with an in-memory workspace.
use super::android_pc::{output, preview_controls, preview_shell};
use super::*;

const W: f32 = 1920.;
const H: f32 = 1080.;

fn desktop(background: &Surface, shell: &mut Shell, fonts: &mut Fonts, theme: &Theme) -> Surface {
    let mut canvas = background.duplicate();
    let frame = shell.render_home(theme, fonts, W, H);
    paint_home_preview(&mut canvas, &frame, home_layout(W, H).area, 1.);
    paint_preview_taskbar(&mut canvas, shell, fonts, theme, W as u32, H as u32);
    paint_preview_bars(&mut canvas, shell, fonts, theme, W as u32, H as u32);
    canvas
}

fn icon_center(tile: RectF) -> Point<f64, Logical> {
    (
        f64::from(tile.x + tile.w / 2.),
        f64::from(tile.y + config::design().apps.icon_center_y),
    )
        .into()
}

#[test]
#[ignore = "writes Full HD Home drag, menu reversal and dock pinning sequences"]
fn write_android_workspace_frames() {
    if !config::android_test() {
        return;
    }
    let mut fonts = Fonts::load().unwrap();
    let spec = ThemeSpec::default();
    for (name, theme) in [("light", spec.light()), ("dark", spec.dark())] {
        let mut shell = preview_shell(W, H, spec);
        preview_controls(&mut shell);
        shell.sync_home_context(W, H, true, false);
        let wallpaper = super::super::wallpaper::paint_wallpaper(&theme, W as u32, 1088);
        let mut background = Surface::new(W as u32, H as u32);
        background.blit(&wallpaper, SkTransform::identity(), 1., None);
        let home = desktop(&background, &mut shell, &mut fonts, &theme);
        shell.set_reduce_motion(false);

        let app = shell.home.apps[2].clone();
        let from = shell.home_tile_rect(W, H, 2);
        let to = shell.home_tile_rect(W, H, 3);
        let anchor = icon_center(from);
        shell.open_app_menu(app.clone(), anchor, vec![]);
        let mut reversing = None;
        // Frames 3 and 4 straddle a reversal without advancing the clock.
        for (i, dt) in [0., 0.055, 1., 0.055, 0., 0.06, 1., 0.06, 1.]
            .into_iter()
            .enumerate()
        {
            match i {
                3 | 7 => shell.close_app_menu(),
                4 => shell.open_app_menu(app.clone(), anchor, vec![]),
                _ => {}
            }
            if dt > 0. {
                shell.tick(dt);
            }
            let mut canvas = home.duplicate();
            if let Some(menu) = shell.render_app_menu(&theme, &mut fonts, W, H) {
                let surface = &shell.app_menu_layer.as_ref().unwrap().surface;
                for (layer, alpha) in &menu.pieces {
                    paint_preview_layer(
                        &mut canvas,
                        layer,
                        *alpha,
                        (surface.width(), surface.pixmap.height()),
                    );
                }
            }
            output(&canvas, &format!("menu-{i:02}"), name);
            if i == 3 {
                reversing = Some(canvas);
            } else if i == 4 {
                assert!(canvas.pixmap.data() == reversing.take().unwrap().pixmap.data());
            } else if i == 8 {
                assert!(canvas.pixmap.data() == home.pixmap.data());
            }
        }
        assert!(shell.app_menu.is_none() && shell.exiting_app_menu.is_none());

        // Trace a path through an empty cell, then release off-centre on a
        // neighbour. Use the same drag buffer and release origin as input.
        output(&home, "workspace-00", name);
        shell.dragged_identity = Some(app.identity());
        shell.home.remove_target = true;
        let layout = home_layout(W, H);
        let mut drag = icon_center(to);
        drag.x -= f64::from(0.24 * layout.grid.w / layout.columns as f32);
        drag.y -= 16.;
        let mut above = drag;
        above.y -= f64::from(layout.grid.h / layout.rows as f32);
        let mut before = shell.home_reorder_snapshot(W, H);
        let size = config::design().launcher.tile_size;
        for (i, pos) in [above, drag].into_iter().enumerate() {
            shell.home.drop_hint = shell.home_drop_index(W, H, pos);
            assert!(shell.home.drop_hint.is_some());
            let mut canvas = desktop(&background, &mut shell, &mut fonts, &theme);
            let (buffer, loc) = shell.render_shortcut_drag(&theme, &mut fonts, &app, pos);
            let side = size.ceil() as u32;
            canvas.blit(
                &raster(buffer, side, side),
                SkTransform::from_translate(loc.x as f32, loc.y as f32),
                0.94,
                None,
            );
            output(&canvas, &format!("workspace-{:02}", i + 1), name);
            before.insert(
                app.identity(),
                RectF {
                    x: loc.x as f32,
                    y: loc.y as f32,
                    w: size,
                    h: size,
                },
            );
        }
        let slot = shell.home.drop_hint.take().unwrap();
        assert_eq!(Some(slot), shell.home_drop_index(W, H, icon_center(to)));
        shell.home.remove_target = false;
        shell.place_home_app(app, slot).unwrap();
        shell.animate_home_reorder(W, H, before);
        for (i, dt) in [0., 0.04, 0.055, 1.].into_iter().enumerate() {
            shell.tick(dt);
            let canvas = desktop(&background, &mut shell, &mut fonts, &theme);
            output(&canvas, &format!("workspace-{:02}", i + 3), name);
        }
        assert_eq!(shell.home_tile_rect(W, H, 2), to);
        assert_eq!(shell.home_tile_rect(W, H, 3), from);
        assert_eq!(shell.home_hit(W, H, icon_center(to)), Some(HomeHit::App(2)));

        let pin = shell
            .apps
            .iter()
            .find(|app| !shell.is_pinned(app))
            .unwrap()
            .clone();
        // Adding a seventh icon compresses the row within the shelf. Removing
        // the sixth lets the shelf shrink below its width limit.
        let last = shell.pinned.last().unwrap().clone();
        let geometry = |shell: &Shell| {
            let count = 1 + shell.pinned.len();
            (
                shell.dock_rect(W, H, count).w,
                shell.dock_item_rect(W, H, count, 0).w,
            )
        };
        let original = geometry(&shell);
        for (i, dt) in [
            0., 0., 0.045, 0.07, 1., 0., 0.06, 1., 0., 0.06, 1., 0., 0.06, 1.,
        ]
        .into_iter()
        .enumerate()
        {
            match i {
                1 | 5 => shell.toggle_pin(pin.clone()).unwrap(),
                8 | 11 => shell.toggle_pin(last.clone()).unwrap(),
                _ => {}
            }
            shell.tick(dt);
            let canvas = desktop(&background, &mut shell, &mut fonts, &theme);
            output(&canvas, &format!("dock-{i:02}"), name);
            match i {
                4 => {
                    let count = 1 + shell.pinned.len();
                    let rect = shell.dock_item_rect(W, H, count, count - 1);
                    let center = (
                        f64::from(rect.x + rect.w / 2.),
                        f64::from(rect.y + rect.h / 2.),
                    )
                        .into();
                    assert_eq!(shell.dock_hit(W, H, count, center), Some(count - 1));
                    assert!(geometry(&shell).1 < original.1);
                }
                7 | 13 => assert_eq!(geometry(&shell), original),
                10 => assert!(geometry(&shell).0 < original.0),
                _ => {}
            }
        }
    }
}

#[test]
#[ignore = "writes Full HD widget catalog and held Home page sequences"]
fn write_android_board_frames() {
    use smithay::input::keyboard::Keysym;
    if !config::android_test() {
        return;
    }
    let mut fonts = Fonts::load().unwrap();
    let spec = ThemeSpec::default();
    for (name, t) in [("light", spec.light()), ("dark", spec.dark())] {
        let mut shell = preview_shell(W, H, spec);
        preview_controls(&mut shell);
        shell.sync_home_context(W, H, true, false);
        let wallpaper = super::super::wallpaper::paint_wallpaper(&t, W as u32, 1088);
        let mut background = Surface::new(W as u32, H as u32);
        background.blit(&wallpaper, SkTransform::identity(), 1., None);
        shell.open_widget_editor(W, H);
        let draw = |shell: &mut Shell, fonts: &mut Fonts, scene: &str| {
            let mut canvas = desktop(&background, shell, fonts, &t);
            let frame = shell.render_widget_editor(&t, fonts, W, H);
            for (layer, alpha) in &frame.pieces {
                let size = layer
                    .source
                    .map_or((1, 1), |r| (r.w.round() as u32, r.h.round() as u32));
                paint_preview_layer(&mut canvas, layer, *alpha, size);
            }
            output(&canvas, scene, name);
        };
        draw(&mut shell, &mut fonts, "widget-picker");
        shell.widget_key(Keysym::Right, false);
        shell.widget_key(Keysym::Return, false);
        shell.widget_key(Keysym::Page_Down, false);
        shell.widget_key(Keysym::plus, false);
        draw(&mut shell, &mut fonts, "widget-resize");
        shell.widget_key(Keysym::Return, false);
        for (i, position) in [0., 0.22, 0.44, 0.44, 0.31, 0.63, 0.91, 1.]
            .into_iter()
            .enumerate()
        {
            shell.drag_home_page(position);
            let canvas = desktop(&background, &mut shell, &mut fonts, &t);
            output(&canvas, &format!("page-held-{i:02}"), name);
        }
    }
}
