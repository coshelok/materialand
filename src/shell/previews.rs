//! Explicit visual-review artifacts; no seat, live clients or system changes.
use super::*;

#[test]
#[ignore = "writes synthetic spring-motion videos; requires ffmpeg"]
fn write_expressive_motion_previews() {
    write_motion_scenarios(&["shade", "launcher", "shade-gesture"]);
}

#[test]
#[ignore = "writes light/dark palette reveal videos; requires ffmpeg"]
fn write_palette_motion_previews() {
    write_motion_scenarios(&["shade-style", "shade-style-dark"]);
}

fn write_motion_scenarios(names: &[&str]) {
    use std::io::Write;
    use std::process::{Command, Stdio};

    std::fs::create_dir_all("target/visual-audit").unwrap();
    let mut fonts = Fonts::load().unwrap();
    let (w, h) = (1920u32, 1080u32);
    let apps = tablet_preview_apps();
    for &name in names {
        let theme = if name.ends_with("-dark") {
            ThemeSpec::default().dark()
        } else {
            ThemeSpec::default().light()
        };
        let mut shell = Shell::new(apps.clone(), ThemeSpec::default());
        for app in &apps {
            shell.toggle_home_app(app.clone()).unwrap();
        }
        set_tablet_preview_state(&mut shell);
        shell.appearance_page = name.starts_with("shade-style");
        let wallpaper_surface =
            super::wallpaper::paint_wallpaper(&theme, w.div_ceil(64) * 64, h.div_ceil(64) * 64);
        let wallpaper = wallpaper_surface.pixmap;
        let path = format!("target/visual-audit/expressive-{name}");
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
                "veryfast",
                "-crf",
                "18",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-y",
            ])
            .arg(format!("{path}.mp4"))
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = encoder.stdin.take().unwrap();
        let mut trajectory = String::from("frame,progress,y,visible_height\n");
        for frame_index in 0..108 {
            // Include a reversal before closing has finished, not just a loop.
            if matches!(frame_index, 6 | 32 | 37 | 78)
                && (name != "shade-gesture" || matches!(frame_index, 6 | 78))
            {
                let open = matches!(frame_index, 6 | 37);
                if name.starts_with("shade") {
                    shell.set_quick_settings_open(open);
                } else {
                    shell.launcher_open = open;
                    shell.set_launcher_open(open);
                }
            }
            if name == "shade-gesture" {
                let held = match frame_index {
                    6..=25 => Some((frame_index - 5) as f32 * 0.0375),
                    26..=35 => Some(0.75),
                    36..=45 => Some(0.75 - (frame_index - 35) as f32 * 0.035),
                    46..=60 => Some(0.4 + (frame_index - 45) as f32 * 0.04),
                    _ => None,
                };
                if let Some(progress) = held {
                    shell.drag_shade(progress);
                }
                if frame_index == 61 {
                    shell.release_shade_drag(true, 0.0);
                }
            }
            // Integrate at display cadence, sampling every second frame for video.
            shell.tick(1.0 / 60.0);
            shell.tick(1.0 / 60.0);
            let progress = if name.starts_with("shade") {
                shell.quick_settings_progress()
            } else {
                shell.launcher_progress()
            };
            let placement = if name.starts_with("shade") {
                shell.quick_settings_placement(w as f32, h as f32, progress)
            } else {
                shell.launcher_placement(w as f32, h as f32, progress)
            };
            trajectory.push_str(&format!(
                "{frame_index},{progress},{},{}\n",
                placement.target.y,
                if name.starts_with("shade") {
                    shade_contour(w as f32, h as f32, progress, false).h
                } else {
                    placement.target.h
                }
            ));
            // Wallpaper textures may be taller than the output (rounded cache
            // size); encode only the output, never the backing texture padding.
            let mut canvas = Surface::new(w, h);
            canvas.blit(
                &Surface {
                    pixmap: wallpaper.clone(),
                },
                SkTransform::identity(),
                1.0,
                None,
            );
            shell.sync_home_context(w as f32, h as f32, true, false);
            let area = home::home_layout(w as f32, h as f32).area;
            let home = shell.render_home(&theme, &mut fonts, w as f32, h as f32);
            paint_home_preview(&mut canvas, &home, area, 1.);
            paint_preview_taskbar(&mut canvas, &mut shell, &mut fonts, &theme, w, h);
            if progress > 0.001 {
                let frame = if name.starts_with("shade") {
                    shell.render_quick_settings(
                        &theme,
                        &mut fonts,
                        w as f32,
                        h as f32,
                        progress,
                        0.6,
                        ThemeSpec::default().variant,
                        None,
                    )
                } else {
                    shell.render_launcher(&theme, &mut fonts, w as f32, h as f32, progress, None)
                };
                for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
                    let size = if name.starts_with("shade") {
                        shade_preview_size(&shell, layer, w as f32, h as f32)
                    } else if i == 0 {
                        (1, 1)
                    } else if i == 1 {
                        let surface = &shell.launcher_layer.as_ref().unwrap().surface;
                        (surface.width(), surface.pixmap.height())
                    } else if layer.source.is_some() {
                        let side = config::design().launcher.tile_size.ceil() as u32;
                        (side, side)
                    } else {
                        let surface = &shell.launcher_scrollbar.as_ref().unwrap().surface;
                        (surface.width(), surface.pixmap.height())
                    };
                    paint_preview_layer(&mut canvas, layer, *alpha, size);
                }
            }
            paint_preview_bars(&mut canvas, &mut shell, &mut fonts, &theme, w, h);
            if matches!(frame_index, 6 | 7 | 8 | 9 | 10 | 12 | 16 | 28 | 34 | 40) {
                canvas
                    .pixmap
                    .save_png(format!("{path}-{frame_index}.png"))
                    .unwrap();
            }
            assert_eq!(canvas.pixmap.data().len(), (w * h * 4) as usize);
            input.write_all(canvas.pixmap.data()).unwrap();
        }
        drop(input);
        assert!(encoder.wait().unwrap().success());
        std::fs::write(format!("{path}.csv"), trajectory).unwrap();
    }
}

