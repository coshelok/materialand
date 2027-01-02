//! Quick-settings layer.
use super::{placement::CardPlacement, *};
impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub fn render_quick_settings(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        win_w: f32,
        win_h: f32,
        progress: f32,
        brightness: f32,
        variant: ColorVariant,
        mask: Option<CircleMask>,
    ) -> OverlayFrame {
        if shade_reveals() && mask.is_none() {
            return self
                .render_tablet_shade(theme, fonts, win_w, win_h, progress, brightness, variant);
        }
        let p = progress.clamp(0.0, 1.0);
        let rect = quick_settings_rect(win_w, win_h);
        let pad = crate::config::design().shadow.padding;
        let layer_w = (rect.w + 2.0 * pad).ceil() as u32;
        let layer_h = (rect.h + 2.0 * pad).ceil() as u32;
        let loc_x = rect.x as f64 - pad as f64;
        let loc_y = rect.y as f64 - pad as f64;
        let (scale, scale_tx, scale_ty) = self
            .quick_settings_placement(win_w, win_h, progress)
            .buffer_transform(pad);

        let separate_tiles = smart_dock()
            && mask.is_none()
            && !self.notifications_open
            && self.connection_page.is_none()
            && !self.appearance_page
            && self.system_status.error.is_none();
        let stable = separate_tiles
            || (self.switches.iter().all(|s| s.settled())
                && !self
                    .press
                    .keys()
                    .any(|k| matches!(k, PressKey::Tile(_) | PressKey::Chip(_))));
        let mut key = KeyHash::new()
            .u32(layer_w)
            .u32(layer_h)
            .u64(theme.cache_key())
            .str(self.appearance_error.as_deref().unwrap_or(""))
            .bool(separate_tiles);
        if !separate_tiles {
            key = key
                .str(&self.clock)
                .str(&self.calendar.now.date_text())
                .u64(self.status_revision)
                .u64(self.media_revision)
                .f32(self.shade_scroll)
                .u64(self.notifications.revision)
                .bool(self.notifications_open)
                .bool(self.appearance_page)
                .bool(self.using_system_palette)
                .u32(
                    self.connection_page
                        .map_or(0, |p| quick_action_index(p) as u32 + 1),
                )
                .str(variant.name())
                .bool(self.brightness_available)
                .bool(self.brightness_error)
                .bool(self.night_light_available)
                .f32(brightness);
            for s in &self.switches {
                key = key.f32(s.value());
            }
        }
        let key = key.finish();

        let cached_ok = mask.is_none() && stable && self.qs_layer.select(key);
        let fresh = if cached_ok {
            None
        } else {
            let mut layer = Surface::new(layer_w, layer_h);
            self.paint_quick_settings(
                &mut layer,
                fonts,
                theme,
                rect,
                brightness,
                variant,
                shade_split(win_w),
                separate_tiles,
            );
            let buffer = layer.to_memory_buffer();
            if mask.is_none() && stable {
                self.qs_layer.store(CachedLayer {
                    key,
                    surface: layer,
                    buffer,
                });
                None
            } else {
                Some(CachedLayer {
                    key,
                    surface: layer,
                    buffer,
                })
            }
        };
        let cached = fresh
            .as_ref()
            .or(self.qs_layer.as_ref())
            .expect("just built");

        if let Some(mask) = mask {
            // Radial reveal: CPU composite + circle clip.
            let mut s = Surface::new(layer_w, layer_h);
            let transform =
                SkTransform::from_scale(scale, scale).post_translate(scale_tx, scale_ty);
            s.blit(&cached.surface, transform, 1.0, None);
            let (buffer, loc) = masked_from(
                &s,
                Some(mask),
                &s.to_memory_buffer(),
                Point::from((loc_x, loc_y)),
            );
            return OverlayFrame::single(buffer, loc, None, p);
        }

        let mut frame = OverlayFrame::single(
            cached.buffer.clone(),
            Point::from((loc_x + scale_tx as f64, loc_y + scale_ty as f64)),
            Some(Size::from((
                (layer_w as f32 * scale).round() as i32,
                (layer_h as f32 * scale).round() as i32,
            ))),
            p,
        );
        if separate_tiles {
            let placement = self.quick_settings_placement(win_w, win_h, progress);
            self.append_control_tiles(&mut frame, fonts, theme, placement, brightness, p);
        }
        if shade_reveals() {
            let key = theme.cache_key();
            if !self.shade_backdrop.select(key) {
                let mut surface = Surface::new(1, 1);
                surface.clear(theme.surface_container_low);
                let buffer = surface.to_memory_buffer();
                self.shade_backdrop.store(CachedLayer {
                    key,
                    surface,
                    buffer,
                });
            }
            frame.pieces.insert(
                0,
                (
                    LayerFrame {
                        rounded: None,
                        source: None,
                        buffer: self.shade_backdrop.as_ref().unwrap().buffer.clone(),
                        loc: (
                            0.0,
                            f64::from(
                                self.quick_settings_placement(win_w, win_h, progress)
                                    .target
                                    .y,
                            ),
                        )
                            .into(),
                        size: Some((win_w.ceil() as i32, rect.h.ceil() as i32).into()),
                    },
                    p,
                ),
            );
        }
        frame
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_quick_settings(
        &mut self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        rect: RectF,
        brightness: f32,
        variant: ColorVariant,
        dual_column: bool,
        separate_tiles: bool,
    ) {
        let design = crate::config::design();
        let pad = design.shadow.padding;
        if !shade_reveals() {
            layer.shadow_round_rect(
                pad,
                pad,
                rect.w,
                rect.h,
                design.shape.extra_large,
                design.shadow.spread,
                theme.shadow,
            );
        }
        if android_mode() && shade_reveals() {
            // The GPU crops to the rounded contour, including at rest.
            layer.clear(theme.surface_container_low);
        } else if android_mode()
            || !dual_column
            || self.connection_page.is_some()
            || self.appearance_page
        {
            layer.fill_round_rect(
                pad,
                pad,
                rect.w,
                rect.h,
                if shade_reveals() {
                    0.0
                } else {
                    design.shape.extra_large
                },
                theme.surface_container_low,
            );
        }
        if android_mode() {
            self.paint_control_header(layer, fonts, theme, rect, dual_column);
        } else {
            let clock_style = if tablet_mode()
                && !self.notifications_open
                && self.connection_page.is_none()
                && !self.appearance_page
            {
                TextStyle {
                    size: design.shade.clock_size,
                    line_height: design.shade.clock_line_height,
                    ..TextStyle::headline_small()
                }
            } else {
                TextStyle::headline_small()
            };
            let heading = fit_text(
                fonts,
                clock_style,
                if self.appearance_page {
                    "Style"
                } else if self.notifications_open {
                    "Notifications"
                } else if tablet_mode() && self.connection_page.is_none() {
                    &self.clock
                } else if self.connection_page == Some(QuickAction::Wifi) {
                    "Wi-Fi"
                } else if self.connection_page == Some(QuickAction::Bluetooth) {
                    "Bluetooth"
                } else if self.connection_page == Some(QuickAction::Sound) {
                    "Audio output"
                } else {
                    "Quick settings"
                },
                rect.w
                    - 2.0 * design.quick_settings.padding
                    - 3.0 * design.shade.header_button_width,
            );
            fonts.draw_text_role(
                layer,
                pad + design.quick_settings.padding,
                pad + design.quick_settings.title_y,
                clock_style,
                &heading,
                theme.on_surface,
            );
            let date = self.calendar.now.date_text();
            let subtitle_y = self.appearance_status_rect(rect, dual_column).y - rect.y;
            let subtitle = self
                .appearance_error
                .as_deref()
                .unwrap_or(if self.appearance_page {
                    "Wallpaper & style"
                } else if self.notifications_open {
                    "App updates"
                } else if self.connection_page == Some(QuickAction::Sound) {
                    "Choose the default playback device"
                } else if tablet_mode() && self.connection_page.is_none() {
                    &date
                } else {
                    "Connections, appearance & display"
                });
            let subtitle = fit_text(
                fonts,
                TextStyle::body_small(),
                subtitle,
                rect.w
                    - 2.0 * design.quick_settings.padding
                    - if self.appearance_error.is_some() {
                        64.0
                    } else {
                        0.0
                    },
            );
            fonts.draw_text_role(
                layer,
                pad + design.quick_settings.padding,
                pad + subtitle_y,
                TextStyle::body_small(),
                &subtitle,
                if self.appearance_error.is_some() {
                    theme.error
                } else {
                    theme.on_surface_variant
                },
            );
            if self.appearance_error.is_some() {
                fonts.draw_text_role(
                    layer,
                    pad + rect.w - design.quick_settings.padding - 48.0,
                    pad + subtitle_y,
                    TextStyle::body_small(),
                    "Retry",
                    theme.primary,
                );
            }

            if self.notifications_open || self.connection_page.is_some() || self.appearance_page {
                fonts.draw_icon_centered(
                    layer,
                    pad + rect.w - 2.5 * design.shade.header_button_width,
                    pad + 32.0,
                    "arrow_back",
                    config::design().statusbar.icon_size,
                    theme.on_surface,
                );
            }
            fonts.draw_icon_centered(
                layer,
                pad + rect.w - 0.5 * design.shade.header_button_width,
                pad + 32.0,
                "power_settings_new",
                22.0,
                theme.on_surface,
            );
            fonts.draw_icon_centered(
                layer,
                pad + rect.w - 1.5 * design.shade.header_button_width,
                pad + 32.0,
                "schedule",
                22.0,
                theme.on_surface,
            );
        }
        // The entire body is made of independent textures in this mode.
        // Avoid allocating a transparent panel and computing two masks for it.
        if separate_tiles && (!android_mode() || self.system_status.error.is_none()) {
            return;
        }
        if self.notifications_open {
            self.paint_notifications(layer, fonts, theme, rect, pad);
            return;
        }
        if self.connection_page.is_some() {
            self.paint_connections(layer, fonts, theme, rect, pad);
            return;
        }
        if tablet_mode() && !android_mode() && !self.appearance_page {
            self.paint_shade_brightness(layer, fonts, theme, rect, pad, brightness);
        }
        if self.appearance_page && tablet_mode() && !android_mode() {
            let description = fit_text(
                fonts,
                TextStyle::body_large(),
                ui("Colors from your wallpaper", "Цвета обоев"),
                rect.w - 2.0 * design.quick_settings.padding,
            );
            fonts.draw_text_role(
                layer,
                pad + design.quick_settings.padding,
                pad + design.shade.brightness_y,
                TextStyle::body_large(),
                &description,
                theme.on_surface_variant,
            );
        }

        // The native shade already clips the scrolling texture on the GPU.
        // On the unscrolled Style page, paint into it directly. The header
        // ends before the first control, so no intermediate mask is needed.
        let direct =
            android_mode() && shade_reveals() && self.appearance_page && self.shade_scroll == 0.;
        let mut scratch =
            (!direct).then(|| Surface::new(layer.pixmap.width(), layer.pixmap.height()));
        let body = scratch.as_mut().unwrap_or(layer);
        if !self.appearance_page {
            if self.tile_inset() > 0. {
                let r = self.player_rect(
                    RectF {
                        x: pad,
                        y: pad,
                        ..rect
                    },
                    quick_tiles_top(),
                    self.shade_scroll,
                );
                self.paint_player(body, fonts, theme, r);
            }
            for (icon, label, action) in tiles().filter(|_| !separate_tiles) {
                let i = quick_action_index(action);
                let Some(tile) = quick_setting_tile(rect, action) else {
                    continue;
                };
                // The painter and input share the final tile geometry.
                let x = tile.x - rect.x + pad;
                let y = tile.y - rect.y + pad - self.shade_scroll + self.tile_inset();
                if tablet_mode() {
                    self.paint_android_tile(
                        body,
                        fonts,
                        theme,
                        RectF {
                            x,
                            y,
                            w: tile.w,
                            h: tile.h,
                        },
                        action,
                        label,
                        icon,
                        i,
                        brightness,
                    );
                    continue;
                }
                self.paint_desktop_tile(
                    body,
                    fonts,
                    theme,
                    RectF { x, y, ..tile },
                    i,
                    (icon, label, action),
                    brightness,
                    (0.0, 0.0),
                );
            }

            if !smart_dock() && !separate_tiles {
                let button = shade_style_button(rect);
                let x = button.x - rect.x + pad;
                let y = button.y - rect.y + pad - self.shade_scroll;
                if android_mode() {
                    self.paint_control_tile(
                        body,
                        fonts,
                        theme,
                        RectF { x, y, ..button },
                        None,
                        ui("Style", "Стиль"),
                        "palette",
                    );
                } else {
                    body.fill_round_rect(
                        x,
                        y,
                        button.w,
                        button.h,
                        button.h / 2.0,
                        theme.surface_container_high,
                    );
                    fonts.draw_icon_centered(
                        body,
                        x + 28.0,
                        y + button.h / 2.0,
                        "palette",
                        22.0,
                        theme.on_surface_variant,
                    );
                    let label = fit_text(
                        fonts,
                        TextStyle {
                            size: 20.0,
                            line_height: 28.0,
                            ..TextStyle::title_small()
                        },
                        "Wallpaper & style",
                        button.w - 96.0,
                    );
                    fonts.draw_text_role(
                        body,
                        x + 56.0,
                        y + (button.h - 28.0) / 2.0,
                        TextStyle {
                            size: 20.0,
                            line_height: 28.0,
                            ..TextStyle::title_small()
                        },
                        &label,
                        theme.on_surface,
                    );
                    fonts.draw_icon_centered(
                        body,
                        x + button.w - 24.0,
                        y + button.h / 2.0,
                        "chevron_right",
                        22.0,
                        theme.on_surface_variant,
                    );
                }
            }
        } else {
            if android_mode() {
                self.paint_styles(body, fonts, theme, rect, pad);
            }
            let imported = android_mode() && self.using_system_palette;
            let heading = if imported {
                ui(
                    "Choose a local palette to replace system colors",
                    "Выберите палитру вместо системных цветов",
                )
            } else {
                ui("Color palette", "Палитра цветов")
            };
            let heading = fit_text(
                fonts,
                TextStyle::title_medium(),
                heading,
                rect.w - 2. * design.quick_settings.padding,
            );
            fonts.draw_text_role(
                body,
                pad + design.quick_settings.padding,
                pad + palette_top(rect.w)
                    - design.quick_settings.palette_title_gap
                    - self.shade_scroll,
                TextStyle::title_medium(),
                &heading,
                theme.on_surface,
            );
            let swatches = *self.swatches(theme.is_dark);
            for (i, variant_i) in VARIANTS.iter().enumerate() {
                let chip = palette_chip_rect_in(rect, i);

                let key = PressKey::Chip(i);
                let scale = if android_mode() {
                    1.
                } else {
                    self.press_scale(key)
                };
                let cw = chip.w * scale;
                let ch = chip.h * scale;
                let x = chip.x - rect.x + pad + (chip.w - cw) / 2.0;
                let y = chip.y - rect.y + pad + (chip.h - ch) / 2.0 - self.shade_scroll;
                let selected = !imported && *variant_i == variant;
                let (fill, on) = if selected {
                    (theme.secondary_container, theme.on_secondary_container)
                } else {
                    (theme.surface_container_high, theme.on_surface_variant)
                };
                body.fill_round_rect(x, y, cw, ch, ch / 2.0, fill);
                if selected {
                    body.stroke_round_rect(
                        x + 1.0,
                        y + 1.0,
                        cw - 2.0,
                        ch - 2.0,
                        ch / 2.0,
                        design.quick_settings.chip_outline_width,
                        Theme::with_alpha(theme.primary, design.quick_settings.chip_outline_alpha),
                    );
                }
                let (a, b, c) = swatches[i];
                let cy = y + ch / 2.0;
                // Compress the colour samples before shortening the label.
                // Keep the text origin fixed when the selection changes.
                let q = &design.quick_settings;
                let sample_scale = if android_mode() {
                    (cw / 286.).clamp(0.45, 1.)
                } else {
                    1.
                };
                let label_x = q.chip_label_x * sample_scale;
                let style = if android_mode() && cw < 190. {
                    material::label()
                } else {
                    material::body()
                };
                body.circle(
                    x + q.swatch_first_x * sample_scale,
                    cy,
                    q.swatch_radius * sample_scale,
                    a,
                );
                body.circle(
                    x + q.swatch_first_x * sample_scale + q.swatch_gap * sample_scale,
                    cy,
                    q.swatch_radius * sample_scale,
                    b,
                );
                body.circle(
                    x + q.swatch_first_x * sample_scale + 2.0 * q.swatch_gap * sample_scale,
                    cy,
                    q.swatch_radius * sample_scale,
                    c,
                );
                let name = fit_text(
                    fonts,
                    style,
                    if android::russian() {
                        match variant_i {
                            ColorVariant::TonalSpot => "Пастель",
                            ColorVariant::Vibrant => "Яркая",
                            ColorVariant::Expressive => "Контраст",
                            ColorVariant::Content => "Гармония",
                            ColorVariant::Fidelity => "Точная",
                            ColorVariant::Rainbow => "Радуга",
                            ColorVariant::FruitSalad => "Фрукты",
                            ColorVariant::Neutral => "Спокойная",
                            ColorVariant::Monochrome => "Моно",
                        }
                    } else {
                        variant_i.name()
                    },
                    (cw - label_x
                        - if android_mode() && !selected {
                            14.
                        } else {
                            q.chip_label_padding
                        })
                    .max(1.),
                );
                fonts.draw_text_role(
                    body,
                    x + label_x,
                    cy - style.line_height / 2.0,
                    style,
                    &name,
                    on,
                );
                if selected {
                    fonts.draw_icon_centered(
                        body,
                        x + cw - 22.0,
                        cy,
                        "check_circle",
                        20.0,
                        theme.primary,
                    );
                }
                if !android_mode() {
                    let clip = round_rect_path(x, y, cw, ch, ch / 2.0);
                    self.draw_ripple(body, key, &clip, on);
                }
            }
        }
        if let Some(body) = scratch {
            let body_top = if self.appearance_page {
                controls_header(rect, true)
            } else {
                quick_tiles_top()
            };
            let viewport = round_rect_path(
                pad,
                pad + body_top,
                rect.w,
                (rect.h - body_top).max(1.0),
                0.0,
            );
            let rounded =
                round_rect_path(pad, pad, rect.w, rect.h, config::design().shape.extra_large);
            layer.blit_intersection(&body, &[&viewport, &rounded]);
        }
        let battery = self
            .system_status
            .battery
            .as_ref()
            .map(|b| {
                format!(
                    "{}% · {}",
                    b.percent,
                    if b.charging {
                        "Charging"
                    } else if b.plugged {
                        "Plugged in"
                    } else {
                        "On battery"
                    }
                )
            })
            .unwrap_or_else(|| "Battery unavailable".into());
        if tablet_mode() && !android_mode() && !self.appearance_page {
            fonts.draw_text_role(
                layer,
                pad + design.quick_settings.padding,
                pad + design.shade.brightness_y - TextStyle::label_medium().line_height - 4.0,
                TextStyle::label_medium(),
                &battery,
                theme.on_surface_variant,
            );
        }
        if let Some(error) = &self.system_status.error {
            let text = fit_text(
                fonts,
                TextStyle::body_small(),
                error,
                rect.w - 2.0 * design.quick_settings.padding,
            );
            fonts.draw_text_role(
                layer,
                pad + design.quick_settings.padding,
                pad + rect.h - 22.0,
                TextStyle::body_small(),
                &text,
                theme.error,
            );
        }
    }
}

