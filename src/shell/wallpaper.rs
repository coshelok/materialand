//! Wallpaper.
use super::*;

impl Shell {
    pub fn render_wallpaper(
        &mut self,
        theme: &Theme,
        w: u32,
        h: u32,
    ) -> (MemoryRenderBuffer, Point<f64, Logical>) {
        // Round the requested size up to a coarse grid. The compositor may
        // report tiny size jitter (e.g. 940x1010 <-> 931x1006) while otherwise
        // idle; regenerating the (expensive) wallpaper for a few pixels of
        // difference would burn the CPU. The buffer is allowed to overhang the
        // output, so rounding up is safe.
        const GRID: u32 = 64;
        let w = w.div_ceil(GRID) * GRID;
        let h = h.div_ceil(GRID) * GRID;
        let key = theme.cache_key();
        let loc = Point::from((0.0, 0.0));
        if self
            .wallpaper
            .as_ref()
            .is_none_or(|e| (e.w, e.h, e.key) != (w, h, key))
        {
            self.wallpaper = Some(WallpaperEntry {
                w,
                h,
                key,
                buffer: paint_wallpaper(theme, w, h).to_memory_buffer(),
            });
        }
        (self.wallpaper.as_ref().unwrap().buffer.clone(), loc)
    }
}

pub(super) fn paint_wallpaper(theme: &Theme, w: u32, h: u32) -> Surface {
    let design = config::design();
    if android_mode() {
        match design.android.wallpaper.as_str() {
            "horizon" => return android::horizon(theme, w, h),
            "bloom" => return android::bloom(theme, w, h),
            _ => {}
        }
    }
    tonal(theme, w, h)
}

pub(super) fn tonal(theme: &Theme, w: u32, h: u32) -> Surface {
    let design = config::design();
    let mut s = Surface::new(w, h);
    s.clear(theme.background);
    let base = Theme::mix(
        theme.background,
        theme.primary_container,
        if theme.is_dark {
            design.wallpaper.primary_mix_dark
        } else {
            design.wallpaper.primary_mix_light
        },
    );
    s.vertical_gradient(
        0.0,
        0.0,
        w as f32,
        h as f32,
        base,
        Theme::mix(
            theme.background,
            theme.tertiary_container,
            design.wallpaper.tertiary_mix,
        ),
    );
    // Broad, soft organic forms echo Android's tonal wallpapers. The same
    // dynamic color roles keep custom wallpaper seeds and variants useful.
    let (wf, hf) = (w as f32, h as f32);
    let mut petal = PathBuilder::new();
    let p = design.wallpaper.petal;
    petal.move_to(p[0] * wf, p[1] * hf);
    petal.cubic_to(
        p[2] * wf,
        p[3] * hf,
        p[4] * wf,
        p[5] * hf,
        p[6] * wf,
        p[7] * hf,
    );
    petal.cubic_to(
        p[8] * wf,
        p[9] * hf,
        p[10] * wf,
        p[11] * hf,
        p[12] * wf,
        p[13] * hf,
    );
    petal.close();
    s.fill_path(
        &petal.finish().expect("wallpaper petal"),
        Theme::mix(
            base,
            theme.secondary_container,
            if theme.is_dark {
                design.wallpaper.petal_mix_dark
            } else {
                design.wallpaper.petal_mix_light
            },
        ),
    );
    // Broad overlapping paper-like forms stay quiet behind labels while
    // giving empty workspace areas a deliberate composition at every ratio.
    for (points, color) in [
        (
            [
                0.12, 1.08, -0.18, 0.60, 0.34, 0.14, 0.59, 0.30, 0.85, 0.48, 0.28, 0.78, 0.60, 1.12,
            ],
            Theme::mix(base, theme.primary_container, 0.88),
        ),
        (
            [
                0.54, 1.12, 0.17, 0.72, 0.65, 0.24, 1.10, 0.10, 0.78, 0.38, 1.13, 0.83, 1.06, 1.10,
            ],
            Theme::mix(base, theme.secondary_container, 0.78),
        ),
        (
            [
                0.62, 1.14, 0.35, 0.83, 0.72, 0.61, 1.12, 0.53, 1.01, 0.83, 0.94, 1.06, 1.10, 1.14,
            ],
            Theme::mix(base, theme.tertiary_container, 0.9),
        ),
    ] {
        let mut shape = PathBuilder::new();
        shape.move_to(points[0] * wf, points[1] * hf);
        shape.cubic_to(
            points[2] * wf,
            points[3] * hf,
            points[4] * wf,
            points[5] * hf,
            points[6] * wf,
            points[7] * hf,
        );
        shape.cubic_to(
            points[8] * wf,
            points[9] * hf,
            points[10] * wf,
            points[11] * hf,
            points[12] * wf,
            points[13] * hf,
        );
        shape.close();
        s.fill_path(&shape.finish().expect("wallpaper fold"), color);
    }
    for (g, color) in [
        (design.wallpaper.glow_one, theme.tertiary_container),
        (design.wallpaper.glow_two, theme.primary_container),
    ] {
        s.radial_glow(
            wf * g[0],
            hf * g[1],
            hf * g[2],
            Theme::with_alpha(color, g[3]),
            Theme::with_alpha(color, 0.0),
        );
    }
    s
}
