//! Original scalable wallpapers. Drawn once per output bucket and palette.
//! Coordinates use fractions of the canvas except for round objects, which
//! keep their proportions on tall and very wide displays.
use super::*;
use tiny_skia::{FillRule, GradientStop, LinearGradient, Paint, SpreadMode};

fn color(rgb: u32) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
}

struct Scene<'a> {
    s: Surface,
    w: f32,
    h: f32,
    t: &'a Theme,
    seed: u32,
}

impl<'a> Scene<'a> {
    fn new(t: &'a Theme, w: u32, h: u32) -> Self {
        Self {
            s: Surface::new(w, h),
            w: w as f32,
            h: h as f32,
            t,
            seed: 34631,
        }
    }
    fn ink(&self, light: u32, dark: u32) -> Color {
        color(if self.t.is_dark { dark } else { light })
    }
    fn next(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16_777_216.
    }
    fn wash(&mut self, shape: &Path, start: (f32, f32), end: (f32, f32), stops: &[(f32, Color)]) {
        let point = |p: (f32, f32)| tiny_skia::Point::from_xy(p.0 * self.w, p.1 * self.h);
        let stops = stops
            .iter()
            .map(|(f, c)| GradientStop::new(*f, *c))
            .collect();
        if let Some(shader) = LinearGradient::new(
            point(start),
            point(end),
            stops,
            SpreadMode::Pad,
            SkTransform::identity(),
        ) {
            self.s.pixmap.fill_path(
                shape,
                &Paint {
                    shader,
                    anti_alias: true,
                    ..Default::default()
                },
                FillRule::Winding,
                SkTransform::identity(),
                None,
            );
        }
    }
    fn sky(&mut self) {
        let (w, h) = (self.w, self.h);
        let (cx, cy) = (w * 0.708, h * 0.253);
        let r = h.min(w) * 0.074;
        let sky = Theme::mix(self.ink(0x82c4e7, 0x0d163b), self.t.primary_container, 0.12);
        let dusk = self.ink(0xffdfbc, 0xe192ac);
        let disk = self.ink(0xfffbe0, 0xfff2d9);
        self.wash(
            &round_rect_path(0., 0., w, h, 0.),
            (0., 0.),
            (0., 0.56),
            &[
                (0., sky),
                (0.43, self.ink(0xbde2ee, 0x304f89)),
                (0.73, dusk),
                (1., self.ink(0xfbaa8b, 0x7d608e)),
            ],
        );
        if self.t.is_dark {
            for _ in 0..180 {
                let (x, y) = (w * self.next(), h * self.next() * 0.32);
                let a = self.next().powi(3);
                let size = (0.45 + a) * h / 1080.;
                self.s
                    .circle(x, y, size, Theme::with_alpha(disk, 0.25 + a * 0.68));
                // The star itself is enough in the wallpaper picker. Avoid
                // subpixel glow rectangles in tiny-skia's hairline rasterizer.
                if a > 0.94 && size * 6. >= 1.5 {
                    self.s.radial_glow(
                        x,
                        y,
                        size * 6.,
                        Theme::with_alpha(disk, 0.38),
                        Theme::with_alpha(disk, 0.),
                    );
                }
            }
        }
        let glow = self.ink(0xffd18a, 0xecd4ff);
        for (size, opacity) in [(7., 0.25), (4.5, 0.32), (2., 0.38)] {
            self.s.radial_glow(
                cx,
                cy,
                r * size,
                Theme::with_alpha(glow, opacity),
                Theme::with_alpha(glow, 0.),
            );
        }
        self.s.circle(cx, cy, r, disk);
        // Long, fine cloud bands, illuminated along their upper edge.
        for (x, y, len, rise) in [
            (0.03, 0.317, 0.29, 0.019),
            (0.33, 0.264, 0.17, 0.013),
            (0.465, 0.245, 0.09, 0.006),
            (0.53, 0.288, 0.196, 0.007),
            (0.73, 0.197, 0.245, 0.013),
            (0.88, 0.185, 0.18, 0.008),
            (0.31, 0.334, 0.38, 0.011),
            (0.68, 0.38, 0.29, 0.012),
        ] {
            let (x, y, l, k) = (x * w, y * h, len * w, rise * h);
            let mut p = PathBuilder::new();
            p.move_to(x, y);
            p.cubic_to(
                x + l * 0.23,
                y - k * 0.28,
                x + l * 0.19,
                y - k * 0.15,
                x + l * 0.26,
                y - k * 0.45,
            );
            p.cubic_to(
                x + l * 0.32,
                y - k * 0.77,
                x + l * 0.35,
                y - k * 0.37,
                x + l * 0.39,
                y - k * 0.64,
            );
            p.cubic_to(
                x + l * 0.54,
                y - k * 1.6,
                x + l * 0.64,
                y - k * 0.2,
                x + l * 0.76,
                y - k * 0.2,
            );
            p.line_to(x + l, y);
            p.close();
            self.s.fill_path(
                &p.finish().unwrap(),
                Theme::with_alpha(
                    self.ink(0xffffff, 0xfcbbd4),
                    if self.t.is_dark { 0.20 } else { 0.48 },
                ),
            );
        }
        for (x, y, d) in [
            (0.605, 0.186, 0.011),
            (0.579, 0.201, 0.0075),
            (0.563, 0.189, 0.0045),
            (0.621, 0.165, 0.005),
        ] {
            let (x, y, d) = (x * w, y * h, d * h);
            let mut p = PathBuilder::new();
            p.move_to(x - d, y);
            p.quad_to(x - d * 0.27, y - d * 0.08, x, y + d * 0.3);
            p.quad_to(x + d * 0.32, y - d * 0.34, x + d * 1.13, y - d * 0.33);
            p.quad_to(x + d * 0.34, y - d * 0.04, x, y + d * 0.58);
            p.close();
            self.s
                .fill_path(&p.finish().unwrap(), self.ink(0x456482, 0x162448));
        }
    }