fn raster(mut buffer: MemoryRenderBuffer, w: u32, h: u32) -> Surface {
    let actual = Surface::preview_buffer_size(&mut buffer);
    let mut data = Vec::new();
    buffer
        .render()
        .draw::<_, ()>(|pixels| {
            data.extend_from_slice(pixels);
            Ok(vec![])
        })
        .unwrap();
    // Home textures may be cropped on both axes at compact heights.
    // Identify the full row from its backing byte count, never the crop width.
    let (w, h) = if let Some(size) = actual {
        size
    } else if w == 0 {
        let pixels = data.len() as u32 / 4;
        let side = config::design().launcher.tile_size.ceil().max(1.) as u32;
        let tile = pixels.is_multiple_of(side) && (side..=side.max(184)).contains(&(pixels / side));
        let height = if h <= side && tile { side } else { h };
        (pixels / height, height)
    } else {
        (w, h)
    };
    Surface {
        pixmap: tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h).unwrap())
            .unwrap(),
    }
}
#[test]
#[ignore = "writes appearance save-error previews for local visual review"]
fn write_appearance_error_previews() {
    std::fs::create_dir_all("target/visual-audit").unwrap();
    let mut fonts = Fonts::load().unwrap();
    for (w, h) in [(1920u32, 1080u32)] {
        for (name, theme) in [
            ("light", ThemeSpec::default().light()),
            ("dark", ThemeSpec::default().dark()),
        ] {
            let mut shell = Shell::new(vec![], ThemeSpec::default());
            shell.set_reduce_motion(true);
            shell.set_quick_settings_open(true);
            shell.appearance_error = Some("Save permission denied".into());
            shell.clock = "14:32".into();
            let frame = shell.render_quick_settings(
                &theme,
                &mut fonts,
                w as f32,
                h as f32,
                1.0,
                0.6,
                ThemeSpec::default().variant,
                None,
            );
            let mut canvas = Surface::new(w, h);
            canvas.clear(theme.surface);
            for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
                let size = if i == 0 {
                    (1, 1)
                } else {
                    let surface = if i >= 3 {
                        &shell.notice_layer.as_ref().unwrap().surface
                    } else {
                        &shell.qs_layer.as_ref().unwrap().surface
                    };
                    (surface.width(), surface.pixmap.height())
                };
                paint_preview_layer(&mut canvas, layer, *alpha, size);
            }
            canvas
                .pixmap
                .save_png(format!(
                    "target/visual-audit/appearance-error-{name}-{w}.png"
                ))
                .unwrap();
        }
    }
}
#[test]
#[ignore = "writes design previews under target/visual-audit for manual visual review"]
fn write_tablet_design_previews() {
    std::fs::create_dir_all("target/visual-audit").unwrap();
    let mut fonts = Fonts::load().unwrap();
    let apps = tablet_preview_apps();
    for (w, h) in [(1920u32, 1080u32)] {
        for (name, theme) in [
            ("light", ThemeSpec::default().light()),
            ("dark", ThemeSpec::default().dark()),
        ] {
            let mut shell = Shell::new(apps.clone(), ThemeSpec::default());
            shell.clamp_home_page(w as f32, h as f32);
            shell.set_reduce_motion(true);
            set_tablet_preview_state(&mut shell);
            for app in &apps {
                shell.toggle_home_app(app.clone()).unwrap();
            }
            let wallpaper_surface =
                super::wallpaper::paint_wallpaper(&theme, w.div_ceil(64) * 64, h.div_ceil(64) * 64);
            let mut canvas = Surface::new(w, h);
            canvas.blit(&wallpaper_surface, SkTransform::identity(), 1.0, None);
            shell.sync_home_context(w as f32, h as f32, true, false);
            let area = home::home_layout(w as f32, h as f32).area;
            let frame = shell.render_home(&theme, &mut fonts, w as f32, h as f32);
            paint_home_preview(&mut canvas, &frame, area, 1.);
            let home_canvas = canvas.pixmap.clone();
            paint_preview_taskbar(&mut canvas, &mut shell, &mut fonts, &theme, w, h);
            let wallpaper = wallpaper_surface.pixmap;
            write_recent_preview(&mut shell, &mut fonts, &theme, &wallpaper, name, w, h);
            paint_preview_bars(&mut canvas, &mut shell, &mut fonts, &theme, w, h);
            canvas
                .pixmap
                .save_png(format!(
                    "target/visual-audit/materialand-tablet-{name}-{w}-home.png"
                ))
                .unwrap();
            shell.set_calendar_open(true);
            let calendar = shell.render_calendar(&theme, &mut fonts, w as f32, h as f32, None);
            let mut calendar_canvas = Surface {
                pixmap: canvas.pixmap.clone(),
            };
            let surface = &shell.calendar_layer.as_ref().unwrap().surface;
            for (layer, alpha) in &calendar.pieces {
                paint_preview_layer(
                    &mut calendar_canvas,
                    layer,
                    *alpha,
                    (surface.width(), surface.pixmap.height()),
                );
            }
            calendar_canvas
                .pixmap
                .save_png(format!(
                    "target/visual-audit/materialand-tablet-{name}-{w}-calendar.png"
                ))
                .unwrap();
            shell.set_calendar_open(false);
            shell.open_app_menu(apps[0].clone(), (960.0, 650.0).into(), vec![]);
            for selected in 0..2 {
                shell.app_menu.as_mut().unwrap().selected = selected;
                let menu = shell
                    .render_app_menu(&theme, &mut fonts, w as f32, h as f32)
                    .unwrap();
                let surface = &shell.app_menu_layer.as_ref().unwrap().surface;
                let mut menu_canvas = Surface {
                    pixmap: canvas.pixmap.clone(),
                };
                for (layer, alpha) in &menu.pieces {
                    paint_preview_layer(
                        &mut menu_canvas,
                        layer,
                        *alpha,
                        (surface.width(), surface.pixmap.height()),
                    );
                }
                menu_canvas
                    .pixmap
                    .save_png(format!(
                        "target/visual-audit/materialand-tablet-{name}-{w}-app-menu-{selected}.png"
                    ))
                    .unwrap();
            }
            shell.close_app_menu();
            let mut power_canvas = Surface {
                pixmap: canvas.pixmap.clone(),
            };
            let power = shell.render_power_menu(&theme, &mut fonts, w as f32, h as f32, 1.0, None);
            for (i, (layer, alpha)) in power.pieces.iter().enumerate() {
                let size = if i == 0 {
                    (1, 1)
                } else {
                    let surface = &shell.power_layer.as_ref().unwrap().surface;
                    (surface.width(), surface.pixmap.height())
                };
                paint_preview_layer(&mut power_canvas, layer, *alpha, size);
            }
            power_canvas
                .pixmap
                .save_png(format!(
                    "target/visual-audit/materialand-tablet-{name}-{w}-power.png"
                ))
                .unwrap();
            shell.set_launcher_open(true);
            let drawer = launcher_card(w as f32, h as f32);
            let drawer_pad = config::design().launcher.shadow_spread
                + config::design().launcher.shadow_extra_padding;
            let frame = shell.render_launcher(&theme, &mut fonts, w as f32, h as f32, 1.0, None);
            let mut drawer_canvas = Surface {
                pixmap: home_canvas.clone(),
            };
            for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
                let size = if i == 0 {
                    (1, 1)
                } else if i == 1 {
                    (
                        (drawer.w + 2.0 * drawer_pad).ceil() as u32,
                        (drawer.h + 2.0 * drawer_pad).ceil() as u32,
                    )
                } else if layer.source.is_some() {
                    let side = config::design().launcher.tile_size.ceil() as u32;
                    (side, side)
                } else {
                    let surface = &shell.launcher_scrollbar.as_ref().unwrap().surface;
                    (surface.width(), surface.pixmap.height())
                };
                paint_preview_layer(&mut drawer_canvas, layer, *alpha, size);
            }
            paint_preview_bars(&mut drawer_canvas, &mut shell, &mut fonts, &theme, w, h);
            drawer_canvas
                .pixmap
                .save_png(format!(
                    "target/visual-audit/materialand-tablet-{name}-{w}-launcher.png"
                ))
                .unwrap();
            shell.set_launcher_open(false);
            shell.set_quick_settings_open(true);
            let frame = shell.render_quick_settings(
                &theme,
                &mut fonts,
                w as f32,
                h as f32,
                1.0,
                0.6,
                ThemeSpec::default().variant,
                None,
            );
            let mut canvas = Surface {
                pixmap: home_canvas.clone(),
            };
            for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
                let size = if i == 0 {
                    (1, 1)
                } else {
                    let surface = if i >= 3 {
                        &shell.notice_layer.as_ref().unwrap().surface
                    } else {
                        &shell.qs_layer.as_ref().unwrap().surface
                    };
                    (surface.width(), surface.pixmap.height())
                };
                paint_preview_layer(&mut canvas, layer, *alpha, size);
            }
            paint_preview_bars(&mut canvas, &mut shell, &mut fonts, &theme, w, h);
            canvas
                .pixmap
                .save_png(format!(
                    "target/visual-audit/materialand-tablet-{name}-{w}-shade.png"
                ))
                .unwrap();
            for page in ["notifications", "style", "wifi", "bluetooth"] {
                shell.notifications_open = page == "notifications";
                shell.appearance_page = page == "style";
                shell.connection_page = match page {
                    "wifi" => Some(QuickAction::Wifi),
                    "bluetooth" => Some(QuickAction::Bluetooth),
                    _ => None,
                };
                let frame = shell.render_quick_settings(
                    &theme,
                    &mut fonts,
                    w as f32,
                    h as f32,
                    1.0,
                    0.6,
                    ThemeSpec::default().variant,
                    None,
                );
                let mut canvas = Surface {
                    pixmap: home_canvas.clone(),
                };
                for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
                    let size = if i == 0 {
                        (1, 1)
                    } else {
                        let surface = if i >= 3 {
                            &shell.notice_layer.as_ref().unwrap().surface
                        } else {
                            &shell.qs_layer.as_ref().unwrap().surface
                        };
                        (surface.width(), surface.pixmap.height())
                    };
                    paint_preview_layer(&mut canvas, layer, *alpha, size);
                }
                paint_preview_bars(&mut canvas, &mut shell, &mut fonts, &theme, w, h);
                canvas
                    .pixmap
                    .save_png(format!(
                        "target/visual-audit/materialand-tablet-{name}-{w}-{page}.png"
                    ))
                    .unwrap();
            }
        }
    }
}

