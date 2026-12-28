//! Renderer acceptance, with fictitious app, battery and notification data.
use super::*;

fn output(canvas: &Surface, scene: &str, theme: &str) {
    std::fs::create_dir_all("target/visual-audit").unwrap();
    let path = format!("target/visual-audit/android-{scene}-{theme}.png");
    canvas.pixmap.save_png(path).unwrap();
}

#[test]
#[ignore = "writes Android shell inspection frames"]
fn write_android_previews() {
    if !config::android_test() {
        return;
    }
    let mut fonts = Fonts::load().unwrap();
    let spec = ThemeSpec::default();
    let (w, h) = (1920u32, 1080u32);
    let (wf, hf) = (w as f32, h as f32);
    for (name, t) in [("light", spec.light()), ("dark", spec.dark())] {
        let mut d = config::Design::default();
        for (setting, field) in [
            ("LANGUAGE", &mut d.android.language),
            ("CLOCK", &mut d.android.clock),
            ("WALLPAPER", &mut d.android.wallpaper),
            ("NAVIGATION", &mut d.android.navigation),
        ] {
            if let Ok(value) = std::env::var(format!("MATERIALAND_PREVIEW_{setting}")) {
                *field = value;
            }
        }
        config::install_design(d);
        let mut apps = tablet_preview_apps();
        apps.retain(|app| app.icon != "settings");
        apps.sort_by_key(|app| app.name.to_lowercase());
        let mut shell = Shell::new_pending_icons(Shell::session_apps(apps), spec);
        shell.clamp_home_page(wf, hf);
        shell.set_reduce_motion(true);
        set_tablet_preview_state(&mut shell);
        shell.preview_new_workspace();
        let wallpaper =
            super::super::wallpaper::paint_wallpaper(&t, w.div_ceil(64) * 64, h.div_ceil(64) * 64);
        let mut canvas = Surface::new(w, h);
        canvas.blit(&wallpaper, SkTransform::identity(), 1., None);
        shell.sync_home_context(wf, hf, true, false);
        let area = home_layout(wf, hf).area;
        let side = config::design().launcher.tile_size as u32;
        let frame = shell.render_home(&t, &mut fonts, wf, hf);
        for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
            let size = if i == 0 {
                (area.w.ceil() as u32, area.h.ceil() as u32)
            } else {
                (side, side)
            };
            paint_preview_layer(&mut canvas, layer, *alpha, size);
        }
        paint_preview_taskbar(&mut canvas, &mut shell, &mut fonts, &t, w, h);
        paint_preview_bars(&mut canvas, &mut shell, &mut fonts, &t, w, h);
        output(&canvas, "home", name);
        shell.launcher_open = true;
        shell.set_launcher_open(true);
        for (scene, query) in [
            ("apps", ""),
            ("search", ui("co", "цвет")),
            ("empty", "no-such-app"),
        ] {
            shell.clear_launcher_query();
            for c in query.chars() {
                shell.launcher_push(c)
            }
            let frame = shell.render_launcher(&t, &mut fonts, wf, hf, 1., None);
            let mut view = canvas.duplicate();
            let layout = shell.result_layout(wf, hf);
            for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
                let size = if i <= 1 {
                    (1, 1)
                } else if layer.source.is_some() {
                    let r = layout.rect(0, 0.);
                    (r.w.ceil() as u32, r.h.ceil() as u32)
                } else {
                    let dims = layer.size.unwrap();
                    (dims.w as u32, dims.h as u32)
                };
                paint_preview_layer(&mut view, layer, *alpha, size);
            }
            paint_preview_bars(&mut view, &mut shell, &mut fonts, &t, w, h);
            output(&view, scene, name);
        }
    }
}