    /// Subdivide in screen space to keep summits angular at all resolutions.
    fn crag(
        &mut self,
        path: &mut PathBuilder,
        a: (f32, f32),
        b: (f32, f32),
        rough: f32,
        depth: u8,
    ) {
        if depth == 0 {
            path.line_to(b.0 * self.w, b.1 * self.h);
            return;
        }
        let t = 0.36 + self.next() * 0.28;
        let mid = (
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t + (self.next() - 0.5) * rough,
        );
        self.crag(path, a, mid, rough * 0.57, depth - 1);
        self.crag(path, mid, b, rough * 0.57, depth - 1);
    }
    fn ridge(&mut self, peaks: &[(f32, f32)], foot: f32, rough: f32, light: Color, shadow: Color) {
        let mut p = PathBuilder::new();
        p.move_to(peaks[0].0 * self.w, peaks[0].1 * self.h);
        for pair in peaks.windows(2) {
            self.crag(&mut p, pair[0], pair[1], rough, 5);
        }
        p.line_to(peaks.last().unwrap().0 * self.w, foot * self.h);
        p.line_to(peaks[0].0 * self.w, foot * self.h);
        p.close();
        let top = peaks.iter().map(|p| p.1).fold(foot, f32::min);
        self.wash(
            &p.finish().unwrap(),
            (0., top),
            (0., foot),
            &[(0., light), (1., shadow)],
        );
    }
    fn peaks(&mut self) {
        let (w, h) = (self.w, self.h);
        let haze = self.ink(0xffcfb2, 0xd18cad);
        let violet = self.ink(0x997c9e, 0x4f4f89);
        self.ridge(
            &[
                (0., 0.37),
                (0.14, 0.31),
                (0.27, 0.46),
                (0.36, 0.385),
                (0.414, 0.421),
                (0.482, 0.351),
                (0.545, 0.397),
                (0.604, 0.33),
                (0.649, 0.39),
                (0.678, 0.365),
                (0.718, 0.41),
                (0.8, 0.336),
                (0.88, 0.4),
                (1., 0.28),
            ],
            0.66,
            0.03,
            self.ink(0xdd9c9b, 0x806395),
            haze,
        );
        let pale = self.ink(0xf5ada3, 0xbc85af);
        let mut peak = |left: (f32, f32), top: (f32, f32), right: (f32, f32), lit_left: bool| {
            self.ridge(
                &[left, top, right],
                0.64,
                0.031,
                self.ink(0x566299, 0x303975),
                pale,
            );
            let base = if lit_left { left } else { right };
            let dx = base.0 - top.0;
            let dy = base.1 - top.1;
            let mut facet = PathBuilder::new();
            facet.move_to(top.0 * w, top.1 * h);
            let mut last = top;
            let sunlit = 0.56 + self.next() * 0.26;
            for (x, y) in [
                (0.13, 0.18),
                (0.14, 0.24),
                (0.28, 0.36),
                (0.39, 0.48),
                (0.52, 0.67),
                (sunlit, 0.88),
                (0.48, 0.74),
                (0.28, 0.51),
                (0.43, 0.81),
                (0.18, 0.56),
                (0.12, 0.38),
                (0.10, 0.44),
                (-0.09, 0.34),
                (-0.02, 0.24),
                (-0.04, 0.18),
                (0.02, 0.1),
                (0., 0.),
            ] {
                let x = if y == 0. {
                    0.
                } else {
                    x + (self.next() - 0.5) * 0.11
                };
                let point = (top.0 + x * dx, top.1 + y * dy);
                self.crag(&mut facet, last, point, 0.016, 3);
                last = point;
            }
            facet.close();
            self.wash(
                &facet.finish().unwrap(),
                top,
                base,
                &[
                    (0., self.ink(0xffe7c7, 0xffcfdd)),
                    (0.6, pale),
                    (1., violet),
                ],
            );
        };
        peak((0.23, 0.57), (0.379, 0.324), (0.524, 0.555), false);
        peak((0.65, 0.55), (0.825, 0.297), (0.96, 0.488), true);
        peak((0.755, 0.53), (0.914, 0.235), (1.05, 0.444), true);
        peak((-0.03, 0.47), (0.078, 0.254), (0.294, 0.53), false);
        self.ridge(
            &[
                (0., 0.34),
                (0.18, 0.43),
                (0.263, 0.375),
                (0.326, 0.46),
                (0.377, 0.436),
                (0.51, 0.53),
                (0.578, 0.439),
                (0.663, 0.505),
                (0.71, 0.482),
                (0.747, 0.51),
                (0.817, 0.408),
                (0.872, 0.446),
                (1., 0.325),
            ],
            0.65,
            0.024,
            self.ink(0x535e91, 0x263164),
            self.ink(0xf5b4ac, 0x9d73a8),
        );
        self.ridge(
            &[
                (0., 0.37),
                (0.077, 0.422),
                (0.114, 0.405),
                (0.236, 0.508),
                (0.3, 0.495),
                (0.392, 0.56),
                (0.458, 0.53),
                (0.559, 0.582),
                (0.68, 0.56),
                (0.74, 0.585),
                (0.8, 0.54),
                (0.85, 0.518),
                (0.94, 0.42),
                (1., 0.39),
            ],
            0.654,
            0.015,
            self.ink(0x305884, 0x1e2c5e),
            self.ink(0xa6a6bc, 0x6a638f),
        );
        // A narrow strip of mist separates the far shore from the lake.
        let mist = self.ink(0xffddbe, 0xdeb5e0);
        self.s.vertical_gradient(
            0.,
            0.55 * h,
            w,
            0.103 * h,
            Theme::with_alpha(mist, 0.),
            Theme::with_alpha(mist, 0.62),
        );
    }
    fn lake(&mut self) {
        let (w, h) = (self.w, self.h);
        let y = 0.649 * h;
        let water = self.ink(0x48839c, 0x24386c);
        self.wash(
            &round_rect_path(0., y, w, h - y, 0.),
            (0., 0.649),
            (0., 1.0),
            &[
                (0., self.ink(0xfce1c4, 0xbb92c3)),
                (0.13, self.ink(0xe4b5ac, 0x645789)),
                (0.46, water),
                (1., self.ink(0x12435e, 0x101b43)),
            ],
        );
        let sun = self.ink(0xffefb4, 0xf7deff);
        self.s.radial_glow(
            0.708 * w,
            y,
            0.22 * h,
            Theme::with_alpha(sun, 0.4),
            Theme::with_alpha(sun, 0.),
        );
        for i in 0..410 {
            let shine = i < 110;
            let d = self.next().powi(2);
            let x = if shine {
                0.708 + (self.next() - 0.5) * (0.03 + d * 0.15)
            } else {
                self.next()
            };
            let length = 0.002 + self.next() * if shine { 0.027 } else { 0.06 };
            let thickness = 0.0007 + self.next() * 0.0016;
            let alpha = self.next() * if shine { 0.85 } else { 0.25 };
            self.s.fill_round_rect(
                (x - length * 0.5) * w,
                y + d * h * 0.34,
                length * w,
                thickness * h,
                thickness * h * 0.5,
                Theme::with_alpha(sun, alpha * (1. - d)),
            );
        }
    }