fn write_recent_preview(
    shell: &mut Shell,
    fonts: &mut Fonts,
    theme: &Theme,
    wallpaper: &tiny_skia::Pixmap,
    name: &str,
    w: u32,
    h: u32,
) {
    let mut canvas = Surface::new(w, h);
    canvas.blit(
        &Surface {
            pixmap: wallpaper.clone(),
        },
        SkTransform::identity(),
        1.0,
        None,
    );
    let d = &config::design().overview;
    canvas.fill_round_rect(
        0.0,
        0.0,
        w as f32,
        h as f32,
        0.0,
        Theme::with_alpha(theme.scrim, d.scrim_alpha),
    );
    let overview = crate::desktop::overview::Overview::default();
    let size = overview.card_size(w as f32, h as f32);
    let header = shell.overview_header(theme, fonts, w as f32, "");
    canvas.blit(
        &raster(header, w, d.header_height.ceil() as u32),
        SkTransform::identity(),
        1.0,
        None,
    );
    for (index, title) in ["Browser", "Terminal", "Files", "Music", "Mail", "Code"]
        .into_iter()
        .enumerate()
    {
        let r = overview.card(w as f32, h as f32, index);
        let mut card = shell.paint_recent_card(
            theme,
            fonts,
            &crate::desktop::WindowMeta {
                title: title.into(),
                app_id: title.to_lowercase(),
            },
            size,
            None,
            index == 0,
        );
        fonts.draw_text_centered(
            &mut card,
            (size.0 / 2.0, d.app_header_height + size.1 / 2.0),
            TextStyle::title_medium(),
            "Preview client",
            theme.on_surface_variant,
        );
        let scale = r.w / size.0;
        canvas.blit(
            &card,
            SkTransform::from_scale(scale, scale)
                .post_translate(r.x, r.y - d.app_header_height * scale),
            1.0,
            None,
        );
    }
    shell.sync_home_context(w as f32, h as f32, false, true);
    shell.dock_motion = Default::default();
    paint_preview_taskbar(&mut canvas, shell, fonts, theme, w, h);
    shell.sync_home_context(w as f32, h as f32, true, false);
    shell.home_visibility.finish();
    shell.taskbar_surface.finish();
    shell.dock_motion = Default::default();
    paint_preview_bars(&mut canvas, shell, fonts, theme, w, h);
    canvas
        .pixmap
        .save_png(format!(
            "target/visual-audit/materialand-tablet-{name}-{w}-recents.png"
        ))
        .unwrap();
}

