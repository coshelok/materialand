//! Compact Android-style status area, independent of the desktop-mode topbar.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusAction {
    Clock,
    Focus,
    Notifications,
    Wifi,
    Bluetooth,
    Shade,
}
pub fn statusbar_rect(w: f32) -> RectF {
    RectF {
        x: 0.0,
        y: 0.0,
        w: w.max(1.0),
        h: config::design().statusbar.height,
    }
}
pub fn statusbar_button(w: f32, action: StatusAction) -> RectF {
    let d = &config::design().statusbar;
    if smart_dock() {
        let design = config::design();
        let items = &design.smart_dock.tray;
        let width = |key: &str| match key {
            "clock" => d.clock_width,
            "battery" => d.battery_width,
            _ => d.item_width,
        };
        let scale = ((w - 2.0 * d.padding).max(1.0)
            / items.iter().map(|key| width(key)).sum::<f32>().max(1.0))
        .min(1.0);
        let key = match action {
            StatusAction::Focus => "", // Not a Smart Dock tray item.
            StatusAction::Clock => "clock",
            StatusAction::Notifications => "notifications",
            StatusAction::Wifi => "wifi",
            StatusAction::Bluetooth => "bluetooth",
            StatusAction::Shade => "battery",
        };
        let mut x = w - d.padding - items.iter().map(|key| width(key) * scale).sum::<f32>();
        for item in items {
            let size = width(item) * scale;
            if item == key {
                return RectF {
                    x,
                    y: 0.0,
                    w: size,
                    h: d.height,
                };
            }
            x += size;
        }
        return RectF {
            x: w + 256.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        };
    }
    let scale = ((w - 2.0 * d.padding).max(1.0)
        / (d.clock_width + 3.0 * d.item_width + d.battery_width))
        .min(1.0);
    let item = d.item_width * scale;
    let clock = d.clock_width * scale;
    let battery = d.battery_width * scale;
    let (x, width) = match action {
        StatusAction::Clock => (d.padding, clock),
        StatusAction::Notifications if android_mode() && w >= 460. => (
            d.padding + clock,
            (3. * item).min((w - 2. * d.padding - clock - battery - 2. * item).max(item)),
        ),
        StatusAction::Notifications => (d.padding + clock, item),
        StatusAction::Focus => (d.padding + clock + item + 10., 96.),
        StatusAction::Wifi => (w - d.padding - battery - 2.0 * item, item),
        StatusAction::Bluetooth => (w - d.padding - battery - item, item),
        StatusAction::Shade => (w - d.padding - battery, battery),
    };
    RectF {
        x,
        y: 0.0,
        w: width,
        h: d.height,
    }
}
pub fn tray_origin(w: f32, h: f32) -> (f64, f64) {
    let d = config::design();
    (
        (w - tray_width(w)) as f64,
        (h - d.dock.margin - (d.dock.height + d.statusbar.height) / 2.0) as f64,
    )
}
pub fn system_area_hit(w: f32, h: f32, pos: Point<f64, Logical>) -> Option<StatusAction> {
    if smart_dock() {
        let (x, y) = tray_origin(w, h);
        statusbar_hit(tray_width(w), (pos.x - x, pos.y - y).into())
    } else {
        statusbar_hit(w, pos)
    }
}
pub fn statusbar_hit(w: f32, pos: Point<f64, Logical>) -> Option<StatusAction> {
    if (!tablet_mode() && !smart_dock()) || !statusbar_rect(w).contains(pos) {
        return None;
    }
    Some(
        [
            StatusAction::Clock,
            StatusAction::Notifications,
            StatusAction::Wifi,
            StatusAction::Bluetooth,
        ]
        .into_iter()
        .find(|a| statusbar_button(w, *a).contains(pos))
        .unwrap_or(StatusAction::Shade),
    )
}
impl Shell {
    pub(crate) fn focus_chip(&self, w: f32) -> Option<RectF> {
        (android_mode()
            && w >= 460.
            && self.home.timer.engaged()
            && !self.home_timer_visible(w, self.home.last_height()))
        .then(|| statusbar_button(w, StatusAction::Focus))
    }
    pub fn statusbar_visible(&self, fullscreen: bool, overview: bool) -> bool {
        tablet_mode()
            && (!fullscreen
                || overview
                || self.launcher_open
                || self.quick_settings_open
                || self.calendar.open
                || self.power_open
                || self.brightness_open
                || self.quick_settings_progress() > 0.001
                || self.launcher_progress() > 0.001
                || self.calendar_progress() > 0.001
                || self.power_progress() > 0.001
                || self.brightness_progress() > 0.001)
    }
    pub fn render_statusbar(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
    ) -> (MemoryRenderBuffer, Point<f64, Logical>) {
        let d = &config::design().statusbar;
        let status = &self.system_status;
        let design = config::design();
        // The Android drawer sits below the transparent status strip.
        // Cache its two ink states, independent of fractional sheet progress.
        let panel = if android_mode() {
            0.
        } else {
            (if design.launcher.fullscreen {
                self.launcher_progress()
            } else {
                0.
            })
            .max(if shade_reveals() {
                self.quick_settings_progress()
            } else {
                0.
            })
            .clamp(0., 1.)
        };
        let over_scrim = android_mode()
            && (self.recents_visible
                || self.quick_settings_progress() > 0.42
                || self.launcher_progress() > 0.42);
        let theme = &if !over_scrim && panel < 0.5 && android_mode() {
            self.wallpaper_foreground(*theme)
        } else {
            *theme
        };
        let chip = self.focus_chip(w);
        let seconds = self.home.timer.remaining();
        let minutes = seconds.div_ceil(60);
        let key = KeyHash::new()
            .bool(chip.is_some())
            .bool(chip.is_some() && self.home.timer.running())
            .u32(if chip.is_none() {
                0
            } else if seconds < 60 {
                seconds
            } else {
                minutes * 60
            })
            .u64(theme.cache_key())
            .bool(over_scrim)
            .u32(w.to_bits())
            .f32(panel)
            .str(&self.clock)
            .bool(status.wifi.available)
            .bool(status.wifi.enabled)
            .bool(status.bluetooth.available)
            .bool(status.bluetooth.enabled)
            .str(&format!("{:?}", status.battery))
            .bool(self.notifications.available)
            .bool(self.notifications.quiet)
            .u64(self.notifications.revision)
            .bool(!self.notifications.items.is_empty())
            .finish();
        if self.statusbar_cache.select(key) {
            return (
                self.statusbar_cache.as_ref().unwrap().buffer.clone(),
                (0.0, 0.0).into(),
            );
        }
        let mut colors = *theme;
        if over_scrim {
            colors.on_surface = Color::WHITE;
            colors.on_surface_variant = Theme::with_alpha(Color::WHITE, 0.82);
            colors.primary = colors.primary_fixed;
        }
        let theme = &colors;
        let mut s = Surface::new(w.ceil() as u32, d.height.ceil() as u32);
        s.fill_round_rect(
            0.0,
            0.0,
            w,
            d.height,
            0.0,
            if over_scrim {
                Theme::with_alpha(theme.scrim, 0.0)
            } else {
                Theme::with_alpha(theme.surface_container_low, d.background_alpha.max(panel))
            },
        );
        let text_style = TextStyle {
            size: d.font_size,
            line_height: d.font_size * 1.25,
            ..TextStyle::label_large()
        };
        let clock = statusbar_button(w, StatusAction::Clock);
        let text = fit_text(fonts, text_style, &self.clock, (clock.w - 4.0).max(1.0));
        let width = fonts.text_width_styled(text_style, &text);
        fonts.draw_text_centered(
            &mut s,
            (clock.right() - 4.0 - width / 2.0, d.height / 2.0),
            text_style,
            &text,
            theme.on_surface,
        );
        if let Some(r) = chip {
            let run = self.home.timer.running();
            let (bg, ink, icon) = if run {
                (
                    colors.primary_container,
                    colors.on_primary_container,
                    "pause",
                )
            } else {
                (
                    colors.tertiary_container,
                    colors.on_tertiary_container,
                    "play_arrow",
                )
            };
            let time = if seconds < 60 {
                format!("{seconds} {}", ui("s", "с"))
            } else {
                format!("{minutes} {}", ui("min", "мин"))
            };
            s.fill_round_rect(r.x, 3., r.w, r.h - 6., 15., bg);
            fonts.draw_icon_centered(&mut s, r.x + 19., r.h / 2., icon, 19., ink);
            fonts.draw_text_centered(&mut s, (r.x + 59., r.h / 2.), text_style, &time, ink);
        }
        for (action, glyph, active) in [
            (
                StatusAction::Notifications,
                if self.notifications.quiet {
                    "notifications_paused"
                } else if self.notifications.available {
                    "notifications_none"
                } else {
                    "notifications_off"
                },
                self.notifications.available,
            ),
            (
                StatusAction::Wifi,
                if status.wifi.available && status.wifi.enabled {
                    "wifi"
                } else {
                    "wifi_off"
                },
                status.wifi.available && status.wifi.enabled,
            ),
            (
                StatusAction::Bluetooth,
                if status.bluetooth.available && status.bluetooth.enabled {
                    "bluetooth"
                } else {
                    "bluetooth_disabled"
                },
                status.bluetooth.available && status.bluetooth.enabled,
            ),
        ] {
            let r = statusbar_button(w, action);
            if action == StatusAction::Notifications
                && android_mode()
                && self.notifications.available
                && !self.notifications.quiet
            {
                // One mark per group. With the timer active, keep its touch
                // target stationary even if another sender arrives.
                let area = chip.map_or(r.w, |c| (c.x - r.x).min(r.w));
                let side = d.icon_size.min(area);
                let pitch = (side + 4.).min(d.item_width);
                let mut x = r.x + (d.item_width.min(area) / 2.);
                for (i, notice) in self
                    .notifications
                    .items
                    .iter()
                    .rev()
                    .filter(|n| n.group_index == 0)
                    .take(4)
                    .enumerate()
                {
                    if i == 3 || x + side / 2. > r.x + area {
                        s.circle(
                            (x - pitch * 0.25).min(r.x + area - 4.),
                            r.h / 2.,
                            2.5,
                            theme.on_surface,
                        );
                        break;
                    }
                    self.status_symbol(
                        &mut s,
                        fonts,
                        self.notice_icon_key(notice),
                        (x, r.h / 2.),
                        side,
                        theme.on_surface,
                    );
                    x += pitch;
                }
                continue;
            }
            fonts.draw_icon_centered(
                &mut s,
                r.x + r.w.min(d.item_width) / 2.0,
                r.h / 2.0,
                glyph,
                d.icon_size.min(r.w),
                if active {
                    theme.on_surface
                } else {
                    theme.on_surface_variant
                },
            );
            if action == StatusAction::Notifications
                && !self.notifications.quiet
                && !self.notifications.items.is_empty()
            {
                s.circle(
                    r.x + r.w.min(d.item_width) / 2.0 + d.icon_size / 3.0,
                    r.h / 3.0,
                    d.icon_size / 6.0,
                    theme.primary,
                );
            }
        }
        let r = statusbar_button(w, StatusAction::Shade);
        if let Some(b) = status
            .battery
            .as_ref()
            .filter(|_| android_mode() && r.w >= 48.)
        {
            // Android 16 uses a horizontal battery with the number in the
            // silhouette. Clip the two text colors at the *actual* level.
            let height = (d.height - 6.).clamp(12., 20.);
            let width = (if b.charging { 50_f32 } else { 42. }).min(r.w - 4.);
            let x = (r.right() - width - 3.).round();
            let y = ((d.height - height) / 2.).round();
            let ink = if b.percent <= 15 && !b.charging {
                theme.error
            } else {
                theme.on_surface
            };
            let reverse = if over_scrim {
                Color::BLACK
            } else {
                theme.surface
            };
            let mut cell = Surface::new(width.ceil() as u32, height.ceil() as u32);
            let mut fill = Surface::new(width.ceil() as u32, height.ceil() as u32);
            let digits = b.percent.to_string();
            for (layer, bg, fg) in [
                (&mut cell, Theme::with_alpha(reverse, 0.65), ink),
                (&mut fill, ink, reverse),
            ] {
                layer.fill_round_rect(0., 0., width, height, 5., bg);
                let label = TextStyle {
                    size: height * 0.70,
                    line_height: height,
                    kind: crate::graphics::text::FontKind::Bold,
                    tracking: 0.,
                };
                let offset = if b.charging { 6. } else { 0. };
                fonts.draw_text_centered(
                    layer,
                    (width * 0.5 + offset, height * 0.5),
                    label,
                    &digits,
                    fg,
                );
                if b.charging {
                    fonts.draw_icon_centered(layer, 9., height / 2., "bolt", 16., fg);
                }
            }
            let level = (width * f32::from(b.percent.min(100)) / 100.).round() as usize;
            for (back, front) in cell
                .data_mut()
                .chunks_exact_mut(width.ceil() as usize * 4)
                .zip(fill.pixmap.data().chunks_exact(width.ceil() as usize * 4))
            {
                back[..4 * level].copy_from_slice(&front[..4 * level]);
            }
            s.blit(&cell, SkTransform::from_translate(x, y), 1., None);
            s.fill_round_rect(
                x + width + 1.,
                y + height * 0.28,
                2.,
                height * 0.44,
                1.,
                ink,
            );
        } else {
            let (icon, percent) = status
                .battery
                .as_ref()
                .map(|b| {
                    (
                        if b.charging {
                            "battery_charging_full"
                        } else if b.percent <= 15 {
                            "battery_alert"
                        } else {
                            "battery_full"
                        },
                        format!("{}%", b.percent),
                    )
                })
                .unwrap_or(("battery_unknown", "—".into()));
            let percent = fit_text(
                fonts,
                text_style,
                &percent,
                (r.w - d.icon_size - 4.0).max(1.0),
            );
            let width = fonts.text_width_styled(text_style, &percent);
            fonts.draw_text_centered(
                &mut s,
                (r.right() - width / 2.0, r.h / 2.0),
                text_style,
                &percent,
                theme.on_surface,
            );
            fonts.draw_icon_centered(
                &mut s,
                r.right() - width - 4.0 - d.icon_size / 2.0,
                r.h / 2.0,
                icon,
                d.icon_size,
                theme.on_surface,
            );
        }
        let buffer = s.to_memory_buffer();
        self.statusbar_cache.store(CachedLayer {
            key,
            surface: s,
            buffer: buffer.clone(),
        });
        (buffer, (0.0, 0.0).into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn status_buttons_fit_small_screens_and_reserve_their_height() {
        for w in [320.0, 640.0, 1280.0] {
            let mut last = 0.0;
            for action in [
                StatusAction::Clock,
                StatusAction::Notifications,
                StatusAction::Wifi,
                StatusAction::Bluetooth,
                StatusAction::Shade,
            ] {
                let r = statusbar_button(w, action);
                assert!(r.x >= last && r.right() <= w);
                assert_eq!(
                    statusbar_hit(w, (f64::from(r.x + r.w / 2.0), f64::from(r.h / 2.0)).into()),
                    Some(action)
                );
                last = r.right();
            }
        }
        assert_eq!(top_inset(), config::design().statusbar.height);
    }
}