    fn pine(&mut self, p: &mut PathBuilder, x: f32, y: f32, height: f32) {
        // Trace a single clockwise outline so neighboring crowns overlap
        // without punching holes in one another.
        let mut left = [(0., 0.); 14];
        p.move_to(x, y - height);
        for i in 0..7 {
            let t = (i + 1) as f32 / 7.;
            let spread = height * (0.01 + t * (0.1 + self.next() * 0.084));
            let dy = y - height * (1. - t);
            p.line_to(x + spread, dy);
            p.line_to(x + spread * 0.42, dy - height * 0.043);
            left[2 * i] = (x - spread, dy);
            left[2 * i + 1] = (x - spread * 0.42, dy - height * 0.043);
        }
        p.line_to(x, y);
        for (u, v) in left.into_iter().rev() {
            p.line_to(u, v)
        }
        p.close();
    }
    fn forest(&mut self, edge: &[(f32, f32)], size: f32, color: Color) {
        let mut p = PathBuilder::new();
        p.move_to(edge[0].0 * self.w, edge[0].1 * self.h);
        for pair in edge.windows(2) {
            self.crag(&mut p, pair[0], pair[1], size * 0.42, 5);
        }
        let base = edge.last().unwrap().1.max(edge[0].1);
        let first = edge[0].0;
        let last = edge.last().unwrap().0;
        // Mid-distance banks taper into the lake instead of ending in a
        // ruler-straight horizontal cut. Foreground banks remain offscreen.
        if base < 1.0 {
            let depth = (size * 1.6).clamp(0.018, 0.05);
            let mid = (first + last) * 0.5;
            if first == 0.0 {
                p.line_to(last * self.w, base * self.h);
                p.quad_to(
                    mid * self.w,
                    (base + depth * 0.9) * self.h,
                    first * self.w,
                    (base + depth) * self.h,
                );
            } else {
                p.line_to(last * self.w, (base + depth) * self.h);
                p.quad_to(
                    mid * self.w,
                    (base + depth * 0.9) * self.h,
                    first * self.w,
                    base * self.h,
                );
            }
        } else {
            p.line_to(last * self.w, base * self.h);
            p.line_to(first * self.w, base * self.h);
        }
        p.close();
        let mut trees = PathBuilder::new();
        for pair in edge.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let count =
                (((b.0 - a.0) * self.w / (size * self.h * 0.10)).abs() as usize).clamp(2, 120);
            for i in 0..count {
                let t = i as f32 / count as f32;
                let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                let height = size * (0.38 + self.next().powi(2) * 0.92);
                self.pine(
                    &mut trees,
                    x * self.w,
                    (y + size * 0.24).min(base) * self.h,
                    height * self.h,
                );
            }
        }
        self.s.fill_path(&p.finish().unwrap(), color);
        self.s.fill_path(&trees.finish().unwrap(), color);
    }
    fn shores(&mut self) {
        let far = self.ink(0x33557c, 0x283865);
        let mid = self.ink(0x184562, 0x14254e);
        let near = self.ink(0x0b3249, 0x0b1536);
        self.forest(
            &[
                (0., 0.437),
                (0.14, 0.52),
                (0.19, 0.534),
                (0.34, 0.595),
                (0.39, 0.609),
                (0.5, 0.654),
            ],
            0.014,
            far,
        );
        self.forest(
            &[(0.785, 0.653), (0.855, 0.594), (0.91, 0.573), (1.0, 0.471)],
            0.013,
            far,
        );
        self.forest(
            &[
                (0., 0.524),
                (0.103, 0.577),
                (0.187, 0.593),
                (0.255, 0.65),
                (0.315, 0.661),
                (0.371, 0.708),
            ],
            0.029,
            mid,
        );
        self.forest(&[(0.84, 0.711), (0.918, 0.641), (1., 0.604)], 0.031, mid);
        self.forest(
            &[
                (0., 0.643),
                (0.073, 0.73),
                (0.148, 0.796),
                (0.222, 0.867),
                (0.331, 1.05),
            ],
            0.066,
            near,
        );
        self.forest(
            &[(0.735, 1.06), (0.86, 0.926), (0.96, 0.783), (1., 0.757)],
            0.067,
            near,
        );
        let mut front = PathBuilder::new();
        for (x, y, height) in [
            (0.007, 0.76, 0.32),
            (0.034, 0.78, 0.23),
            (0.057, 0.79, 0.25),
            (0.097, 0.83, 0.16),
            (0.129, 0.87, 0.195),
            (0.173, 0.94, 0.138),
            (0.907, 0.94, 0.16),
            (0.93, 0.92, 0.124),
            (0.977, 0.878, 0.336),
            (0.998, 0.878, 0.248),
        ] {
            self.pine(&mut front, x * self.w, y * self.h, height * self.h);
        }
        self.s.fill_path(&front.finish().unwrap(), near);
    }
}