fn shade_preview_size(shell: &Shell, layer: &LayerFrame, w: f32, h: f32) -> (u32, u32) {
    if let Some(size) = Surface::preview_buffer_size(&mut layer.buffer.clone()) {
        return size;
    }
    if layer.source.is_none() {
        return (1, 1);
    }
    let surface = if shade_split(w) && layer.loc.x >= f64::from(notification_panel(w, h).x) {
        &shell.notice_layer.as_ref().unwrap().surface
    } else if android_mode()
        && (!shell.notifications_open || shade_split(w))
        && layer.loc.x as f32 > quick_settings_rect(w, h).x + 1.
    {
        // Sliders and tile buffers are cropped vertically while scrolling
        // or revealing. Their source spans the entire native raster width.
        let width = layer.source.unwrap().w.ceil().max(1.) as u32;
        let mut height = 0;
        layer
            .buffer
            .clone()
            .render()
            .draw::<_, ()>(|pixels| {
                height = pixels.len() as u32 / (width * 4);
                Ok(vec![])
            })
            .unwrap();
        return (width, height);
    } else {
        &shell.qs_layer.as_ref().unwrap().surface
    };
    (surface.width(), surface.pixmap.height())
}

fn paint_home_preview(canvas: &mut Surface, frame: &OverlayFrame, area: RectF, opacity: f32) {
    for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
        let size = if i == 0 {
            let fixed = layer.source.unwrap_or(area);
            (fixed.w.ceil() as u32, fixed.h.ceil() as u32)
        } else if let Some(full) = layer.source {
            (0, full.h.round().max(1.) as u32)
        } else {
            let side = (config::design()
                .home
                .page_dot_radius
                .min(config::design().home.nav_height * 0.5)
                * 2.)
                .ceil()
                .max(1.) as u32;
            (side, side)
        };
        paint_preview_layer(canvas, layer, *alpha * opacity, size);
    }
}

