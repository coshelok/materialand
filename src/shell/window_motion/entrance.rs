//! Uniform GPU transforms keep the client's aspect ratio and protocol size intact.
use super::*;
#[derive(Clone, Copy, Debug)]
pub struct WindowPose {
    pub source: RectF,
    /// Bounds of the uniformly scaled surface tree, including any cropped area.
    pub target: RectF,
    pub clip: Option<RoundedClip>,
    pub alpha: f32,
}
impl WindowPose {
    /// Ease the mask away when the committed, square frame catches up.
    pub(crate) fn transition_radius(frame: RectF, rect: RectF) -> f32 {
        let distance = (rect.x - frame.x)
            .abs()
            .max((rect.y - frame.y).abs())
            .max((rect.right() - frame.right()).abs())
            .max((rect.bottom() - frame.bottom()).abs());
        config::design().shape.medium * crate::motion::smooth_opacity(distance / 48.)
    }

    /// Soft limit with unit slope at landing. Measure travel in screen space
    /// so a rebound stays small on large displays and offscreen Recents slots.
    pub(crate) fn spatial_progress(progress: f32, from: RectF, to: RectF) -> f32 {
        if progress <= 1. {
            return progress.max(0.);
        }
        let span = (to.x - from.x)
            .abs()
            .max((to.y - from.y).abs())
            .max((to.right() - from.right()).abs())
            .max((to.bottom() - from.bottom()).abs())
            .max((to.w - from.w).abs())
            .max((to.h - from.h).abs())
            .max(1.);
        let limit = (config::design().motion.overshoot_limit - 1.).min(8. / span);
        if limit > 0. {
            1. + limit * ((progress - 1.) / limit).tanh()
        } else {
            1.
        }
    }

    pub fn visible_rect(&self) -> RectF {
        self.clip.map_or(self.target, |clip| clip.rect)
    }

    /// Client-side decorations and popups can extend beyond an unclipped frame.
    pub fn covers(
        &self,
        point: Point<f64, Logical>,
        surface_at: impl FnOnce(Point<f64, Logical>) -> bool,
    ) -> bool {
        if let Some(clip) = self.clip {
            return clip.rect.contains_rounded(point, clip.radius);
        }
        self.target.contains(point) || self.source_point(point).is_some_and(surface_at)
    }

    /// Uniformly cover an animated contour; the renderer clips to that contour.
    pub fn cover(source: RectF, viewport: RectF, alpha: f32) -> Self {
        let scale = (viewport.w / source.w.max(1.0)).max(viewport.h / source.h.max(1.0));
        Self {
            source,
            clip: None,
            target: RectF {
                x: viewport.x + (viewport.w - source.w * scale) / 2.0,
                y: viewport.y + (viewport.h - source.h * scale) / 2.0,
                w: source.w * scale,
                h: source.h * scale,
            },
            alpha,
        }
    }

    pub(super) fn centered(frame: RectF, scale: f32, alpha: f32) -> Self {
        Self {
            source: frame,
            clip: None,
            target: RectF {
                x: frame.x + frame.w * (1.0 - scale) / 2.0,
                y: frame.y + frame.h * (1.0 - scale) / 2.0,
                w: frame.w * scale,
                h: frame.h * scale,
            },
            alpha,
        }
    }
    pub fn scale(&self) -> f64 {
        f64::from(self.target.w / self.source.w.max(1.0))
    }

