//! Three-button navigation at Home, alongside the taskbar in wide apps.
//! Drawing, keyboard focus feedback and pointer targeting use the same boxes.
use super::*;

pub(super) const SYSTEM_SIDE: f32 = 262.;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

pub(super) fn inline_capable(w: f32) -> bool {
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
    pub(crate) fn press_system_key(&mut self, w: f32, h: f32, key: SystemKey) {
        self.navigation_pressed = Some(key);
        if button_navigation() {
            let area = self.navigation_area(w, h);
            let center = (area.w * (key as u32 as f32 + 0.5) / 3., area.h / 2.);
            self.press_begin(PressKey::System(key), center, 42., 0.8);
        }
    }

    pub(crate) fn release_system_key(&mut self) {
        if let Some(key) = self.navigation_pressed.take() {
            self.press_end(PressKey::System(key));
        }
    }

    pub(super) fn inline_navigation(&self, w: f32) -> bool {
        !self.home_active && inline_capable(w)
    }

    pub(super) fn dock_y_offset(&self, w: f32) -> f32 {
        if inline_capable(w) {
            // The very same spring drives both the surface tone and its
            // translation into the bottom row. Never jump by one nav row.
            let inline = self.taskbar_surface.value().clamp(0., 1.);
            (config::design().dock.margin - 6.) * inline + self.taskbar_offset()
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
        let panel = self.launcher_progress() > 0.08 || self.quick_settings_progress() > 0.26;
        let theme = &if !panel && android_mode() {
            self.wallpaper_foreground(*theme)
        } else {
            *theme
        };
        let light_ink = android_mode()
            && (self.recents_visible
                || self.quick_settings_progress() > 0.26
                || !panel && matches!(config::design().android.wallpaper.as_str(), "horizon"));
        let ink = if light_ink {
            Color::WHITE
        } else {
            theme.on_surface
        };
        let mut key = KeyHash::new()
            .u64(theme.cache_key())
            .bool(buttons)
            .bool(light_ink)
            .f32(area.w)
            .u32(self.navigation_pressed.map_or(3, |key| key as u32))
            .u32(self.navigation_hover.map_or(3, |key| key as u32));
        for id in KEYS.map(PressKey::System) {
            let radius = self.ripple_draw(id).map_or(0., |r| r.2);
            key = key
                .f32((self.press_scale(id) * 128.).round())
                .f32(radius.round());
        }
        let key = key.finish();
        if !self.navigation_handle.select(key) {
            let mut s = Surface::new(area.w.ceil() as u32, area.h as u32);
            if buttons {
                for (i, system_key) in KEYS.into_iter().enumerate() {
                    let cx = area.w * (i as f32 + 0.5) / 3.;
                    let cy = area.h / 2.;
                    let id = PressKey::System(system_key);
                    let scale = self.press_scale(id);
                    let depth = ((1. - scale) * 5.).clamp(0., 1.);
                    let hover = self.navigation_hover == Some(system_key);
                    if depth > 0. || hover || self.ripple_draw(id).is_some() {
                        let width = 68_f32.min(area.w / 3.);
                        let clip = round_rect_path(
                            cx - width / 2.,
                            cy - 22.,
                            width,
                            44.,
                            22. - 6. * depth,
                        );
                        let alpha = (0.22 * depth).max(if hover { 0.10 } else { 0. });
                        s.fill_path(&clip, Theme::with_alpha(ink, alpha));
                        self.draw_ripple(&mut s, id, &clip, ink);
                    }
                    let size = 9.5 * scale;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_home_keeps_dock_and_icons_in_place_across_each_handoff() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        let items = [DockItem::Launcher];
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        let sync = |shell: &mut Shell, home, overview| {
            shell.sync_home_context(w, h, home, overview);
            shell.sync_dock(w, &items);
        };
        let icon = |shell: &Shell| shell.dock_item_rect(w, h, items.len(), 0);
        sync(&mut shell, true, false);
        shell.tick(2.);
        let rest = icon(&shell);
        shell.reveal_home();
        assert_eq!(shell.home_offset(), 0.);
        sync(&mut shell, false, false);
        assert_eq!(icon(&shell), rest);
        shell.tick(2.);
        let inline = icon(&shell);
        assert!((inline.y - rest.y - (config::design().dock.margin - 6.)).abs() < 0.01);
        assert_eq!(shell.home_visibility.value(), 0.);
        shell.navigation_hover = Some(SystemKey::Home);
        shell.reveal_home();
        assert_eq!(
            shell.home_offset(),
            0.,
            "first visible frame of a minimized app"
        );
        sync(&mut shell, true, false);
        assert_eq!(shell.navigation_hover, None);
        assert_eq!(icon(&shell), inline);
        for i in 1..=7 {
            shell.tick(1. / 144.);
            assert_eq!(shell.home_offset(), 0.);
            let current = icon(&shell);
            assert!(current.y > rest.y && current.y < inline.y);
            let center = (
                f64::from(current.x + current.w / 2.),
                f64::from(current.y + current.h / 2.),
            )
                .into();
            assert_eq!(
                shell.dock_hit(w, h, items.len(), center),
                Some(0),
                "step {i}"
            );
        }
        let held = icon(&shell);
        sync(&mut shell, true, true);
        assert_eq!(icon(&shell), held);
        shell.tick(0.03);
        let returning = icon(&shell);
        sync(&mut shell, true, false);
        assert_eq!(icon(&shell), returning);
        shell.set_reduce_motion(true);
        assert_eq!(icon(&shell), rest);
        assert_eq!(shell.home_offset(), 0.);
    }
}