fn paint_preview_layer(canvas: &mut Surface, layer: &LayerFrame, alpha: f32, size: (u32, u32)) {
    let image = raster(layer.buffer.clone(), size.0, size.1);
    let source = layer.source.unwrap_or(RectF {
        x: 0.0,
        y: 0.0,
        w: image.width() as f32,
        h: image.pixmap.height() as f32,
    });
    let (w, h) = layer
        .size
        .map(|s| (s.w as f32, s.h as f32))
        .unwrap_or((source.w, source.h));
    let (sx, sy) = (w / source.w, h / source.h);
    let (x, y) = (layer.loc.x as f32, layer.loc.y as f32);
    let clip = round_rect_path(x, y, w, h, 0.0);
    // CPU reference for the same screen-space GPU contour. Keep the crop and
    // corner masks independent so scrolled content cannot refill the corners.
    if let Some(round) = layer.rounded {
        let mut piece = Surface::new(canvas.width(), canvas.pixmap.height());
        piece.blit(
            &image,
            SkTransform::from_scale(sx, sy).post_translate(x - source.x * sx, y - source.y * sy),
            alpha,
            Some(&clip),
        );
        let contour = round_rect_path(
            round.rect.x,
            round.rect.y,
            round.rect.w,
            round.rect.h,
            round.radius,
        );
        canvas.blit(&piece, SkTransform::identity(), 1.0, Some(&contour));
    } else {
        canvas.blit(
            &image,
            SkTransform::from_scale(sx, sy).post_translate(x - source.x * sx, y - source.y * sy),
            alpha,
            Some(&clip),
        );
    }
}

