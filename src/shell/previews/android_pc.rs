//! Renderer acceptance, with fictitious app, battery and notification data.
use super::*;

pub(super) fn output(canvas: &Surface, scene: &str, theme: &str) {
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
        let mut d = config::Design::android_fixture(
            &std::env::var("MATERIALAND_PREVIEW_NAVIGATION").unwrap_or_else(|_| "buttons".into()),
        );
        for (setting, field) in [
            ("LANGUAGE", &mut d.android.language),
            ("CLOCK", &mut d.android.clock),
            ("CLOCK_SIDE", &mut d.home.clock_side),
            ("SHAPE", &mut d.apps.icon_shape),
            ("WALLPAPER", &mut d.android.wallpaper),
            ("NAVIGATION", &mut d.android.navigation),
        ] {
            if let Ok(value) = std::env::var(format!("MATERIALAND_PREVIEW_{setting}")) {
                *field = value;
            }
        }
        if let Ok(value) = std::env::var("MATERIALAND_PREVIEW_FULLSCREEN") {
            d.launcher.fullscreen = value.parse().unwrap();
        }
        if let Ok(path) = std::env::var("MATERIALAND_PREVIEW_IMAGE") {
            d.android.wallpaper = "image".into();
            d.image = Some(std::sync::Arc::new(
                crate::theme::WallpaperImage::load(std::path::Path::new(&path)).unwrap(),
            ));
        }
        let grid = if d.android.wallpaper == "image" {
            1
        } else {
            64
        };
        config::install_design(d);
        let mut shell = preview_shell(wf, hf, spec);
        let wallpaper = super::super::wallpaper::paint_wallpaper(
            &t,
            w.div_ceil(grid) * grid,
            h.div_ceil(grid) * grid,
        );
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
        if include("brightness") {
            let frame = shell.render_brightness(&t, &mut fonts, wf, 0.72, 1., None);
            let mut view = canvas.duplicate();
            for (layer, alpha) in &frame.pieces {
                let size = layer.size.unwrap();
                paint_preview_layer(&mut view, layer, *alpha, (size.w as u32, size.h as u32));
            }
            output(&view, "brightness", name);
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
        let recent_scenes = ["recents", "choose", "no-recents", "split"];
        if recent_scenes.iter().any(|scene| include(scene)) {
            use crate::desktop::{
                overview::{Carousel, Cells, TaskGrid},
                split::Side,
            };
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
                if scene == "split" {
                    // Show the real divider and bottom inset with fixture clients.
                    // Client contents are fitted, never stretched to fill a pane.
                    let d = config::design();
                    let top = top_inset() as i32;
                    let bottom =
                        window_bottom_inset(wf) as i32 + d.window.workspace_bottom_gap as i32;
                    let height = (h as i32 - top - bottom).max(1);
                    let area =
                        smithay::utils::Rectangle::new((0, top).into(), (w as i32, height).into());
                    let panes =
                        crate::desktop::split::pane_frames(area, 0.5, d.split.divider_width);
                    for (r, client) in panes.into_iter().zip(&clients) {
                        let scale =
                            (r.w / client.width() as f32).min(r.h / client.pixmap.height() as f32);
                        let x = r.x + (r.w - client.width() as f32 * scale) / 2.;
                        let y = r.y + (r.h - client.pixmap.height() as f32 * scale) / 2.;
                        view.fill_round_rect(r.x, r.y, r.w, r.h, 0., t.surface);
                        view.blit(
                            client,
                            SkTransform::from_scale(scale, scale).post_translate(x, y),
                            1.,
                            None,
                        );
                    }
                    let (dx, dy) = (d.split.handle_width, d.split.handle_height);
                    let grip = shell.render_split_handle(&t);
                    view.blit(
                        &raster(grip, dx.ceil() as u32, dy.ceil() as u32),
                        SkTransform::from_translate(
                            (wf - dx) / 2.,
                            top as f32 + (height as f32 - dy) / 2.,
                        ),
                        1.,
                        None,
                    );
                    paint_preview_taskbar(&mut view, &mut shell, &mut fonts, &t, w, h);
                    paint_preview_bars(&mut view, &mut shell, &mut fonts, &t, w, h);
                    output(&view, scene, name);
                    continue;
                }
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
                let cells = Cells::for_tasks(clients.len());
                let grid = TaskGrid::new(wf, hf, cells.columns as f32, cells.rows as f32);
                if !empty {
                    for (i, client) in clients.iter().enumerate() {
                        let (cw, ch) = (client.width() as f32, client.pixmap.height() as f32);
                        let source = RectF {
                            x: 0.,
                            y: 0.,
                            w: cw,
                            h: ch,
                        };
                        let bounds = grid.map_or_else(
                            || layout.fit(i as f32 - 1., 0., source),
                            |g| g.card(cells.cell(i), 0., 0.),
                        );
                        let scale = (bounds.w / cw).min(bounds.h / ch);
                        let r = RectF {
                            x: bounds.x + (bounds.w - cw * scale) / 2.,
                            y: bounds.y + (bounds.h - ch * scale) / 2.,
                            w: cw * scale,
                            h: ch * scale,
                        };
                        if r.x >= wf || r.right() <= 0. {
                            continue;
                        }
                        let radius =
                            d.card_radius * r.w / grid.map_or(layout.preview.w, |g| g.size().0);
                        if grid.is_some() && i == 1 {
                            view.fill_round_rect(
                                r.x - 3.,
                                r.y - 3.,
                                r.w + 6.,
                                r.h + 6.,
                                radius + 3.,
                                t.primary,
                            );
                        }
                        view.fill_round_rect(r.x, r.y, r.w, r.h, radius, t.surface_container_low);
                        let (x, y, tw, th) = (r.x, r.y, r.w, r.h);
                        let clip = round_rect_path(x, y, tw, th, radius);
                        view.blit(
                            client,
                            SkTransform::from_scale(scale, scale).post_translate(x, y),
                            1.,
                            Some(&clip),
                        );
                        if scene == "recents" {
                            if let Some(badge) = Carousel::badge(r) {
                                let (app, label) = [
                                    ("Notes", ui("Notes", "Заметки")),
                                    ("Photos", ui("Photos", "Фото")),
                                    ("Terminal", ui("Terminal", "Терминал")),
                                    ("Music", ui("Music", "Музыка")),
                                ][i];
                                let client = WindowMeta {
                                    title: label.into(),
                                    app_id: app.into(),
                                };
                                let surface = shell.paint_task_badge(
                                    &t,
                                    &mut fonts,
                                    &client,
                                    badge,
                                    TaskBadge {
                                        focused: i == 1,
                                        ..TaskBadge::default()
                                    },
                                );
                                view.blit(
                                    &surface,
                                    SkTransform::from_translate(badge.x, badge.y),
                                    1.,
                                    None,
                                );
                            }
                        }
                    }
                }
                let info = RecentInfo {
                    app: (!empty).then_some(&meta),
                    pressed: None,
                    index: 1,
                    count: if empty { 0 } else { 4 },
                    split: (scene == "choose").then_some(Side::Left),
                    notice: None,
                };
                let layout = if !empty && grid.is_some() {
                    layout.for_grid()
                } else {
                    layout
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

pub(super) fn preview_shell(wf: f32, hf: f32, spec: ThemeSpec) -> Shell {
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

pub(super) fn preview_controls(shell: &mut Shell) {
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
    let mut design = config::Design::android_fixture("buttons");
    design.android.language =
        std::env::var("MATERIALAND_PREVIEW_LANGUAGE").unwrap_or_else(|_| "ru".into());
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

#[test]
#[ignore = "writes timing samples from the CPU painter, without presentation"]
fn write_android_cpu_samples() {
    if !config::android_test() {
        return;
    }
    use std::{hint::black_box, time::Instant};
    let spec = ThemeSpec::default();
    let mut fonts = Fonts::load().unwrap();
    let t = spec.light();
    let (w, h) = (1920., 1080.);
    let mut shell = preview_shell(w, h, spec);
    preview_controls(&mut shell);
    shell.sync_home_context(w, h, true, false);
    let sample = |label: &str, count: usize, work: &mut dyn FnMut(usize)| {
        let mut values = Vec::with_capacity(count);
        for i in 0..count {
            let start = Instant::now();
            work(i);
            values.push(start.elapsed().as_nanos());
        }
        let first = values.remove(0);
        values.sort_unstable();
        let pct = |n: usize| values[(values.len() * n).div_ceil(100) - 1];
        eprintln!(
            "{label},ns,first={first},n={},p50={},p95={},p99={}",
            values.len(),
            pct(50),
            pct(95),
            pct(99)
        );
    };
    sample("home", 201, &mut |_| {
        black_box(shell.render_home(&t, &mut fonts, w, h));
    });
    shell.launcher_open = true;
    shell.set_launcher_open(true);
    sample("drawer", 201, &mut |_| {
        black_box(shell.render_launcher(&t, &mut fonts, w, h, 1., None));
    });
    sample("typing", 101, &mut |i| {
        shell.clear_launcher_query();
        for c in ["a", "co", "m", "fi", "se"][i % 5].chars() {
            shell.launcher_push(c);
        }
        black_box(shell.render_launcher(&t, &mut fonts, w, h, 1., None));
    });
    shell.launcher_open = false;
    shell.set_launcher_open(false);
    shell.set_quick_settings_open(true);
    sample("shade", 201, &mut |_| {
        black_box(shell.render_quick_settings(&t, &mut fonts, w, h, 1., 0.72, spec.variant, None));
    });
    shell.set_reduce_motion(false);
    sample("motion", 1001, &mut |i| {
        if i % 24 == 0 {
            shell.set_quick_settings_open(i % 48 == 0);
        }
        black_box(shell.tick(1. / 144.));
    });
}

#[test]
#[ignore = "writes Full HD notification drag, reversal, return and removal frames"]
fn write_android_notice_frames() {
    if !config::android_test() {
        return;
    }
    let spec = ThemeSpec::default();
    let mut fonts = Fonts::load().unwrap();
    let (w, h) = (1920., 1080.);
    for (name, theme) in [("light", spec.light()), ("dark", spec.dark())] {
        let mut shell = preview_shell(w, h, spec);
        preview_controls(&mut shell);
        shell.set_quick_settings_open(true);
        shell.set_reduce_motion(false);
        let wallpaper = super::super::wallpaper::paint_wallpaper(&theme, 1920, 1088);
        for i in 0..=11 {
            match i {
                1 => shell.drag_notice(2, 1, 120.),
                2 => shell.drag_notice(2, 1, 56.),
                3 => shell.release_notice_with_velocity(false, -500.),
                4 => {
                    shell.tick(0.04);
                }
                5 => {
                    shell.tick(1.);
                }
                6 => shell.drag_notice(2, 1, -140.),
                7 => {
                    shell.release_notice_with_velocity(true, -1200.);
                    let mut next = shell.notifications.clone();
                    next.revision += 1;
                    next.items.retain(|n| n.id != 2);
                    shell.set_notifications(next);
                }
                8..=10 => {
                    shell.tick(0.035);
                }
                11 => {
                    shell.tick(1.);
                }
                _ => {}
            }
            let frame =
                shell.render_quick_settings(&theme, &mut fonts, w, h, 1., 0.72, spec.variant, None);
            let mut view = Surface::new(1920, 1080);
            view.blit(&wallpaper, SkTransform::identity(), 1., None);
            for (layer, alpha) in &frame.pieces {
                paint_preview_layer(
                    &mut view,
                    layer,
                    *alpha,
                    shade_preview_size(&shell, layer, w, h),
                );
            }
            paint_preview_bars(&mut view, &mut shell, &mut fonts, &theme, 1920, 1080);
            output(&view, &format!("swipe-{i:02}"), name);
        }
        assert!(shell.notice_drag.is_none());
        assert_eq!(shell.notifications.items.len(), 2);
    }
}

#[test]
#[ignore = "writes a Full HD wallpaper theme reversal and shape comparisons"]
fn write_android_style_frames() {
    if !config::android_test() {
        return;
    }
    let spec = ThemeSpec::default();
    let mut fonts = Fonts::load().unwrap();
    let (w, h) = (1920, 1080);
    for (name, a, b) in [
        ("light", spec.light(), spec.dark()),
        ("dark", spec.dark(), spec.light()),
    ] {
        let mut d = (*config::design()).clone();
        d.apps.icon_shape = "squircle".into();
        config::install_design(d.clone());
        let mut shell = preview_shell(w as f32, h as f32, spec);
        shell.sync_home_context(w as f32, h as f32, true, false);
        shell.set_reduce_motion(false);
        for i in 0..=17 {
            let theme = if (1..=4).contains(&i) || i > 9 { b } else { a };
            shell.sync_wallpaper(&theme);
            shell.tick(if matches!(i, 9 | 17) { 1. } else { 1. / 60. });
            shell.render_wallpaper(&theme, w, h);
            let mut view = Surface::new(w, h);
            let art = shell.backdrop(w as i32, h as i32, 0., false);
            let entries = shell
                .wallpaper
                .iter()
                .chain(shell.previous_wallpaper.iter());
            for ((layer, alpha), entry) in art.pieces.iter().zip(entries) {
                paint_preview_layer(&mut view, layer, *alpha, (entry.w, entry.h));
            }
            let frame = shell.render_home(&theme, &mut fonts, w as f32, h as f32);
            paint_home_preview(&mut view, &frame, home_layout(w as f32, h as f32).area, 1.);
            paint_preview_taskbar(&mut view, &mut shell, &mut fonts, &theme, w, h);
            paint_preview_bars(&mut view, &mut shell, &mut fonts, &theme, w, h);
            output(&view, &format!("theme-{i:02}"), name);
        }
        for shape in ["circle", "squircle", "rounded_square"] {
            d.apps.icon_shape = shape.into();
            config::install_design(d.clone());
            let mut view = Surface::new(w, h);
            view.blit(
                &super::super::wallpaper::paint_wallpaper(&a, w, 1088),
                SkTransform::identity(),
                1.,
                None,
            );
            let frame = shell.render_home(&a, &mut fonts, w as f32, h as f32);
            paint_home_preview(&mut view, &frame, home_layout(w as f32, h as f32).area, 1.);
            paint_preview_taskbar(&mut view, &mut shell, &mut fonts, &a, w, h);
            paint_preview_bars(&mut view, &mut shell, &mut fonts, &a, w, h);
            output(&view, &format!("shape-{shape}"), name);
        }
    }
}
