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
    let requested = std::env::var("MATERIALAND_PREVIEW_SCENE").ok();
    let include = |scene: &str| {
        requested
            .as_ref()
            .is_none_or(|value| value.split(',').any(|n| n == scene))
    };
    let mut fonts = Fonts::load().unwrap();
    let spec = ThemeSpec::default();
    let (w, h) = std::env::var("MATERIALAND_PREVIEW_SIZE")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
        })
        .unwrap_or((1920, 1080));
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
        let mut shell = preview_shell(wf, hf, spec);
        let wallpaper =
            super::super::wallpaper::paint_wallpaper(&t, w.div_ceil(64) * 64, h.div_ceil(64) * 64);
        let mut canvas = Surface::new(w, h);
        canvas.blit(&wallpaper, SkTransform::identity(), 1., None);
        shell.sync_home_context(wf, hf, true, false);
        let area = home_layout(wf, hf).area;
        if name == "light" {
            preview_controls(&mut shell);
            let start = std::time::Instant::now();
            shell.home.timer.apply(FocusAction::Toggle, start);
            shell
                .home
                .timer
                .tick(start + std::time::Duration::from_secs(508));
        }
        let frame = shell.render_home(&t, &mut fonts, wf, hf);
        paint_home_preview(&mut canvas, &frame, area, 1.);
        paint_preview_taskbar(&mut canvas, &mut shell, &mut fonts, &t, w, h);
        paint_preview_bars(&mut canvas, &mut shell, &mut fonts, &t, w, h);
        if include("home") {
            output(&canvas, "home", name);
        }
        if include("calendar") {
            shell.set_calendar_open(true);
            shell.calendar.navigate(CalendarAction::Cell(21));
            let calendar = shell.render_calendar(&t, &mut fonts, wf, hf, None);
            let mut view = canvas.duplicate();
            let surface = &shell.calendar_layer.as_ref().unwrap().surface;
            for (layer, alpha) in &calendar.pieces {
                paint_preview_layer(
                    &mut view,
                    layer,
                    *alpha,
                    (surface.width(), surface.pixmap.height()),
                );
            }
            output(&view, "calendar", name);
            shell.set_calendar_open(false);
        }
        for scene in ["power", "power-nested", "power-confirm"] {
            if !include(scene) {
                continue;
            }
            shell.power_direct = scene != "power-nested";
            shell.set_power_open(true);
            if scene == "power-confirm" {
                shell.set_power_confirmation(Some(PowerAction::Restart));
            }
            let mut view = canvas.duplicate();
            let frame = shell.render_power_menu(&t, &mut fonts, wf, hf, 1., None);
            let surface = &shell.power_layer.as_ref().unwrap().surface;
            for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
                let size = if i == 0 {
                    (1, 1)
                } else {
                    (surface.width(), surface.pixmap.height())
                };
                paint_preview_layer(&mut view, layer, *alpha, size);
            }
            output(&view, scene, name);
            shell.set_power_open(false);
        }
        let recent_scenes = ["recents", "choose", "no-recents"];
        if recent_scenes.iter().any(|scene| include(scene)) {
            use crate::desktop::{overview::Carousel, split::Side};
            shell.sync_home_context(wf, hf, false, true);
            let layout = Carousel::new(wf, hf);
            let clients = (0..4)
                .map(|i| super::windows::client(i, &mut fonts, &t))
                .collect::<Vec<_>>();
            let meta = WindowMeta {
                app_id: "Photos".into(),
                title: ui("Alpine sunset — Photos", "Закат в горах — Фото").into(),
            };
            for scene in recent_scenes {
                if !include(scene) {
                    continue;
                }
                let mut view = Surface::new(w, h);
                view.blit(&wallpaper, SkTransform::identity(), 1., None);
                let d = &config::design().overview;
                view.fill_round_rect(
                    0.,
                    0.,
                    wf,
                    hf,
                    0.,
                    Theme::with_alpha(t.scrim, d.scrim_alpha),
                );
                let empty = scene == "no-recents";
                if !empty {
                    for (i, client) in clients.iter().enumerate() {
                        let r = layout.fit(
                            i as f32 - 1.,
                            0.,
                            RectF {
                                x: 0.,
                                y: 0.,
                                w: client.width() as f32,
                                h: client.pixmap.height() as f32,
                            },
                        );
                        if r.x >= wf || r.right() <= 0. {
                            continue;
                        }
                        let radius = d.card_radius * r.w / layout.preview.w;
                        view.fill_round_rect(r.x, r.y, r.w, r.h, radius, t.surface_container_low);
                        let (cw, ch) = (client.width() as f32, client.pixmap.height() as f32);
                        let scale = (r.w / cw).min(r.h / ch);
                        let (tw, th) = (cw * scale, ch * scale);
                        let (x, y) = (r.x + (r.w - tw) / 2., r.y + (r.h - th) / 2.);
                        let clip = round_rect_path(x, y, tw, th, radius);
                        view.blit(
                            client,
                            SkTransform::from_scale(scale, scale).post_translate(x, y),
                            1.,
                            Some(&clip),
                        );
                    }
                }
                let info = RecentInfo {
                    app: (!empty).then_some(&meta),
                    minimized: false,
                    index: 1,
                    count: if empty { 0 } else { 4 },
                    split: (scene == "choose").then_some(Side::Left),
                    notice: None,
                };
                let controls = shell.recent_controls(&t, &mut fonts, layout, info);
                for (layer, alpha) in &controls.pieces {
                    let dims = layer.size.unwrap();
                    paint_preview_layer(&mut view, layer, *alpha, (dims.w as u32, dims.h as u32));
                }
                paint_preview_taskbar(&mut view, &mut shell, &mut fonts, &t, w, h);
                paint_preview_bars(&mut view, &mut shell, &mut fonts, &t, w, h);
                output(&view, scene, name);
            }
            shell.sync_home_context(wf, hf, true, false);
        }
        let control_scenes = ["shade", "audio", "colors", "notices", "empty-shade"];
        if control_scenes.iter().any(|scene| include(scene)) {
            shell.set_quick_settings_open(true);
            preview_controls(&mut shell);
            for scene in control_scenes {
                if !include(scene) {
                    continue;
                }
                shell.connection_page = (scene == "audio").then_some(QuickAction::Sound);
                shell.appearance_page = scene == "colors";
                shell.notifications_open = scene == "notices";
                if scene == "empty-shade" {
                    shell.sound = crate::system::audio::Snapshot::default();
                    shell.invalidate_sound_page();
                    shell.player = None;
                    shell.invalidate_media();
                    shell.brightness_available = false;
                    shell.night_light_available = false;
                    shell.set_system_status(Default::default());
                    shell.notifications.items.clear();
                    shell.notifications.revision += 1;
                }
                let frame = shell.render_quick_settings(
                    &t,
                    &mut fonts,
                    wf,
                    hf,
                    1.,
                    0.72,
                    spec.variant,
                    None,
                );
                assert_eq!(shell.shade_background_visibility(), 0.);
                let mut view = Surface::new(w, h);
                view.blit(&wallpaper, SkTransform::identity(), 1., None);
                for (layer, alpha) in &frame.pieces {
                    paint_preview_layer(
                        &mut view,
                        layer,
                        *alpha,
                        shade_preview_size(&shell, layer, wf, hf),
                    );
                }
                paint_preview_bars(&mut view, &mut shell, &mut fonts, &t, w, h);
                output(&view, scene, name);
            }
            shell.set_quick_settings_open(false);
            shell.connection_page = None;
            shell.notifications_open = false;
            shell.appearance_page = false;
            shell.player = None;
            set_tablet_preview_state(&mut shell);
        }
        shell.launcher_open = true;
        shell.set_launcher_open(true);
        for (scene, query) in [
            ("apps", ""),
            ("search", ui("co", "цвет")),
            ("empty", "no-such-app"),
        ] {
            if !include(scene) {
                continue;
            }
            shell.clear_launcher_query();
            for c in query.chars() {
                shell.launcher_push(c)
            }
            let frame = shell.render_launcher(&t, &mut fonts, wf, hf, 1., None);
            let mut view = canvas.duplicate();
            paint_drawer(&mut view, &shell, frame, wf, hf);
            paint_preview_bars(&mut view, &mut shell, &mut fonts, &t, w, h);
            output(&view, scene, name);
        }
    }
}