pub(super) fn tiles() -> impl Iterator<Item = (&'static str, &'static str, QuickAction)> {
    let extra = [
        (
            "notifications_paused",
            ui("Do not disturb", "Не беспокоить"),
            QuickAction::Quiet,
        ),
        (
            "animation",
            ui("Reduce motion", "Меньше движения"),
            QuickAction::ReduceMotion,
        ),
    ];
    [
        if android_mode() {
            (
                "dark_mode",
                ui("Dark theme", "Тёмная тема"),
                QuickAction::DarkMode,
            )
        } else {
            ("settings", "Settings", QuickAction::Settings)
        },
        (
            "nightlight",
            ui("Night light", "Ночной свет"),
            QuickAction::NightLight,
        ),
        if smart_dock() || android_mode() {
            (
                "volume_up",
                ui("Audio output", "Аудиовыход"),
                QuickAction::Sound,
            )
        } else {
            ("animation", "Reduce motion", QuickAction::ReduceMotion)
        },
        ("brightness_6", "Brightness", QuickAction::Brightness),
        ("wifi", "Wi-Fi", QuickAction::Wifi),
        ("bluetooth", "Bluetooth", QuickAction::Bluetooth),
    ]
    .into_iter()
    .chain(extra.into_iter().take(if android_mode() { 2 } else { 0 }))
}
impl Shell {
    #[allow(clippy::too_many_arguments)]
    fn paint_desktop_tile(
        &self,
        body: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        tile: RectF,
        i: usize,
        (icon, label, action): (&str, &str, QuickAction),
        brightness: f32,
        offset: (f32, f32),
    ) {
        let design = config::design();
        let (x, y) = (tile.x, tile.y);
        let key = PressKey::Tile(i);
        let squeeze = self.press_scale(key);
        let tw = tile.w * squeeze;
        let th = tile.h * squeeze;
        let tx = x + (tile.w - tw) / 2.0;
        let ty = y + (tile.h - th) / 2.0;
        let t = self.switch_spring(action).clamp(0.0, 1.0);
        let idle = Theme::mix(
            theme.surface_container,
            if i == 1 {
                theme.tertiary_container
            } else {
                theme.secondary_container
            },
            design.quick_settings.tile_tint,
        );
        let fill = Theme::mix(idle, theme.primary_container, t);
        let on = Theme::mix(theme.on_surface, theme.on_primary_container, t);
        // A pressed tile softens from a rounded rectangle into a pill.
        let radius = design.quick_settings.tile_radius
            + design.quick_settings.tile_active_radius_growth * t
            + design.quick_settings.tile_press_radius_growth * (1.0 - squeeze);
        body.fill_round_rect(tx, ty, tw, th, radius, fill);
        body.circle(
            x + design.quick_settings.icon_x,
            y + design.quick_settings.icon_y,
            design.quick_settings.icon_radius,
            Theme::with_alpha(on, design.quick_settings.icon_alpha),
        );
        fonts.draw_icon_centered(
            body,
            x + design.quick_settings.icon_x,
            y + design.quick_settings.icon_y,
            icon,
            design.quick_settings.icon_size * squeeze,
            on,
        );
        let label = fit_text(
            fonts,
            TextStyle::label_large(),
            label,
            tile.w - 2.0 * design.quick_settings.label_x,
        );
        fonts.draw_text_role(
            body,
            x + design.quick_settings.label_x,
            y + design.quick_settings.label_y,
            TextStyle::label_large(),
            &label,
            on,
        );
        let radio = match action {
            QuickAction::Wifi => Some(&self.system_status.wifi),
            QuickAction::Bluetooth => Some(&self.system_status.bluetooth),
            _ => None,
        };
        let status: String = if action == QuickAction::Settings {
            "Open settings".into()
        } else if let Some(radio) = radio {
            if radio.busy {
                "Working…".into()
            } else if !radio.available {
                "Unavailable".into()
            } else {
                radio.label.clone()
            }
        } else if (action == QuickAction::Brightness && !self.brightness_available)
            || (action == QuickAction::NightLight && !self.night_light_available)
        {
            "Unavailable".into()
        } else if action == QuickAction::Sound {
            "Audio output".into()
        } else if action == QuickAction::Brightness && self.brightness_error {
            "Couldn’t change".into()
        } else if action == QuickAction::Brightness {
            format!("{}%", (brightness.clamp(0.0, 1.0) * 100.0).round() as u32)
        } else if t > 0.5 {
            "On".into()
        } else {
            "Off".into()
        };
        let status = fit_text(
            fonts,
            TextStyle::label_medium(),
            &status,
            tile.w - 2.0 * design.quick_settings.label_x,
        );
        fonts.draw_text_role(
            body,
            x + design.quick_settings.label_x,
            y + design.quick_settings.status_y,
            TextStyle::label_medium(),
            &status,
            on,
        );
        if !matches!(
            action,
            QuickAction::Brightness | QuickAction::Settings | QuickAction::Sound
        ) {
            draw_m3_switch(
                body,
                x + tile.w - design.switch.width - design.quick_settings.label_x,
                y + design.quick_settings.switch_y,
                self.switch_spring(action),
                theme,
            );
        }
        if self.press_tile == Some(action) {
            body.fill_round_rect(
                tx,
                ty,
                tw,
                th,
                radius,
                theme.state_layer(on, design.state.pressed),
            );
        }
        if matches!(
            action,
            QuickAction::Wifi | QuickAction::Bluetooth | QuickAction::Sound
        ) {
            fonts.draw_icon_centered(
                body,
                x + tile.w - 24.0,
                y + design.quick_settings.status_y + 8.0,
                "chevron_right",
                20.0,
                on,
            );
        }
        let clip = round_rect_path(tx, ty, tw, th, radius);
        if let Some((cx, cy, r, alpha)) = self.ripple_draw(key).filter(|(_, _, r, _)| *r > 0.5) {
            let mut path = PathBuilder::new();
            path.push_circle(cx - offset.0, cy - offset.1, r);
            if let Some(path) = path.finish() {
                body.fill_path_clipped(&path, &clip, Theme::with_alpha(on, alpha));
            }
        }
    }
}
impl Shell {
    pub(super) fn append_control_tiles(
        &mut self,
        frame: &mut OverlayFrame,
        fonts: &mut Fonts,
        theme: &Theme,
        placement: CardPlacement,
        brightness: f32,
        alpha: f32,
    ) {
        let rect = placement.source;
        let design = config::design();
        let header = controls_header(rect, false);
        let viewport = RectF {
            y: rect.y + header,
            h: (rect.h - header).max(0.0),
            ..rect
        };
        let inset = self.tile_inset();
        if inset > 0. {
            let r = self.player_rect(rect, quick_tiles_top(), self.shade_scroll);
            let buffer = self.player_buffer(fonts, theme, r);
            if let Some(layer) = LayerFrame::clipped(buffer, r, viewport, placement) {
                frame.pieces.push((layer, alpha));
            }
        }
        let theme_key = theme.cache_key();
        let radius = shade_radius();
        let android = android_mode();
        if android {
            let mut slot = shade_style_button(rect);
            slot.y -= self.shade_scroll;
            let key = KeyHash::new()
                .u64(theme_key)
                .f32(slot.w)
                .f32(slot.h)
                .bool(self.hover_tile == Some(ShadeTile::Style))
                .bool(self.focus_tile == Some(ShadeTile::Style))
                .finish();
            if self
                .style_motion
                .tile
                .as_ref()
                .is_none_or(|(old, _)| *old != key)
            {
                let mut raster = Surface::new(slot.w.ceil() as u32, slot.h.ceil() as u32);
                self.paint_control_tile(
                    &mut raster,
                    fonts,
                    theme,
                    RectF {
                        x: 0.,
                        y: 0.,
                        ..slot
                    },
                    None,
                    ui("Style", "Стиль"),
                    "palette",
                );
                self.style_motion.tile = Some((key, raster.to_memory_buffer()));
            }
            let buffer = self.style_motion.tile.as_ref().unwrap().1.clone();
            if let Some(mut layer) = LayerFrame::clipped(buffer, slot, viewport, placement) {
                layer.rounded = Some(RoundedClip {
                    rect: placement.target,
                    radius,
                });
                frame.pieces.push((layer, alpha));
            }
        }
        let position = quick_setting_positions(rect);
        for spec @ (_, _, action) in tiles() {
            let i = quick_action_index(action);
            let Some(mut tile) = position(action) else {
                continue;
            };
            tile.y += inset - self.shade_scroll;
            if tile.bottom() <= viewport.y || tile.y >= viewport.bottom() {
                continue;
            }
            let press = PressKey::Tile(i);
            let mut key = KeyHash::new()
                .u64(theme_key)
                .f32(tile.w)
                .f32(tile.h)
                .f32(self.press_scale(press))
                .f32(self.switch_spring(action))
                .bool(self.press_tile == Some(action));
            let offset = if android {
                key = key
                    .bool(self.hover_tile == Some(ShadeTile::Control(action)))
                    .bool(self.focus_tile == Some(ShadeTile::Control(action)));
                (0., 0.)
            } else {
                (
                    tile.x - rect.x + design.shadow.padding,
                    tile.y - rect.y + design.shadow.padding,
                )
            };
            if let Some((cx, cy, r, a)) = self.ripple_draw(press) {
                key = key.f32(cx - offset.0).f32(cy - offset.1).f32(r).f32(a);
            }
            key = match action {
                QuickAction::Sound => key.u64(self.status_revision),
                QuickAction::Wifi | QuickAction::Bluetooth => {
                    let radio = if action == QuickAction::Wifi {
                        &self.system_status.wifi
                    } else {
                        &self.system_status.bluetooth
                    };
                    key.str(&radio.label)
                        .bool(radio.busy)
                        .bool(radio.available)
                        .u64(self.status_revision)
                }
                QuickAction::Brightness => key
                    .f32(brightness)
                    .bool(self.brightness_available)
                    .bool(self.brightness_error),
                QuickAction::NightLight => key
                    .bool(self.night_light_available)
                    .bool(self.night_light_on),
                QuickAction::Quiet => key.bool(self.notifications.quiet),
                QuickAction::ReduceMotion => key.bool(self.reduce_motion),
                _ => key,
            };
            let key = key.finish();
            if self.desktop_tiles[i]
                .as_ref()
                .is_none_or(|(old, _)| *old != key)
            {
                let mut raster = Surface::new(tile.w.ceil() as u32, tile.h.ceil() as u32);
                let local = RectF {
                    x: 0.,
                    y: 0.,
                    ..tile
                };
                if android {
                    self.paint_control_tile(
                        &mut raster,
                        fonts,
                        theme,
                        local,
                        Some(action),
                        spec.1,
                        spec.0,
                    );
                } else {
                    self.paint_desktop_tile(
                        &mut raster,
                        fonts,
                        theme,
                        local,
                        i,
                        spec,
                        brightness,
                        offset,
                    );
                }
                self.desktop_tiles[i] = Some((key, raster.to_memory_buffer()));
            }
            let buffer = self.desktop_tiles[i].as_ref().unwrap().1.clone();
            if let Some(mut layer) = LayerFrame::clipped(buffer, tile, viewport, placement) {
                if tile.bottom() > rect.bottom() - radius
                    && (tile.x < rect.x + radius || tile.right() > rect.right() - radius)
                {
                    layer.rounded = Some(RoundedClip {
                        rect: placement.target,
                        radius: radius * placement.target.w / rect.w,
                    });
                }
                frame.pieces.push((layer, alpha));
            }
        }
    }
}
