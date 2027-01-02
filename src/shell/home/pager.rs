//! Android page indicator. The leading edge reaches the next dot at
//! halfway, then the trailing edge catches up. Both use the held position.
use super::layout::HomeLayout;
use super::*;
use crate::motion::smooth_opacity;

pub(super) struct Pager {
    pub(super) visibility: Spring,
    arrows: LayerCache,
}

impl Default for Pager {
    fn default() -> Self {
        Self {
            visibility: Spring::effects(0.),
            arrows: Default::default(),
        }
    }
}

pub(super) fn span(position: f32, gap: f32) -> (f32, f32) {
    let page = position.floor();
    let t = 2. * (position - page);
    (
        (page + smooth_opacity(t - 1.)) * gap,
        (page + smooth_opacity(t)) * gap,
    )
}

impl Shell {
    pub(crate) fn hover_page_indicator(&mut self, p: Option<Point<f64, Logical>>) {
        let over = p.is_some_and(|p| {
            let (w, h) = self.home.last_size;
            let l = home_layout(w, h);
            p.x >= f64::from(l.previous.x - 16.)
                && p.x <= f64::from(l.next.right() + 16.)
                && p.y >= f64::from(l.previous.y - 16.)
                && p.y <= f64::from(l.previous.bottom() + 8.)
                && self.home_pages(w, h) > 1
        });
        let motion = &mut self.home.pager.visibility;
        motion.set_target(if over { 1. } else { 0. });
        if self.reduce_motion {
            motion.finish();
        }
    }

    pub(super) fn page_arrows(
        &mut self,
        frame: &mut OverlayFrame,
        l: HomeLayout,
        pages: usize,
        t: &Theme,
        fonts: &mut Fonts,
    ) {
        let pager = &mut self.home.pager;
        let alpha = if self.dragged_identity.is_some() {
            1.
        } else {
            pager.visibility.value().clamp(0., 1.)
        };
        if alpha < 0.001 {
            return;
        }
        let can_go = [self.home.page > 0, self.home.page + 1 < pages];
        let w = (l.next.right() - l.previous.x).ceil().max(1.);
        let h = l.previous.h.ceil().max(1.);
        let key = KeyHash::new()
            .u64(t.cache_key())
            .bool(can_go[0])
            .bool(can_go[1])
            .f32(w)
            .f32(h)
            .finish();
        if !pager.arrows.select(key) {
            let mut s = Surface::new(w as u32, h as u32);
            for (i, (r, glyph)) in [(l.previous, "chevron_left"), (l.next, "chevron_right")]
                .into_iter()
                .enumerate()
            {
                let cx = r.x - l.previous.x + r.w / 2.;
                if can_go[i] {
                    s.circle(
                        cx,
                        h / 2.,
                        r.w.min(r.h) * 0.46,
                        Theme::with_alpha(t.on_surface, 0.14),
                    );
                }
                fonts.draw_icon_centered(
                    &mut s,
                    cx,
                    h / 2.,
                    glyph,
                    config::design().home.nav_icon_size,
                    Theme::with_alpha(t.on_surface, if can_go[i] { 1. } else { 0.42 }),
                );
            }
            pager.arrows.store(CachedLayer {
                key,
                buffer: s.to_memory_buffer(),
                surface: s,
            });
        }
        frame.pieces.push((
            LayerFrame {
                rounded: None,
                buffer: pager.arrows.as_ref().unwrap().buffer.clone(),
                source: None,
                loc: (f64::from(l.previous.x), f64::from(l.previous.y)).into(),
                size: Some((w as i32, h as i32).into()),
            },
            alpha,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indicator_bridges_two_centers_without_overshooting() {
        for (x, a, b) in [
            (0., 0., 0.),
            (0.25, 0., 6.),
            (0.5, 0., 12.),
            (0.75, 6., 12.),
            (1., 12., 12.),
        ] {
            assert_eq!(span(x, 12.), (a, b));
        }
    }
}