fn preview_shell(wf: f32, hf: f32, spec: ThemeSpec) -> Shell {
    let mut apps = tablet_preview_apps();
    apps.retain(|app| app.icon != "settings");
    apps.sort_by_key(|app| app.name.to_lowercase());
    let mut shell = Shell::new_pending_icons(Shell::session_apps(apps), spec);
    shell.clamp_home_page(wf, hf);
    shell.set_reduce_motion(true);
    set_tablet_preview_state(&mut shell);
    shell.preview_new_workspace();

    shell
}

fn preview_controls(shell: &mut Shell) {
    use crate::system::audio::{Output, Snapshot, Volume};
    shell.sound = Snapshot {
        current: "usb".into(),
        outputs: vec![
            Output {
                name: "usb".into(),
                description: ui("Headphones", "Наушники").into(),
            },
            Output {
                name: "builtin".into(),
                description: ui("Speakers", "Динамики").into(),
            },
        ],
        volume: Some(Volume {
            percent: 44,
            muted: false,
        }),
        ..Default::default()
    };
    shell.player = Some(crate::system::media::Player {
        owner: "preview".into(),
        title: ui("After the rain", "После дождя").into(),
        artist: ui("Pine Valley", "Долина сосен").into(),
        playing: true,
        failed: false,
        enabled: [true; 3],
    });
    shell.invalidate_media();
    if android::russian() {
        for (n, (summary, body)) in shell.notifications.items.iter_mut().zip([
            (
                "Фотографии готовы",
                "12 снимков добавлено в альбом «Выходные».",
            ),
            ("Кофе с Аней", "Сегодня, 15:00–16:00"),
            ("Саша", "Прогуляемся в субботу у озера?"),
        ]) {
            n.summary = summary.into();
            n.body = body.into();
        }
    }
}