    /// Undo the same rounded anchor/translation used by the render elements.
    /// Popups and CSD may extend outside `source`; do not clamp to the frame.
    pub fn source_point(&self, point: Point<f64, Logical>) -> Option<Point<f64, Logical>> {
        let sx = self.scale();
        let sy = f64::from(self.target.h / self.source.h.max(1.0));
        if !sx.is_finite() || !sy.is_finite() || sx <= 0.0 || sy <= 0.0 {
            return None;
        }
        let ax = f64::from(self.source.x.round());
        let ay = f64::from(self.source.y.round());
        let dx = f64::from((self.target.x - self.source.x).round());
        let dy = f64::from((self.target.y - self.source.y).round());
        Some((ax + (point.x - ax - dx) / sx, ay + (point.y - ay - dy) / sy).into())
    }
}
#[derive(Clone)]
pub(in crate::shell) struct Entrance {
    pub(super) origin: Option<RectF>,
    progress: Spring,
    built: bool,
    presented: bool,
    first_tick: bool,
}
impl Entrance {
    pub(in crate::shell) fn new(origin: Option<RectF>) -> Self {
        let design = crate::config::design();
        let mut progress = Spring::at(
            0.0,
            design.motion.window_stiffness,
            design.motion.window_damping,
        );
        progress.set_target(1.0);
        Self {
            origin,
            progress,
            built: false,
            presented: false,
            first_tick: true,
        }
    }
    pub(super) fn departure(origin: RectF) -> Self {
        let mut motion = Self::new(Some(origin));
        motion.progress.snap(1.0);
        motion.reverse(false);
        motion
    }
    pub(in crate::shell) fn reverse(&mut self, opening: bool) {
        let d = &config::design().motion;
        self.progress
            .set_panel_target(opening, d.window_stiffness, d.window_damping);
    }
    pub(super) fn progress(&self) -> f32 {
        self.progress.value().clamp(0.0, 1.0)
    }
    pub(in crate::shell) fn built(&mut self) {
        self.built = true;
    }
    pub(super) fn presented(&self) -> bool {
        self.presented
    }
    pub(in crate::shell) fn present(&mut self) {
        self.presented |= self.built;
    }
    pub(in crate::shell) fn step(&mut self, dt: f32) -> bool {
        if !self.presented {
            return true;
        }
        // Start moving on the very next frame. Bound the first step more tightly
        // so stale compositor idle time cannot jump ahead in a new entrance.
        let elapsed = if std::mem::take(&mut self.first_tick) {
            dt.min(1.0 / 60.0)
        } else {
            dt
        };
        self.progress.step_panel(elapsed)
    }
    pub(in crate::shell) fn settled(&self) -> bool {
        self.progress.settled()
    }
    pub(in crate::shell) fn pose(&self, frame: RectF) -> WindowPose {
        let design = crate::config::design();
        let progress = self.progress.value().max(0.0);
        let origin = self.origin.unwrap_or_else(|| {
            WindowPose::centered(frame, design.motion.window_initial_scale, 1.).target
        });
        let t = WindowPose::spatial_progress(progress, origin, frame);
        // Keep both alpha endpoints flat. With a custom gain below one, the
        // quadratic remainder still reaches full opacity before the handoff.
        let p = progress.min(1.);
        let gain = design.motion.window_alpha_gain;
        let initial = design.motion.window_initial_alpha;
        let alpha = initial * crate::motion::smooth_opacity(p / 0.12)
            + (1. - initial) * crate::motion::smooth_opacity(p * (gain + (1. - gain).max(0.) * p));
        let Some(icon) = self.origin else {
            return WindowPose::centered(
                frame,
                design.motion.window_initial_scale + (1.0 - design.motion.window_initial_scale) * t,
                alpha,
            );
        };
        let start_scale = (icon.w / frame.w.max(1.0))
            .min(icon.h / frame.h.max(1.0))
            .clamp(0.01, 1.0);
        let scale = start_scale + (1.0 - start_scale) * t;
        let cx = (icon.x + icon.w / 2.0) * (1.0 - t) + (frame.x + frame.w / 2.0) * t;
        let cy = (icon.y + icon.h / 2.0) * (1.0 - t) + (frame.y + frame.h / 2.0) * t;
        if android_mode() && t < 1.0 {
            // A centered entrance interrupted by Home starts with a large
            // virtual origin. Introduce the crop gradually as it becomes an icon.
            let amount = crate::motion::smooth_opacity(
                2.0 * (1.0 - start_scale / design.motion.window_initial_scale.max(0.01)),
            );
            let rest = 1.0 - t;
            let radius = (icon.w.min(icon.h) * 0.48).min(36.0);
            let radius = amount * rest * rest * (radius + 112.0 * t);
            if amount > 0. {
                // Unfold the long axis a beat later and lift off the dock.
                // The arc and its slope vanish at landing. The same progress
                // drives both directions, including mid-flight reversals.
                let arc = amount * t * rest * rest;
                let lag = 0.64 * arc;
                // The square-to-native correction must reach zero with a
                // flat slope before the uncropped rebound takes over.
                let correction = amount * rest * rest * (1. + t);
                let w = frame.w * scale + (icon.w - frame.w * start_scale) * correction
                    - (frame.w - icon.w).max(0.0)
                        * lag
                        * (1.0 - frame.h / frame.w.max(1.0)).max(0.0);
                let h = frame.h * scale + (icon.h - frame.h * start_scale) * correction
                    - (frame.h - icon.h).max(0.0)
                        * lag
                        * (1.0 - frame.w / frame.h.max(1.0)).max(0.0);
                let lift = (icon.y + icon.h / 2.0 - frame.y - frame.h / 2.0).max(0.0);
                let rect = RectF {
                    x: cx - w / 2.0,
                    y: cy - 0.88 * arc * lift - h / 2.0,
                    w,
                    h,
                };
                let mut pose = WindowPose::cover(frame, rect, alpha);
                pose.clip = Some(RoundedClip {
                    rect,
                    radius: radius.min(w.min(h) * 0.49),
                });
                return pose;
            }
        }
        WindowPose {
            source: frame,
            clip: None,
            target: RectF {
                x: cx - frame.w * scale / 2.0,
                y: cy - frame.h * scale / 2.0,
                w: frame.w * scale,
                h: frame.h * scale,
            },
            alpha,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame() -> RectF {
        RectF {
            x: 300.0,
            y: 120.0,
            w: 900.0,
            h: 600.0,
        }
    }

    #[test]
    #[ignore = "writes a synthetic window lifecycle video using the actual transition; requires ffmpeg"]
    fn write_tablet_window_lifecycle_preview() {
        if !config::android_test() {
            return;
        }
        use std::io::Write;
        use std::process::{Command, Stdio};
        std::fs::create_dir_all("target/visual-audit").unwrap();
        let theme = ThemeSpec::default().light();
        let mut fonts = Fonts::load().unwrap();
        let frame = RectF {
            x: 120.0,
            y: 100.0,
            w: 1680.0,
            h: 756.0,
        };
        let icon = RectF {
            x: 924.0,
            y: 980.0,
            w: 72.0,
            h: 72.0,
        };
        let backdrop = crate::shell::wallpaper::paint_wallpaper(&theme, 1920, 1080);
        let mut client = Surface::new(1680, 756);
        client.fill_round_rect(0.0, 0.0, 1680.0, 756.0, 24.0, theme.surface_container_low);
        fonts.draw_text_role(
            &mut client,
            24.0,
            20.0,
            TextStyle::title_medium(),
            "Window lifecycle — synthetic client",
            theme.on_surface,
        );
        for i in 0..4 {
            client.fill_round_rect(
                24.0,
                72.0 + i as f32 * 42.0,
                512.0 - i as f32 * 60.0,
                24.0,
                12.0,
                theme.secondary_container,
            );
        }
        // An off-center circle exposes any non-uniform client scaling.
        client.circle(1092., 413., 104., theme.primary_container);
        client.circle(1092., 413., 68., theme.primary);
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
                "target/visual-audit/tablet-window-lifecycle.mp4",
            ])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = encoder.stdin.take().unwrap();
        let mut motion = Entrance::new(Some(icon));
        motion.built();
        motion.present();
        let mut overview = crate::desktop::overview::Overview::default();
        let card = crate::desktop::overview::Carousel::new(1920., 1080.).fit(0., 0., frame);
        let mut csv = String::from("frame,x,y,width,height,alpha,visible_x,visible_y,visible_width,visible_height,radius,recents\n");
        for index in 0..180 {
            if matches!(index, 36 | 80) {
                motion.reverse(false);
            }
            if matches!(index, 40 | 125) {
                motion.reverse(true);
            }
            // Enter Recents during a minimize, cancel it and leave the
            // client suspended. Later interrupt a restore in both directions.
            if matches!(index, 83 | 87 | 90 | 104 | 127 | 131 | 135 | 156) {
                overview.retarget_progress(matches!(index, 83 | 90 | 127 | 135));
            }
            if index > 0 {
                for _ in 0..2 {
                    motion.step(1.0 / 60.0);
                    overview.tick(1.0 / 60.0);
                }
            }
            let recents = overview.motion_progress();
            let pose = crate::desktop::overview::card_pose(
                motion.pose(frame),
                card,
                0.,
                config::design().overview.card_radius,
                recents,
            );
            let visible = pose.visible_rect();
            let radius = pose.clip.map_or(0., |c| c.radius);
            let mask = pose
                .clip
                .map(|c| round_rect_path(c.rect.x, c.rect.y, c.rect.w, c.rect.h, c.radius));
            let mut canvas = backdrop.duplicate();
            if recents > 0. {
                canvas.fill_round_rect(
                    0.,
                    0.,
                    1920.,
                    1080.,
                    0.,
                    Theme::with_alpha(
                        theme.scrim,
                        overview.progress() * config::design().overview.scrim_alpha,
                    ),
                );
            }
            fonts.draw_text_role(
                &mut canvas,
                24.0,
                16.0,
                TextStyle::body_small(),
                "Open / minimize / reverse / Home / restore / Recents",
                theme.on_surface_variant,
            );
            canvas.fill_round_rect(840.0, 964.0, 240.0, 104.0, 52.0, theme.surface_container);
            canvas.circle(960.0, 1016.0, 36.0, theme.primary_container);
            fonts.draw_icon_centered(
                &mut canvas,
                960.0,
                1016.0,
                "apps",
                24.0,
                theme.on_primary_container,
            );
            canvas.blit(
                &client,
                SkTransform::from_scale(pose.target.w / frame.w, pose.target.h / frame.h)
                    .post_translate(pose.target.x, pose.target.y),
                pose.alpha,
                mask.as_ref(),
            );
            if matches!(
                index,
                0 | 1
                    | 2
                    | 4
                    | 20
                    | 38
                    | 44
                    | 82
                    | 83
                    | 84
                    | 87
                    | 90
                    | 96
                    | 104
                    | 107
                    | 120
                    | 125
                    | 126
                    | 127
                    | 130
                    | 132
                    | 136
                    | 150
                    | 179
            ) {
                canvas
                    .pixmap
                    .save_png(format!("target/visual-audit/tablet-window-{index}.png"))
                    .unwrap();
            }
            csv.push_str(&format!(
                "{index},{},{},{},{},{},{},{},{},{},{radius},{recents}\n",
                pose.target.x,
                pose.target.y,
                pose.target.w,
                pose.target.h,
                pose.alpha,
                visible.x,
                visible.y,
                visible.w,
                visible.h
            ));
            input.write_all(canvas.pixmap.data()).unwrap();
        }
        drop(input);
        assert!(encoder.wait().unwrap().success());
        std::fs::write("target/visual-audit/tablet-window-lifecycle.csv", csv).unwrap();
    }
    #[test]
    fn minimize_and_restore_share_pose_alpha_and_momentum() {
        let icon = RectF {
            x: 600.0,
            y: 700.0,
            w: 56.0,
            h: 56.0,
        };
        let mut motion = Entrance::departure(icon);
        assert_eq!(motion.pose(frame()).target.w, frame().w);
        motion.built();
        motion.present();
        for _ in 0..8 {
            motion.step(1.0 / 120.0);
        }
        let before = motion.pose(frame());
        assert!(before.target.w < frame().w && before.target.w > icon.w);
        let velocity = motion.progress;
        motion.reverse(true);
        let after = motion.pose(frame());
        assert_eq!(before.target.w, after.target.w);
        assert_eq!(before.target.x, after.target.x);
        assert_eq!(before.alpha, after.alpha);
        let mut closing = velocity;
        closing.step(0.00001);
        motion.step(0.00001);
        assert!((motion.progress.value() - closing.value()).abs() < 0.00001);
        for _ in 0..240 {
            motion.step(1.0 / 120.0);
        }
        assert!(motion.settled());
        assert_eq!(motion.pose(frame()).target.w, frame().w);
        motion.reverse(false);
        for _ in 0..240 {
            motion.step(1.0 / 120.0);
        }
        let end = motion.pose(frame());
        assert!(motion.settled());
        assert_eq!(end.alpha, 0.0);
        assert!(end.target.w <= icon.w && end.target.h <= icon.h);
    }