fn paint_preview_taskbar(
    canvas: &mut Surface,
    shell: &mut Shell,
    fonts: &mut Fonts,
    theme: &Theme,
    w: u32,
    h: u32,
) {
    if shell.placing_widgets() {
        return;
    }
    // Fixture applications stand in for pinned apps; never change user pins.
    let mut items = vec![DockItem::Launcher];
    if android_mode() {
        items.extend(shell.pinned.iter().cloned().map(DockItem::Launch));
    } else {
        items.extend(shell.apps.iter().take(5).cloned().map(DockItem::Launch));
    }
    shell.sync_dock(w as f32, &items);
    let frame = shell.render_dock(theme, fonts, w as f32, h as f32, &items, None);
    for (layer, alpha) in &frame.pieces {
        // Dock slices are horizontal. Each carries the full source height.
        let source = layer.source.unwrap();
        paint_preview_layer(canvas, layer, *alpha, (0, source.h as u32));
    }
}

fn paint_preview_bars(
    canvas: &mut Surface,
    shell: &mut Shell,
    fonts: &mut Fonts,
    theme: &Theme,
    w: u32,
    h: u32,
) {
    let (buffer, _) = shell.render_statusbar(theme, fonts, w as f32);
    if !shell.placing_widgets() {
        let (handle, loc) = shell.render_navigation_handle(theme, w as f32, h as f32);
        let bounds = shell.navigation_buffer_rect(w as f32, h as f32);
        canvas.blit(
            &raster(handle, bounds.w.ceil() as u32, bounds.h.ceil() as u32),
            SkTransform::from_translate(loc.x as f32, loc.y as f32),
            1.0,
            None,
        );
    }
    canvas.blit(
        &raster(buffer, w, config::design().statusbar.height.ceil() as u32),
        SkTransform::identity(),
        1.0,
        None,
    );
}

#[test]
#[ignore = "writes the actual installed app catalog for local icon review"]
fn write_installed_icons_preview() {
    let apps = crate::config::scan_apps();
    let mut selected: Vec<_> = apps
        .iter()
        .filter(|a| {
            let n = a.name.to_lowercase();
            n.contains("firefox")
                || n.contains("cursor")
                || n.contains("code")
                || n.contains("terminal")
        })
        .cloned()
        .collect();
    for app in apps {
        if selected.len() >= 32 {
            break;
        }
        if !selected.iter().any(|a| a.identity() == app.identity()) {
            selected.push(app);
        }
    }
    let mut shell = Shell::new(selected, ThemeSpec::default());
    shell.set_reduce_motion(true);
    shell.set_launcher_open(true);
    let loaded = shell
        .apps
        .iter()
        .filter(|a| shell.app_icons.get(&a.icon).is_some())
        .count();
    println!(
        "Loaded original icons for {loaded}/{} installed apps",
        shell.apps.len()
    );
    assert!(loaded > 0);
    for app in &shell.apps {
        if app.name.to_lowercase().contains("firefox") || app.name.to_lowercase().contains("cursor")
        {
            assert!(
                shell.app_icons.get(&app.icon).is_some(),
                "missing installed icon: {} ({})",
                app.name,
                app.icon
            );
        }
    }
    let mut fonts = Fonts::load().unwrap();
    let theme = ThemeSpec::default().light();
    let (w, h) = (1920u32, 1080u32);
    let frame = shell.render_launcher(&theme, &mut fonts, w as f32, h as f32, 1.0, None);
    let mut canvas = Surface::new(w, h);
    canvas.clear(theme.surface_container_low);
    for (i, (layer, alpha)) in frame.pieces.iter().enumerate() {
        let size = if i == 0 {
            (1, 1)
        } else if i == 1 {
            let s = &shell.launcher_layer.as_ref().unwrap().surface;
            (s.width(), s.pixmap.height())
        } else if i == frame.pieces.len() - 1
            && launcher_scroll_max(w as f32, h as f32, shell.apps.len()) > 0.0
        {
            let s = &shell.launcher_scrollbar.as_ref().unwrap().surface;
            (s.width(), s.pixmap.height())
        } else {
            let size = config::design().launcher.tile_size.ceil() as u32;
            (size, size)
        };
        paint_preview_layer(&mut canvas, layer, *alpha, size);
    }
    paint_preview_bars(&mut canvas, &mut shell, &mut fonts, &theme, w, h);
    std::fs::create_dir_all("target/visual-audit").unwrap();
    canvas
        .pixmap
        .save_png("target/visual-audit/installed-app-icons.png")
        .unwrap();
    let mut identities = Surface::new(1920, 1080);
    identities.clear(theme.surface);
    for (index, app) in shell.apps.iter().take(8).enumerate() {
        let meta = crate::desktop::WindowMeta {
            title: app.name.clone(),
            app_id: app.desktop_app_id().unwrap_or(&app.name).to_owned(),
        };
        let x = 20.0 + (index % 4) as f32 * 315.0;
        let y = 20.0 + (index / 4) as f32 * 390.0;
        shell.draw_launcher_tile(&mut identities, &mut fonts, &theme, app, (x, y), 1.0, false);
        let card = shell.paint_recent_card(&theme, &mut fonts, &meta, (280.0, 160.0), None, false);
        identities.blit(&card, SkTransform::from_translate(x, y + 130.0), 1.0, None);
    }
    identities
        .pixmap
        .save_png("target/visual-audit/installed-app-identities.png")
        .unwrap();
}

