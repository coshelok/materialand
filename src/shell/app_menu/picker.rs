//! Shortcuts to the three wallpapers already rendered for Wallpaper & style.
//! Opening a menu or changing a selection never decodes a JPEG here.
use super::*;
use crate::shell::personalize::QuickPreviews;

pub(super) const HEADER: f32 = 116.;
pub(super) const FIRST: usize = 3;
pub(crate) const WALLPAPERS: [StyleChoice; 3] =
    [StyleChoice::Bloom, StyleChoice::Horizon, StyleChoice::Tonal];

pub(super) fn active_index() -> Option<usize> {
    let d = config::design();
    WALLPAPERS
        .iter()
        .position(|choice| choice.edits().wallpaper == Some(&d.android.wallpaper))
}

#[derive(Clone)]
pub(super) struct Picker {
    selection: [Spring; 3],
}

impl Picker {
    pub(super) fn new() -> Self {
        let active = active_index();
        Self {
            selection: std::array::from_fn(|i| {
                Spring::spatial(if active == Some(i) { 1. } else { 0. })
            }),
        }
    }

    pub(super) fn tick(&mut self, dt: f32, snap: bool) -> bool {
        let active = active_index();
        let mut moving = false;
        for (i, spring) in self.selection.iter_mut().enumerate() {
            spring.set_target(if active == Some(i) { 1. } else { 0. });
            if snap {
                spring.finish();
            } else {
                moving |= spring.step(dt);
            }
        }
        moving
    }

    pub(super) fn slots(&self, panel: RectF) -> [RectF; 3] {
        let weights = self.selection.map(|s| 1. + 0.66 * s.value());
        let unit = (panel.w - 48.) / weights.iter().sum::<f32>();
        let mut x = panel.x + 16.;
        weights.map(|weight| {
            let left = x.round();
            x += weight * unit + 8.;
            RectF {
                x: left,
                y: panel.y + 16.,
                w: x.round() - 8. - left,
                h: HEADER - 30.,
            }
        })
    }

    pub(super) fn append(
        &self,
        frame: &mut OverlayFrame,
        placement: CardPlacement,
        slots: [RectF; 3],
        menu: &AppMenu,
        samples: &QuickPreviews,
        alpha: f32,
    ) {
        let (w, h) = (samples.size.0 as f32, samples.size.1 as f32);
        for (i, mut slot) in slots.into_iter().enumerate() {
            let selected = self.selection[i].value().clamp(0., 1.);
            let focused = menu.highlight && menu.selected == FIRST + i;
            let inset = if focused && menu.pressed == Some(FIRST + i) {
                4.
            } else {
                0.
            };
            slot.x += inset;
            slot.y += inset;
            slot.w -= 2. * inset;
            slot.h -= 2. * inset;
            let r = placement.map_rect(slot);
            let scale = (slot.w / w).max(slot.h / h);
            let (sw, sh) = (slot.w / scale, slot.h / scale);
            let radius = if focused { 15. } else { 38. - 17. * selected };
            frame.pieces.push((
                LayerFrame {
                    buffer: samples.images[i].clone(),
                    source: Some(RectF {
                        x: (w - sw) * 0.5,
                        y: (h - sh) * 0.5,
                        w: sw,
                        h: sh,
                    }),
                    rounded: Some(RoundedClip { rect: r, radius }),
                    loc: (f64::from(r.x), f64::from(r.y)).into(),
                    size: Some(((r.w.round() as i32).max(1), (r.h.round() as i32).max(1)).into()),
                },
                alpha,
            ));
            if selected > 0.01 {
                let side = (32. * (0.7 + 0.3 * selected) * r.h / (HEADER - 30.)).round();
                let x = r.x + (r.w - side) * 0.5;
                let y = r.y + (r.h - side) * 0.5;
                frame.pieces.push((
                    LayerFrame {
                        buffer: samples.mark.clone(),
                        source: None,
                        rounded: None,
                        loc: (f64::from(x), f64::from(y)).into(),
                        size: Some((side as i32, side as i32).into()),
                    },
                    alpha * selected,
                ));
            }
        }
    }
}

impl AppMenu {
    pub(crate) fn cycle_wallpapers(&mut self, step: isize, w: f32, h: f32) {
        if self.layout(w, h).previews.is_none() {
            return;
        }
        self.highlight = true;
        self.pressed = None;
        let i = self
            .selected
            .checked_sub(FIRST)
            .or_else(active_index)
            .unwrap_or(0);
        self.selected = FIRST + (i as isize + step).rem_euclid(WALLPAPERS.len() as isize) as usize;
    }
}