    #[test]
    fn departure_waits_for_presentation_and_preserves_native_aspect_at_all_rates() {
        for hz in [30, 60, 90, 120, 144, 240] {
            let mut motion = Entrance::departure(RectF {
                x: 80.0,
                y: 700.0,
                w: 56.0,
                h: 56.0,
            });
            motion.step(5.0);
            assert_eq!(motion.pose(frame()).target.w, frame().w);
            motion.built();
            motion.present();
            let mut previous = frame().w;
            for _ in 0..hz * 2 {
                motion.step(1.0 / hz as f32);
                let pose = motion.pose(frame());
                assert!(pose.target.w <= previous + 0.001);
                assert!((pose.target.w / pose.target.h - frame().w / frame().h).abs() < 0.001);
                assert!((0.0..=1.0).contains(&pose.alpha));
                previous = pose.target.w;
            }
            assert!(motion.settled());
            assert_eq!(motion.pose(frame()).alpha, 0.0);
        }
    }
    #[test]
    fn slow_startup_cannot_consume_animation_before_the_first_presented_frame() {
        let mut entrance = Entrance::new(None);
        for _ in 0..180 {
            entrance.step(1.0 / 30.0);
        }
        assert_eq!(entrance.pose(frame()).target.w, 774.0);
        entrance.built();
        for _ in 0..60 {
            entrance.step(1.0 / 30.0);
        }
        assert_eq!(entrance.pose(frame()).target.w, 774.0);
        entrance.present();
        entrance.step(1.0); // stale idle time is bounded, without pausing a frame
        let first = entrance.pose(frame());
        assert!(first.target.w > 774.0 && first.target.w < 850.0 && first.alpha < 0.5);
        assert!(!entrance.settled());
    }
    #[test]
    fn icon_entrance_preserves_aspect_ratio_and_lands_exactly_at_native_geometry() {
        let icon = RectF {
            x: 70.0,
            y: 680.0,
            w: 68.0,
            h: 68.0,
        };
        let mut entrance = Entrance::new(Some(icon));
        let start = entrance.pose(frame());
        assert!((start.target.x + start.target.w / 2.0 - 104.0).abs() < 0.01);
        assert!((start.target.y + start.target.h / 2.0 - 714.0).abs() < 0.01);
        assert!(start.target.w <= icon.w && start.target.h <= icon.h);
        entrance.built();
        entrance.present();
        let mut peak = start.target.w;
        let mut frames = 0;
        while !entrance.settled() {
            entrance.step(1.0 / 60.0);
            let pose = entrance.pose(frame());
            peak = peak.max(pose.target.w);
            assert!((pose.target.w / pose.target.h - 1.5).abs() < 0.001);
            assert!((0.0..=1.0).contains(&pose.alpha));
            frames += 1;
            assert!(frames < 180);
        }
        assert!(frames > 15);
        assert!(peak > frame().w + 1.0 && peak <= frame().w + 8.0);
        let end = entrance.pose(frame());
        assert_eq!(
            (
                end.target.x,
                end.target.y,
                end.target.w,
                end.target.h,
                end.alpha
            ),
            (300.0, 120.0, 900.0, 600.0, 1.0)
        );
    }