fn set_tablet_preview_state(shell: &mut Shell) {
    shell.clock = "14:32".into();
    shell.brightness_available = true;
    shell.night_light_available = true;
    shell.notifications = crate::notifications::Snapshot {
        available: true,
        revision: 1,
        items: vec![
            crate::notifications::Notice {
                id: 1,
                app: "Photos".into(),
                summary: "Your photos are ready".into(),
                body: "12 photos added to Weekend.".into(),
                ..Default::default()
            },
            crate::notifications::Notice {
                id: 2,
                app: "Calendar".into(),
                summary: "Coffee with Robin".into(),
                body: "Today, 15:00–16:00".into(),
                ..Default::default()
            },
            crate::notifications::Notice {
                id: 3,
                app: "Messages".into(),
                summary: "Sam".into(),
                body: "Are we still on for this weekend?".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    shell.set_system_status(crate::system::Status {
        battery: Some(crate::system::Battery {
            percent: 67,
            charging: false,
            plugged: false,
        }),
        wifi: crate::system::Radio {
            available: true,
            enabled: true,
            label: "Home Wi-Fi".into(),
            busy: false,
        },
        bluetooth: crate::system::Radio {
            available: true,
            enabled: true,
            label: "1 connected".into(),
            busy: false,
        },
        networks: vec![
            crate::system::WifiNetwork {
                ssid: "Home Wi-Fi".into(),
                signal: 92,
                secure: true,
                active: true,
            },
            crate::system::WifiNetwork {
                ssid: "Guest network with a deliberately long display name".into(),
                signal: 68,
                secure: true,
                active: false,
            },
        ],
        devices: vec![crate::system::BluetoothDevice {
            path: "/fixture/headphones".into(),
            name: "Headphones".into(),
            connected: true,
        }],
        ..Default::default()
    });
    shell.calendar.now.year = 2026;
    shell.calendar.now.month = 11;
    shell.calendar.now.day = 4;
    shell.calendar.now.weekday = 2;
    shell.calendar.now.hour = 14;
    shell.calendar.now.minute = 32;
    shell.calendar.now.second = 0;
    shell.calendar.now.zone = "UTC".into();
}

pub(super) fn tablet_preview_apps() -> Vec<AppEntry> {
    [
        ("Browser", "public"),
        ("Terminal", "terminal"),
        ("Code", "code"),
        ("Files", "folder"),
        ("Music", "music_note"),
        ("Photos", "photo"),
        ("Mail", "mail"),
        ("Calculator", "calculate"),
        ("Settings", "settings"),
        ("Calendar", "calendar_month"),
        ("Notes", "description"),
        ("Videos", "movie"),
        ("Maps", "map"),
        ("Clock", "schedule"),
        ("Contacts", "person"),
        ("Camera", "photo_camera"),
        ("Downloads", "download"),
        ("Documents", "description"),
        ("Messages", "chat"),
        ("Recorder", "mic"),
        ("Help", "help"),
        ("System monitor", "monitor"),
        ("Paint", "palette"),
        ("Archive manager", "folder"),
        ("Remote desktop", "computer"),
        ("Text editor", "edit"),
        ("Passwords", "lock"),
        ("Weather", "cloud"),
        ("Reader", "menu_book"),
        ("Software", "apps"),
        ("Connections", "wifi"),
        ("Accessibility", "accessibility"),
    ]
    .into_iter()
    .map(|(name, icon)| AppEntry {
        name: name.into(),
        exec: "/bin/true".into(),
        icon: icon.into(),
        terminal: false,
        actions: Default::default(),
        search_terms: Default::default(),
        desktop_id: None,
        desktop_file: Some(format!("/applications/{name}.desktop").into()),
    })
    .collect()
}

/// Check the actual layer buffers at Full HD. The fixture never reads the
/// user's desktop files, palette, home shortcuts or installed application icons.
#[test]
fn launcher_full_hd_visual_regression() {
    // Installing a Smart Dock profile is process-wide. Keep other tests isolated.
    const CHILD: &str = "MATERIALAND_LAUNCHER_FIXTURE";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(std::thread::current().name().unwrap())
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let _ = config::design();
    config::install_design(config::Design::smart_dock_fixture());
    let mut fonts = Fonts::load().unwrap();
    let mut apps = tablet_preview_apps();
    for (name, glyph) in [
        ("Audio editor", "music_note"),
        ("Audio recorder", "mic"),
        ("Audio player", "headphones"),
        ("Audio mixer", "tune"),
    ] {
        let mut entry = apps[0].clone();
        entry.name = name.into();
        entry.icon = glyph.into();
        apps.push(entry);
    }
    let spec = ThemeSpec::default();
    let mut shell = Shell::new_pending_icons(apps, spec);
    shell.set_reduce_motion(true);
    shell.launcher_open = true;
    shell.set_launcher_open(true);
    let (w, h) = (1920., 1080.);
    for (name, theme) in [("light", spec.light()), ("dark", spec.dark())] {
        for (page, query) in [("grid", ""), ("search", "audio"), ("empty", "zzzzx")] {
            shell.clear_launcher_query();
            for c in query.chars() {
                shell.launcher_push(c);
            }
            let frame = shell.render_launcher(&theme, &mut fonts, w, h, 1., None);
            let layout = shell.result_layout(w, h);
            let first = layout.rect(0, 0.);
            let scroll = layout.scroll_max(shell.search_results().len()) > 0.;
            let card = launcher_card(w, h);
            let mut canvas = Surface::new(card.w as u32, card.h as u32);
            canvas.clear(theme.surface_container_highest);
            // The sheet is settled. Every layer is native-size, except the
            // fullscreen scrim, which is outside the preview.
            for (i, (layer, alpha)) in frame.pieces.iter().enumerate().skip(1) {
                let dimensions = |s: &Surface| (s.width(), s.pixmap.height());
                let (width, height) = if i == 1 {
                    dimensions(&shell.launcher_layer.as_ref().unwrap().surface)
                } else if i + 1 == frame.pieces.len() && scroll {
                    dimensions(&shell.launcher_scrollbar.as_ref().unwrap().surface)
                } else {
                    (first.w.ceil() as u32, first.h.ceil() as u32)
                };
                let x = layer.loc.x as f32 - card.x;
                let y = layer.loc.y as f32 - card.y;
                let mut piece = raster(layer.buffer.clone(), width, height);
                if let Some(r) = layer.source {
                    let crop = tiny_skia::IntRect::from_xywh(
                        r.x as i32, r.y as i32, r.w as u32, r.h as u32,
                    )
                    .unwrap();
                    piece.pixmap = piece.pixmap.clone_rect(crop).unwrap();
                }
                canvas.blit(&piece, SkTransform::from_translate(x, y), *alpha, None);
            }
            let check = |x: f32, y: f32, color: Color| {
                let p = canvas
                    .pixmap
                    .pixel((x - card.x) as u32, (y - card.y) as u32)
                    .unwrap();
                let c = color.to_color_u8();
                assert_eq!(
                    (p.red(), p.green(), p.blue()),
                    (c.red(), c.green(), c.blue()),
                    "{name} {page} {x} {y}"
                );
            };
            for (scope, rect) in shell.scope_rects(w, h) {
                check(
                    rect.x + 12.,
                    rect.y + rect.h / 2.,
                    if scope == shell.scope() {
                        theme.primary
                    } else {
                        theme.surface_container_high
                    },
                );
            }
            match page {
                "grid" => {
                    assert_eq!(layout.columns, 4);
                    let fourth = layout.rect(3, 0.);
                    check(fourth.x + 40., fourth.y + 44., theme.primary_fixed);
                }
                "search" => {
                    assert!(shell.search_results().len() >= 5);
                    check(first.x + 8., first.y + 34., theme.secondary_container);
                    check(
                        first.x + 8.,
                        first.y + layout.pitch + 34.,
                        theme.surface_container,
                    );
                }
                _ => {
                    let vp = layout.viewport;
                    check(
                        vp.x + vp.w / 2. - 26.,
                        vp.y + vp.h / 2. - 40.,
                        theme.secondary_container,
                    );
                }
            }
            if std::env::var_os("MATERIALAND_SAVE_PREVIEWS").is_some() {
                std::fs::create_dir_all("target/visual-audit").unwrap();
                canvas
                    .pixmap
                    .save_png(format!("target/visual-audit/launcher-{page}-{name}.png"))
                    .unwrap();
            }
        }
    }
}

mod windows;

mod android_pc;
mod workspace;