fn paint_drawer(view: &mut Surface, shell: &Shell, frame: OverlayFrame, wf: f32, hf: f32) {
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
        paint_preview_layer(view, layer, *alpha, size);
    }
}

/// Sample native springs, cropped layers and input-driven progress at 30 fps.
#[test]
#[ignore = "writes a silent Full HD Android motion preview with ffmpeg"]
fn write_android_motion_preview() {
    if !config::android_test() {
        return;
    }
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut design = config::Design::default();
    design.android.language = "ru".into();
    config::install_design(design);
    let mut fonts = Fonts::load().unwrap();
    let spec = ThemeSpec::default();
    let theme = spec.dark();
    let (w, h) = (1920u32, 1080u32);
    let (wf, hf) = (w as f32, h as f32);
    let mut shell = preview_shell(wf, hf, spec);
    shell.sync_home_context(wf, hf, true, false);
    let wallpaper = super::super::wallpaper::paint_wallpaper(&theme, w, h.div_ceil(64) * 64);
    let area = home_layout(wf, hf).area;
    let mut home = Surface::new(w, h);
    paint_preview_taskbar(&mut home, &mut shell, &mut fonts, &theme, w, h);
    shell.set_reduce_motion(false);
    std::fs::create_dir_all("target/visual-audit").unwrap();
    let mut encoder = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            "1920x1080",
            "-framerate",
            "30",
            "-i",
            "pipe:0",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "18",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            "-y",
            "target/visual-audit/android-motion.mp4",
        ])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = encoder.stdin.take().unwrap();
    let start = std::time::Instant::now();
    for frame_index in -90i32..180 {
        let now = start + std::time::Duration::from_secs_f64(f64::from(frame_index + 90) / 30.);
        shell.home.timer.tick(now);
        match frame_index {
            -84 => preview_controls(&mut shell),
            -69 => {
                shell.home.pressed = Some(HomeHit::Focus(FocusAction::Toggle));
                shell.press_begin(PressKey::Timer, (0., 0.), 0., 0.966);
            }
            -64 => {
                shell.home.pressed = None;
                shell.press_end(PressKey::Timer);
                shell.home.timer.apply(FocusAction::Toggle, now);
            }
            -51 => shell.set_calendar_open(true),
            -34 => shell.calendar.navigate(CalendarAction::Cell(21)),
            -12 => shell.set_calendar_open(false),
            13..=26 => shell.drag_launcher((frame_index - 12) as f32 * 0.042),
            27 => shell.release_launcher_drag(true, 1.4),
            56 => shell.release_launcher_drag(false, 0.),
            83..=99 => shell.drag_shade((frame_index - 82) as f32 * 0.037),
            100 => shell.release_shade_drag(true, 1.1),
            120 | 142 => {
                let mut next = shell.notifications.clone();
                next.quiet = !next.quiet;
                next.revision += 1;
                shell.set_notifications(next);
            }
            156 => shell.release_shade_drag(false, 0.),
            _ => {}
        }
        shell.tick(1. / 60.);
        shell.tick(1. / 60.);
        let mut view = Surface::new(w, h);
        view.blit(&wallpaper, SkTransform::identity(), 1., None);
        let visibility = shell.shade_background_visibility();
        if visibility > 0.001 && shell.launcher_progress() < 1. {
            let frame = shell.render_home(&theme, &mut fonts, wf, hf);
            paint_home_preview(&mut view, &frame, area, visibility);
            paint_preview_taskbar(&mut view, &mut shell, &mut fonts, &theme, w, h);
        }
        if shell.calendar_progress() > 0.001 {
            let frame = shell.render_calendar(&theme, &mut fonts, wf, hf, None);
            let surface = &shell.calendar_layer.as_ref().unwrap().surface;
            for (layer, alpha) in &frame.pieces {
                paint_preview_layer(
                    &mut view,
                    layer,
                    *alpha,
                    (surface.width(), surface.pixmap.height()),
                );
            }
        }
        if shell.launcher_progress() > 0.001 {
            let frame =
                shell.render_launcher(&theme, &mut fonts, wf, hf, shell.launcher_progress(), None);
            paint_drawer(&mut view, &shell, frame, wf, hf);
        }
        if shell.quick_settings_progress() > 0.001 {
            let frame = shell.render_quick_settings(
                &theme,
                &mut fonts,
                wf,
                hf,
                shell.quick_settings_progress(),
                0.72,
                spec.variant,
                None,
            );
            for (layer, alpha) in &frame.pieces {
                paint_preview_layer(
                    &mut view,
                    layer,
                    *alpha,
                    shade_preview_size(&shell, layer, wf, hf),
                );
            }
        }
        paint_preview_bars(&mut view, &mut shell, &mut fonts, &theme, w, h);
        input.write_all(view.pixmap.data()).unwrap();
    }
    drop(input);
    assert!(encoder.wait().unwrap().success());
}