    #[test]
    fn android_icon_morph_preserves_crop_and_momentum() {
        if !config::android_test() {
            return;
        }
        let icon = RectF {
            x: 924.,
            y: 980.,
            w: 72.,
            h: 72.,
        };
        for frame in [
            RectF {
                x: 120.,
                y: 100.,
                w: 1680.,
                h: 756.,
            },
            RectF {
                x: 710.,
                y: 90.,
                w: 500.,
                h: 900.,
            },
        ] {
            let mut motion = Entrance::new(Some(icon));
            let start = motion.pose(frame);
            let visible = start.visible_rect();
            assert!((visible.w - icon.w).abs() < 3. && (visible.h - icon.h).abs() < 3.);
            assert!(start.clip.is_some());
            assert!(
                !start.covers((f64::from(visible.x), f64::from(visible.y)).into(), |_| {
                    true
                })
            );
            motion.built();
            motion.present();
            for _ in 0..8 {
                motion.step(1. / 120.);
            }
            let mid = motion.pose(frame);
            let r = mid.visible_rect();
            assert!(r.w > icon.w && r.h > icon.h);
            assert!((mid.target.w / mid.target.h - frame.w / frame.h).abs() < 0.001);
            motion.reverse(false);
            let reversed = motion.pose(frame);
            assert_eq!(reversed.visible_rect(), r);
            assert_eq!(reversed.alpha, mid.alpha);
            motion.step(0.04);
            motion.reverse(true);
            for _ in 0..240 {
                motion.step(1. / 120.);
            }
            let end = motion.pose(frame);
            assert!(motion.settled());
            assert!(end.clip.is_none());
            assert_eq!(end.target, frame);
            assert_eq!(end.alpha, 1.);
        }
    }

