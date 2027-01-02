//! Instant cold-start feedback while a Wayland client prepares its first buffer.
//! Only the foreground launch owns a starting surface. The launch queue still
//! matches slower, overlapping processes independently by desktop identity.
use super::*;
use std::time::{Duration, Instant};

pub(in crate::shell) struct StartingSurface {
    pub(super) id: u64,
    icon: String,
    motion: Entrance,
    opacity: Spring,
    started: Instant,
    client: Option<Window>,
    client_built: bool,
    returning: bool,
    layers: Option<(MemoryRenderBuffer, MemoryRenderBuffer)>,
}

impl StartingSurface {
    pub(super) fn new(id: u64, app: &AppEntry, origin: RectF) -> Self {
        Self {
            id,
            icon: app.icon.clone(),
            motion: Entrance::new(Some(origin)),
            opacity: Spring::effects(1.),
            started: Instant::now(),
            client: None,
            client_built: false,
            returning: false,
            layers: None,
        }
    }

    pub(super) fn retune(&mut self) {
        self.motion.reverse(!self.returning);
        self.opacity.retune(Spring::effects(1.));
    }

    pub(super) fn owns(&self, window: &Window) -> bool {
        self.client.as_ref() == Some(window)
    }

    pub(super) fn window_built(&mut self, window: &Window) {
        self.client_built |= self.owns(window);
    }

    pub(super) fn present(&mut self) {
        self.motion.present();
        if self.client_built {
            self.opacity.set_target(0.);
        }
    }
}

impl Shell {
    pub(super) fn launch_entrance(&mut self, window: &Window, app_id: &str) -> Entrance {
        let launch = self.launch_origins.take(app_id);
        if let Some(s) = &mut self.starting {
            if launch.is_some_and(|(id, _)| id == s.id) {
                // Inherit position AND velocity, even if the client's first
                // commit won the race with the end of the expansion.
                s.client = Some(window.clone());
                return s.motion.clone();
            }
            if !app_id.is_empty() {
                self.starting = None;
            }
        }
        Entrance::new(launch.map(|(_, origin)| origin))
    }

    /// The overlay never captures the seat. A fresh action can interrupt it.
    /// Only a still-waiting surface must eat a tap on its covered content.
    pub(crate) fn starting_app(&self) -> bool {
        self.starting.as_ref().is_some_and(|s| !s.returning)
    }

    pub(crate) fn dismiss_starting(&mut self) -> bool {
        self.starting_app() && self.starting.take().is_some_and(|s| s.client.is_none())
    }

    pub(crate) fn cancel_starting(&mut self) -> bool {
        if let Some(s) = &mut self.starting {
            if s.client.is_none() && !s.returning {
                self.launch_origins.background(s.id);
                s.motion.reverse(false);
                s.returning = true;
                return true;
            }
        }
        self.dismiss_starting()
    }

    pub(crate) fn take_background_launch(&mut self, app_id: &str) -> bool {
        android_mode() && self.launch_origins.take_background(app_id)
    }

    pub(in crate::shell) fn tick_starting(&mut self, dt: f32) -> bool {
        let Some(s) = &mut self.starting else {
            return false;
        };
        // Single-instance apps may accept a request without mapping a window.
        // Fall back to the normal idle clock while the launch is stationary.
        if s.started.elapsed() >= Duration::from_secs(4) {
            s.opacity.set_target(0.);
        }
        let active = s.motion.step(dt) | s.opacity.step(dt);
        if s.opacity.value() < 0.001 || s.returning && s.motion.settled() {
            self.starting = None;
            return true;
        }
        active
    }

