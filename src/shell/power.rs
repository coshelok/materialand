//! Session actions and the Android confirmation dialog.
use super::*;
#[path = "power/android.rs"]
mod artwork;

// Distinct identities for both pages prevent press/release across a transition.
pub(crate) const POWER_SETTINGS: usize = POWER_ACTIONS.len();
pub(crate) const POWER_CANCEL: usize = POWER_SETTINGS + 1;
pub(crate) const POWER_BACK: usize = POWER_CANCEL + 1;
pub(crate) const POWER_CONFIRM: usize = POWER_BACK + 1;

fn android_label(action: PowerAction, direct: bool) -> &'static str {
    match action {
        PowerAction::PowerOff => ui("Power off", "Выключить"),
        PowerAction::Restart => ui("Restart", "Перезагрузить"),
        PowerAction::Logout if direct => ui("Sign out", "Выйти"),
        PowerAction::Logout => ui("Close window", "Закрыть окно"),
    }
}

pub(super) fn android_button(card: RectF, index: usize) -> RectF {
    let (x, y, w, h) = match index {
        0..=2 => (24. + 188. * index as f32, 100., 176., 192.),
        POWER_SETTINGS | POWER_BACK => (24., 312., 268., 64.),
        _ => (308., 312., 268., 64.),
    };
    RectF {
        x: card.x + x * card.w / 600.,
        y: card.y + y * card.h / 400.,
        w: w * card.w / 600.,
        h: h * card.h / 400.,
    }
}

fn android_radius(index: usize, r: RectF) -> f32 {
    if index < POWER_SETTINGS {
        (r.w * 0.21).min(r.h / 2.)
    } else {
        r.h / 2.
    }
}

impl Shell {
    pub(crate) fn set_power_confirmation(&mut self, action: Option<PowerAction>) {
        if !self.reduce_motion && self.power_confirm != action {
            self.power_page.snap(0.94);
            self.power_page.set_target(1.);
        }
        self.power_confirm = action;
        self.power_selection = action.map(|_| POWER_BACK);
        self.hover_power = None;
        self.press_power = None;
        self.press
            .retain(|key, _| !matches!(key, PressKey::Power(_)));
    }

    pub(crate) fn power_buttons(&self) -> std::ops::RangeInclusive<usize> {
        if self.power_confirm.is_some() {
            POWER_BACK..=POWER_CONFIRM
        } else {
            // The nested compositor cannot power off or restart the host.
            (if self.power_direct { 0 } else { 2 })..=POWER_CANCEL
        }
    }

    pub(crate) fn power_hit(&self, w: f32, h: f32, p: Point<f64, Logical>) -> Option<usize> {
        if !android_mode() {
            return power_row_at(w, h, p);
        }
        let card = power_menu_rect(w, h);
        self.power_buttons().find(|&index| {
            let r = android_button(card, index);
            r.contains_rounded(p, android_radius(index, r))
        })
    }

    pub(crate) fn move_power_selection(&mut self, backward: bool) {
        let buttons = self.power_buttons();
        let (first, last) = (*buttons.start(), *buttons.end());
        self.power_selection = Some(match self.power_selection {
            Some(i) if backward && i > first => i - 1,
            Some(i) if !backward && i < last => i + 1,
            _ if backward => last,
            _ => first,
        });
    }
}

impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub fn render_power_menu(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        win_w: f32,
        win_h: f32,
        progress: f32,
        mask: Option<CircleMask>,
    ) -> OverlayFrame {
        let p = progress.clamp(0.0, 1.0);
        let card = power_menu_rect(win_w, win_h);
        let pad = crate::config::design().shadow.padding;
        let layer_w = (card.w + 2.0 * pad).ceil() as u32;
        let layer_h = (card.h + 2.0 * pad).ceil() as u32;
        let loc_x = card.x as f64 - pad as f64;
        let loc_y = card.y as f64 - pad as f64;
        let (scale, scale_tx, scale_ty) = self
            .power_placement(win_w, win_h, progress)
            .buffer_transform(pad);

        // Only hover and press visuals animate; settled frames are cached.
        let stable = !self.press.keys().any(|k| matches!(k, PressKey::Power(_)));
        let key = KeyHash::new()
            .u32(layer_w)
            .u32(layer_h)
            .u64(theme.cache_key())
            .bool(self.power_direct)
            .i32(self.power_confirm.map_or(-1, |a| a as i32))
            .i32(self.power_selection.map_or(-1, |i| i as i32))
            .i32(self.hover_power.map_or(-1, |i| i as i32))
            .finish();
        let cached_ok = mask.is_none() && stable && self.power_layer.select(key);
        let fresh = if cached_ok {
            None
        } else {
            let mut layer = Surface::new(layer_w, layer_h);
            self.paint_power_menu(&mut layer, fonts, theme, &card, win_w, win_h);
            let buffer = layer.to_memory_buffer();
            if mask.is_none() && stable {
                self.power_layer.store(CachedLayer {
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
            .or(self.power_layer.as_ref())
            .expect("just built");

        if let Some(mask) = mask {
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
            crate::motion::smooth_opacity(p),
        );
        if tablet_mode() {
            frame.pieces.insert(
                0,
                (
                    LayerFrame {
                        rounded: None,
                        source: None,
                        buffer: self.scrim_buffer(theme),
                        loc: (0.0, 0.0).into(),
                        size: Some((win_w as i32, win_h as i32).into()),
                    },
                    0.42 * crate::motion::smooth_opacity(p),
                ),
            );
        }
        frame
    }
}

impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_power_menu(
        &self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        card: &RectF,
        win_w: f32,
        win_h: f32,
    ) {
        let design = crate::config::design();
        let pad = design.shadow.padding;
        if android_mode() {
            self.paint_android_power(
                layer,
                fonts,
                theme,
                RectF {
                    x: pad,
                    y: pad,
                    ..*card
                },
            );
            return;
        }
        let radius = if tablet_mode() {
            sheet_radius()
        } else {
            design.shape.extra_large
        };
        layer.shadow_round_rect(
            pad,
            pad,
            card.w,
            card.h,
            radius,
            design.shadow.spread,
            theme.shadow,
        );
        layer.fill_round_rect(
            pad,
            pad,
            card.w,
            card.h,
            radius,
            theme.surface_container_low,
        );
        if tablet_mode() {
            fonts.draw_text_centered(
                layer,
                (pad + card.w / 2.0, pad + 32.0),
                material::title(),
                "Power",
                theme.on_surface,
            );
        }
        for (i, action) in POWER_ACTIONS.iter().enumerate() {
            let row = power_row_rect(win_w, win_h, i);
            let rx = row.x - card.x + pad;
            let ry = row.y - card.y + pad;
            let key = PressKey::Power(i);
            let row_radius = if tablet_mode() {
                if i < 2 {
                    material::CARD_RADIUS
                } else {
                    row.h / 2.0
                }
            } else {
                design.shape.medium
            };
            if tablet_mode() {
                let scale = self.press_scale(key);
                let fill = if i == 0 {
                    theme.primary_container
                } else {
                    theme.surface_container_high
                };
                layer.fill_round_rect(
                    rx + row.w * (1.0 - scale) / 2.0,
                    ry + row.h * (1.0 - scale) / 2.0,
                    row.w * scale,
                    row.h * scale,
                    if i < 2 {
                        material::CARD_RADIUS
                    } else {
                        row.h / 2.0
                    },
                    fill,
                );
            }
            // The press spring drives the state layer, so a release fades the
            // highlight out over the same frames as the squeeze.
            let hold = ((1.0 - self.press_scale(key))
                / (1.0 - design.motion.press_scale).max(0.001))
            .clamp(0.0, 1.0);
            let hovered = self.hover_power == Some(i);
            if hovered || hold > 0.001 {
                layer.fill_round_rect(
                    rx,
                    ry,
                    row.w,
                    row.h,
                    row_radius,
                    theme.state_layer(
                        theme.on_surface,
                        design.state.hover.max(design.state.pressed * hold),
                    ),
                );
            }
            let clip = round_rect_path(rx, ry, row.w, row.h, row_radius);
            self.draw_ripple(layer, key, &clip, theme.on_surface);

            if tablet_mode() {
                let on = if i == 0 {
                    theme.on_primary_container
                } else {
                    theme.on_surface
                };
                let scale = self.press_scale(key);
                if i < 2 {
                    fonts.draw_icon_centered(
                        layer,
                        rx + row.w / 2.0,
                        ry + row.h / 2.0 - 16.0,
                        action.icon(),
                        32.0 * scale,
                        on,
                    );
                    fonts.draw_text_centered(
                        layer,
                        (rx + row.w / 2.0, ry + row.h / 2.0 + 28.0),
                        material::body(),
                        action.label(),
                        on,
                    );
                } else {
                    fonts.draw_icon_centered(
                        layer,
                        rx + 28.0,
                        ry + row.h / 2.0,
                        action.icon(),
                        24.0,
                        on,
                    );
                    fonts.draw_text_centered(
                        layer,
                        (rx + row.w / 2.0, ry + row.h / 2.0),
                        material::body(),
                        action.label(),
                        on,
                    );
                }
                continue;
            }
            let cy = ry + row.h / 2.0;
            fonts.draw_icon_centered(
                layer,
                rx + design.power.icon_x,
                cy,
                action.icon(),
                design.power.icon_size,
                theme.on_surface,
            );
            fonts.draw_text_role(
                layer,
                rx + design.power.label_x,
                cy - TextStyle::label_large().line_height / 2.0,
                TextStyle::label_large(),
                action.label(),
                theme.on_surface,
            );
        }
    }
}