    #[test]
    fn android_crop_velocity_matches_native_rebound_at_the_handoff() {
        if !config::android_test() {
            return;
        }
        let icon = RectF {
            x: 250.,
            y: 920.,
            w: 60.,
            h: 60.,
        };
        for frame in [
            RectF {
                x: 0.,
                y: 36.,
                w: 1920.,
                h: 904.,
            },
            RectF {
                x: 580.,
                y: 42.,
                w: 410.,
                h: 930.,
            },
        ] {
            let mut entrance = Entrance::new(Some(icon));
            let dt = 0.0005;
            entrance.progress.snap(1. - dt);
            let before = entrance.pose(frame);
            entrance.progress.snap(1. + dt);
            let after = entrance.pose(frame);
            assert!(before.clip.unwrap().radius < 0.001);
            for (a, b) in [
                (before.visible_rect(), after.visible_rect()),
                (before.target, after.target),
            ] {
                for (low, center, high) in [
                    (a.w, frame.w, b.w),
                    (a.h, frame.h, b.h),
                    (a.x, frame.x, b.x),
                    (a.y, frame.y, b.y),
                ] {
                    // Forward and backward differences should agree within
                    // a few thousandths of a pixel at this sample interval.
                    assert!(((center - low) - (high - center)).abs() < 0.006);
                }
            }
        }
    }

    #[test]
    fn missed_frames_preserve_elapsed_entrance_time_after_first_presentation() {
        let advance = |steps: &[f32]| {
            let mut entrance = Entrance::new(None);
            entrance.built();
            entrance.present();
            entrance.step(1.0 / 60.0);
            for dt in steps {
                entrance.step(*dt);
            }
            entrance.pose(frame())
        };
        let reference = advance(&[1.0 / 120.0; 24]);
        for steps in [vec![0.1, 0.1], vec![0.2], vec![0.02, 0.13, 0.05]] {
            let pose = advance(&steps);
            assert!((pose.target.w - reference.target.w).abs() < 0.01);
            assert!((pose.target.x - reference.target.x).abs() < 0.01);
            assert!((pose.alpha - reference.alpha).abs() < 0.001);
        }
    }
}