    pub(crate) fn render_starting(
        &mut self,
        t: &Theme,
        fonts: &mut Fonts,
        area: Rectangle<i32, Logical>,
    ) -> Option<OverlayFrame> {
        let mut s = self.starting.take()?;
        if self.reduce_motion || !android_mode() || self.recents_visible {
            return None;
        }
        let (bg, logo) = s.layers.get_or_insert_with(|| {
            let mut background = Surface::new(1, 1);
            background.clear(t.surface);
            let mut logo = Surface::new(128, 128);
            self.adaptive_icon(&mut logo, fonts, t, &s.icon, (64., 64.), 126.);
            (background.to_memory_buffer(), logo.to_memory_buffer())
        });
        let pose = s.motion.pose(RectF {
            x: area.loc.x as f32,
            y: area.loc.y as f32,
            w: area.size.w as f32,
            h: area.size.h as f32,
        });
        let rect = pose.visible_rect();
        let p = s.motion.progress();
        let diameter = (rect.w.min(rect.h)).min(64. + 48. * p);
        let icon = RectF {
            x: rect.x + (rect.w - diameter) * 0.5,
            y: rect.y + (rect.h - diameter) * 0.5,
            w: diameter,
            h: diameter,
        };
        let layer = |buffer: &MemoryRenderBuffer, r: RectF| LayerFrame {
            rounded: pose.clip,
            buffer: buffer.clone(),
            source: None,
            loc: (f64::from(r.x), f64::from(r.y)).into(),
            size: Some(((r.w.round() as i32).max(1), (r.h.round() as i32).max(1)).into()),
        };
        let alpha = s.opacity.value().clamp(0., 1.)
            * if s.returning {
                crate::motion::smooth_opacity(p / 0.30)
            } else {
                1.
            };
        let pieces = vec![
            (
                layer(bg, rect),
                alpha * crate::motion::smooth_opacity(p / 0.16),
            ),
            (layer(logo, icon), alpha),
        ];
        s.motion.built();
        self.starting = Some(s);
        Some(OverlayFrame { pieces })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_interrupting_a_cold_launch_reverses_from_the_current_pose() {
        if !config::android_test() {
            return;
        }
        let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
        let app = Shell::builtin_settings().unwrap();
        let origin = RectF {
            x: 620.,
            y: 742.,
            w: 56.,
            h: 56.,
        };
        shell.remember_app_launch(1, &app, origin);
        assert!(shell.cancel_starting());
        shell.tick_starting(1. / 60.);
        assert!(shell.starting.is_none());

        shell.remember_app_launch(2, &app, origin);
        let mut fonts = Fonts::load().unwrap();
        let t = shell.spec.dark();
        let area = Rectangle::new((0, 36).into(), (1920, 954).into());
        let draw = |shell: &mut Shell, fonts: &mut Fonts| {
            shell.render_starting(&t, fonts, area).unwrap().pieces[0]
                .0
                .rounded
                .unwrap()
                .rect
        };
        assert_eq!(draw(&mut shell, &mut fonts), origin);
        shell.window_frame_presented();
        for _ in 0..6 {
            shell.tick_starting(1. / 90.);
        }
        let before = draw(&mut shell, &mut fonts);
        assert!(before.w > origin.w && before.w < 1920.);
        assert!(shell.cancel_starting());
        assert_eq!(draw(&mut shell, &mut fonts), before);
        assert!(!shell.starting_app());
        for _ in 0..100 {
            shell.tick_starting(1. / 90.);
        }
        assert!(shell.starting.is_none());
        assert!(shell.take_background_launch("org.materialand.Settings"));
        assert!(!shell.take_background_launch("org.materialand.Settings"));
    }

    #[test]
    fn android_starting_surface_yields_to_input_timeout_and_launch_failure() {
        if !config::android_test() {
            return;
        }
        let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
        let app = Shell::builtin_settings().unwrap();
        let origin = RectF {
            x: 1420.,
            y: 120.,
            w: 56.,
            h: 56.,
        };
        let area = Rectangle::new((0, 36).into(), (1920, 954).into());
        let mut fonts = Fonts::load().unwrap();
        let t = shell.spec.dark();
        shell.remember_app_launch(1, &app, origin);
        shell.sync_home_context(1920., 1080., true, false);
        assert!(!shell.home_active);
        let frame = shell.render_starting(&t, &mut fonts, area).unwrap();
        assert_eq!(frame.pieces[0].0.rounded.unwrap().rect, origin);
        assert_eq!(frame.pieces[1].0.size.unwrap(), (56, 56).into());
        shell.window_frame_presented();
        for _ in 0..180 {
            shell.tick(1. / 90.);
        }
        assert!(!shell.tick_starting(1. / 90.), "idle while waiting");
        let frame = shell.render_starting(&t, &mut fonts, area).unwrap();
        assert_eq!(frame.pieces[0].0.size.unwrap(), area.size);
        assert_eq!(frame.pieces[1].0.size.unwrap(), (112, 112).into());
        shell.starting.as_mut().unwrap().started -= Duration::from_secs(5);
        for _ in 0..90 {
            shell.tick(1. / 90.);
        }
        assert!(shell.starting.is_none());
        shell.sync_home_context(1920., 1080., true, false);
        assert!(shell.home_active);
        shell.remember_app_launch(2, &app, origin);
        shell.forget_failed_launch(1);
        assert!(shell.dismiss_starting());
        assert!(!shell.dismiss_starting());
        shell.remember_app_launch(3, &app, origin);
        shell.forget_failed_launch(3);
        assert!(shell.starting.is_none());
        shell.remember_app_launch(4, &app, origin);
        shell.set_reduce_motion(true);
        assert!(shell.starting.is_none());
        shell.remember_app_launch(5, &app, origin);
        assert!(shell.starting.is_none());
    }
}
