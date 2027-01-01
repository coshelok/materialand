//! A commit-driven window contour; retargeting preserves every spring's velocity.
use super::*;

pub(in crate::shell) struct GeometryMotion {
    edges: [Spring; 4],
    opacity: Spring,
    built: bool,
    presented: bool,
    first_tick: bool,
}
impl GeometryMotion {
    fn edge(value: f32) -> Spring {
        let design = config::design();
        Spring::at(
            value,
            design.motion.window_stiffness,
            design.motion.window_damping,
        )
    }
    pub(super) fn retune(&mut self) {
        let edge = Self::edge(0.);
        for spring in &mut self.edges {
            spring.retune(edge);
        }
        self.opacity.retune(Spring::effects(0.));
    }

    pub(super) fn new(from: RectF, to: RectF, alpha: f32) -> Self {
        let mut motion = Self {
            edges: [from.x, from.y, from.w, from.h].map(Self::edge),
            opacity: Spring::effects(alpha),
            built: false,
            presented: false,
            first_tick: true,
        };
        motion.opacity.set_target(1.0);
        motion.retarget(to);
        motion
    }
    pub(super) fn retarget(&mut self, to: RectF) {
        for (spring, target) in self.edges.iter_mut().zip([to.x, to.y, to.w, to.h]) {
            spring.set_target(target);
        }
    }
    pub(super) fn alpha(&self) -> f32 {
        self.opacity.value().clamp(0.0, 1.0)
    }
    pub(super) fn rect(&self) -> RectF {
        RectF {
            x: self.edges[0].value(),
            y: self.edges[1].value(),
            w: self.edges[2].value().max(1.0),
            h: self.edges[3].value().max(1.0),
        }
    }
    pub(super) fn built(&mut self) {
        self.built = true;
    }
    pub(super) fn presented(&self) -> bool {
        self.presented
    }
    pub(super) fn present(&mut self) {
        self.presented |= self.built;
    }
    pub(in crate::shell) fn step(&mut self, dt: f32) -> bool {
        if !self.presented {
            return true;
        }
        let dt = if std::mem::take(&mut self.first_tick) {
            dt.min(1.0 / 60.0)
        } else {
            dt
        };
        let mut active = self.opacity.step(dt);
        for spring in &mut self.edges {
            active |= spring.step(dt);
        }
        active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contour_waits_for_presentation_and_reverses_without_resetting_velocity() {
        let from = RectF {
            x: 100.0,
            y: 120.0,
            w: 700.0,
            h: 400.0,
        };
        let to = RectF {
            x: 0.0,
            y: 36.0,
            w: 1280.0,
            h: 668.0,
        };
        let mut motion = GeometryMotion::new(from, to, 0.5);
        motion.step(5.0);
        assert_eq!(motion.rect(), from);
        assert_eq!(motion.alpha(), 0.5);
        motion.built();
        motion.present();
        motion.step(5.0);
        let first = motion.rect();
        assert!(first.w > from.w && first.w < to.w);
        let velocities = motion.edges.map(|spring| spring.velocity());
        motion.retarget(from);
        assert_eq!(motion.rect(), first);
        assert_eq!(motion.edges.map(|spring| spring.velocity()), velocities);
        for _ in 0..300 {
            motion.step(1.0 / 120.0);
        }
        assert_eq!(motion.rect(), from);
    }
    #[test]
    fn cover_keeps_content_uniform_while_a_different_aspect_contour_resizes() {
        for source in [
            RectF {
                x: 10.0,
                y: 20.0,
                w: 1200.0,
                h: 700.0,
            },
            RectF {
                x: 20.0,
                y: 40.0,
                w: 500.0,
                h: 900.0,
            },
        ] {
            for width in [300.0, 600.0, 1280.0] {
                let viewport = RectF {
                    x: 100.0,
                    y: 30.0,
                    w: width,
                    h: 650.0,
                };
                let pose = WindowPose::cover(source, viewport, 1.0);
                assert!((pose.target.w / source.w - pose.target.h / source.h).abs() < 0.00001);
                assert!(pose.target.x <= viewport.x + 0.001 && pose.target.y <= viewport.y + 0.001);
                assert!(pose.target.right() >= viewport.right() - 0.001);
                assert!(pose.target.bottom() >= viewport.bottom() - 0.001);
            }
        }
    }
}

#[test]
#[ignore = "writes a synthetic resize/commit motion video; requires ffmpeg"]
fn write_tablet_geometry_motion_preview() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    std::fs::create_dir_all("target/visual-audit").unwrap();
    let theme = ThemeSpec::default().light();
    let mut fonts = Fonts::load().unwrap();
    let normal = RectF {
        x: 360.0,
        y: 225.0,
        w: 1200.0,
        h: 562.0,
    };
    let maximized = RectF {
        x: 0.0,
        y: 40.0,
        w: 1920.0,
        h: 904.0,
    };
    let fullscreen = RectF {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
    };
    let split = RectF {
        x: 0.0,
        y: 40.0,
        w: 954.0,
        h: 904.0,
    };
    let mut source = normal;
    let mut motion = GeometryMotion::new(normal, normal, 1.0);
    motion.built();
    motion.present();
    let fixture = |frame: RectF, fonts: &mut Fonts| {
        let mut image = Surface::new(frame.w as u32, frame.h as u32);
        image.clear(theme.surface_container_low);
        for x in (0..frame.w as usize).step_by(40) {
            image.fill_round_rect(x as f32, 0.0, 1.0, frame.h, 0.0, theme.outline_variant);
        }
        for y in (0..frame.h as usize).step_by(40) {
            image.fill_round_rect(0.0, y as f32, frame.w, 1.0, 0.0, theme.outline_variant);
        }
        image.circle(frame.w / 2.0, frame.h / 2.0, 48.0, theme.primary);
        fonts.draw_text_centered(
            &mut image,
            (frame.w / 2.0, 28.0),
            TextStyle::title_medium(),
            "Native buffer fixture",
            theme.on_surface,
        );
        image
    };
    let mut client = fixture(source, &mut fonts);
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
            "target/visual-audit/tablet-window-modes.mp4",
        ])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = encoder.stdin.take().unwrap();
    let mut csv = String::from("frame,x,y,width,height,scale_x,scale_y\n");
    for index in 0..144 {
        let committed = match index {
            15 | 49 => Some(maximized),
            45 => Some(fullscreen),
            75 => Some(split),
            105 => Some(normal),
            _ => None,
        };
        if let Some(frame) = committed {
            source = frame;
            client = fixture(source, &mut fonts);
            motion.retarget(frame);
        }
        motion.step(1.0 / 60.0);
        motion.step(1.0 / 60.0);
        let contour = motion.rect();
        let pose = WindowPose::cover(source, contour, motion.alpha());
        let sx = pose.target.w / source.w;
        let sy = pose.target.h / source.h;
        assert!((sx - sy).abs() < 0.00001);
        let mut canvas = Surface::new(1920, 1080);
        canvas.clear(theme.background);
        canvas.fill_round_rect(720.0, 976.0, 480.0, 80.0, 40.0, theme.surface_container);
        for i in 0..4 {
            canvas.circle(
                780.0 + i as f32 * 120.0,
                1016.0,
                20.0,
                theme.primary_container,
            );
        }
        let clip = round_rect_path(
            contour.x,
            contour.y,
            contour.w,
            contour.h,
            WindowPose::transition_radius(source, contour),
        );
        canvas.blit(
            &client,
            SkTransform::from_scale(sx, sy).post_translate(pose.target.x, pose.target.y),
            pose.alpha,
            Some(&clip),
        );
        if matches!(index, 15 | 20 | 48 | 52 | 78 | 90 | 108) {
            canvas
                .pixmap
                .save_png(format!(
                    "target/visual-audit/tablet-window-mode-{index}.png"
                ))
                .unwrap();
        }
        csv.push_str(&format!(
            "{index},{},{},{},{},{sx},{sy}\n",
            contour.x, contour.y, contour.w, contour.h
        ));
        input.write_all(canvas.pixmap.data()).unwrap();
    }
    drop(input);
    assert!(encoder.wait().unwrap().success());
    std::fs::write("target/visual-audit/tablet-window-modes.csv", csv).unwrap();
}