pub(in crate::shell) fn horizon(t: &Theme, w: u32, h: u32) -> Surface {
    let mut scene = Scene::new(t, w, h);
    scene.sky();
    scene.peaks();
    scene.lake();
    scene.shores();
    scene.s
}

/// The compositor draws the photograph at its native resolution, including
/// the overlaid contrast ramps. Resizing an output changes only GPU geometry.
pub(in crate::shell) fn bloom_photo(dark: bool) -> &'static Surface {
    use std::sync::OnceLock;
    static DAY: OnceLock<Surface> = OnceLock::new();
    static NIGHT: OnceLock<Surface> = OnceLock::new();
    let (cache, bytes): (_, &[u8]) = if dark {
        (
            &NIGHT,
            include_bytes!("../../../assets/wallpapers/bloom-dark.jpg"),
        )
    } else {
        (
            &DAY,
            include_bytes!("../../../assets/wallpapers/bloom-light.jpg"),
        )
    };
    cache.get_or_init(|| {
        let mut photo = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
            .expect("bundled Bloom wallpaper")
            .into_rgba8();
        let size = tiny_skia::IntSize::from_wh(photo.width(), photo.height()).unwrap();
        let veil = if dark {
            [8u32, 13, 35]
        } else {
            [228, 238, 255]
        };
        let stride = photo.width() as usize * 4;
        for (i, row) in photo.as_mut().chunks_exact_mut(stride).enumerate() {
            let y = i as f32 / size.height() as f32;
            let density = ((1. - y / 0.18) * 0.67).max((y - 0.66) / 0.34 * 0.50);
            if density <= 0. {
                continue;
            }
            let a = (256. * density).round() as u32;
            for pixel in row.as_chunks_mut::<4>().0 {
                for c in 0..3 {
                    pixel[c] = ((u32::from(pixel[c]) * (256 - a) + veil[c] * a + 128) >> 8) as u8;
                }
            }
        }
        Surface {
            pixmap: tiny_skia::Pixmap::from_vec(photo.into_raw(), size).unwrap(),
        }
    })
}

/// The picker and the CPU reference views use the same picture and crop.
pub(in crate::shell) fn bloom(t: &Theme, w: u32, h: u32) -> Surface {
    let photo = &bloom_photo(t.is_dark).pixmap;
    let mut surface = Surface::new(w, h);
    let (w, h) = (w as f32, h as f32);
    let (pw, ph) = (photo.width() as f32, photo.height() as f32);
    let scale = (w / pw).max(h / ph);
    let transform = SkTransform::from_scale(scale, scale)
        .post_translate((w - pw * scale) * 0.46, (h - ph * scale) * 0.5);
    surface.pixmap.draw_pixmap(
        0,
        0,
        photo.as_ref(),
        &tiny_skia::PixmapPaint {
            quality: tiny_skia::FilterQuality::Bilinear,
            blend_mode: tiny_skia::BlendMode::Source,
            ..Default::default()
        },
        transform,
        None,
    );
    surface
}
