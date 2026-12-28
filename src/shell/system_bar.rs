//! Three-button navigation at Home, alongside the taskbar in wide apps.
//! Drawing, keyboard focus feedback and pointer targeting use the same boxes.
use super::*;

pub(super) const SYSTEM_SIDE: f32 = 262.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemKey {
    Back,
    Home,
    Recents,
}
const KEYS: [SystemKey; 3] = [SystemKey::Back, SystemKey::Home, SystemKey::Recents];

pub fn button_navigation() -> bool {
    let d = config::design();
    d.navigation.mode == "android" && d.android.navigation == "buttons"
}

fn inline_capable(w: f32) -> bool {
    w >= 960. && button_navigation()
}

/// Only reserve one row in wide app windows. Fullscreen bypasses both bars.
pub fn window_bottom_inset(w: f32) -> f32 {
    if inline_capable(w) {
        config::design().dock.height + 6.
    } else {
        bottom_inset()
    }
}

impl Shell {
    pub(super) fn inline_navigation(&self, w: f32) -> bool {
        !self.home_active && inline_capable(w)
    }

    pub(super) fn dock_y_offset(&self, w: f32) -> f32 {
        if self.inline_navigation(w) {
            (config::design().dock.margin - 6.) + self.taskbar_offset()
        } else {
            self.taskbar_offset()
        }
    }

    pub fn navigation_area(&self, w: f32, h: f32) -> RectF {
        if !button_navigation() {
            return navigation_handle_hit(w, h);
        }
        if self.inline_navigation(w) && !self.launcher_open && !self.quick_settings_open {
            let d = config::design();
            RectF {
                x: w - SYSTEM_SIDE,
                y: h - 6. - (d.dock.height + 52.) / 2.,
                w: SYSTEM_SIDE - 12.,
                h: 52.,
            }
        } else {
            let width = w.min(360.);
            RectF {
                x: (w - width) / 2.,
                y: h - 56.,
                w: width,
                h: 52.,
            }
        }
    }

    pub fn system_key(&self, w: f32, h: f32, point: Point<f64, Logical>) -> Option<SystemKey> {
        let area = self.navigation_area(w, h);
        if !area.contains(point) {
            return None;
        }
        if !button_navigation() {
            return Some(SystemKey::Home);
        }
        KEYS.into_iter().enumerate().find_map(|(i, key)| {
            let center = area.x + area.w * (i as f32 + 0.5) / 3.;
            ((point.x as f32 - center).abs() <= (area.w / 6.).min(37.)).then_some(key)
        })
    }

    pub(super) fn navigation_buffer_rect(&self, w: f32, h: f32) -> RectF {
        if button_navigation() {
            self.navigation_area(w, h)
        } else {
            RectF {
                x: (w - 144.) / 2.,
                y: h - 14.,
                w: 144.,
                h: 6.,
            }
        }
    }

    pub fn render_navigation_handle(
        &mut self,
        theme: &Theme,
        w: f32,
        h: f32,
    ) -> (MemoryRenderBuffer, Point<f64, Logical>) {
        let area = self.navigation_buffer_rect(w, h);
        let buttons = button_navigation();
        let panel = self.launcher_progress().max(self.quick_settings_progress()) > 0.48;
        let light_ink = android_mode()
            && (self.recents_visible
                || self.quick_settings_progress() > 0.48
                || !panel && config::design().android.wallpaper != "tonal");
        let ink = if light_ink {
            Color::WHITE
        } else {
            theme.on_surface
        };
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .bool(buttons)
            .bool(light_ink)
            .f32(area.w)
            .u32(self.navigation_pressed.map_or(3, |key| key as u32))
            .u32(self.navigation_hover.map_or(3, |key| key as u32))
            .finish();
        if !self.navigation_handle.select(key) {
            let mut s = Surface::new(area.w.ceil() as u32, area.h as u32);
            if buttons {
                for (i, system_key) in KEYS.into_iter().enumerate() {
                    let cx = area.w * (i as f32 + 0.5) / 3.;
                    let cy = area.h / 2.;
                    let pressed = self.navigation_pressed == Some(system_key);
                    if pressed || self.navigation_hover == Some(system_key) {
                        let width = 68_f32.min(area.w / 3.);
                        s.fill_round_rect(
                            cx - width / 2.,
                            cy - 22.,
                            width,
                            44.,
                            22.,
                            Theme::with_alpha(ink, if pressed { 0.25 } else { 0.13 }),
                        );
                    }
                    let size = if pressed { 8. } else { 9.5 };
                    match system_key {
                        SystemKey::Back => {
                            let mut p = PathBuilder::new();
                            p.move_to(cx + size * 0.68, cy - size);
                            p.line_to(cx - size, cy);
                            p.line_to(cx + size * 0.68, cy + size);
                            p.close();
                            s.fill_path(&p.finish().unwrap(), ink);
                        }
                        SystemKey::Home => {
                            let p = PathBuilder::from_circle(cx, cy, size).unwrap();
                            s.stroke_path(&p, 2.6, ink);
                        }
                        SystemKey::Recents => {
                            s.fill_round_rect(cx - size, cy - size, size * 2., size * 2., 4., ink)
                        }
                    }
                }
            } else {
                s.fill_round_rect(0., 0., area.w, area.h, 3., ink);
            }
            let buffer = s.to_memory_buffer();
            self.navigation_handle.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        }
        (
            self.navigation_handle.as_ref().unwrap().buffer.clone(),
            (f64::from(area.x), f64::from(area.y)).into(),
        )
    }
}
