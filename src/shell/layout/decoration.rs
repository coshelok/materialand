//! Decoration geometry.
use super::*;
pub fn decor_layout(window: Rectangle<i32, Logical>) -> DecorLayout {
    let design = crate::config::design();
    let content = RectF {
        x: window.loc.x as f32,
        y: window.loc.y as f32,
        w: window.size.w as f32,
        h: window.size.h as f32,
    };
    // Keep integer Wayland placement, rendering and hit rectangles aligned.
    let border = design.window.border.floor();
    let height = design.window.titlebar_height.floor();
    let frame = RectF {
        x: content.x - border,
        y: content.y - height,
        w: content.w + 2.0 * border,
        h: content.h + height + border,
    };
    let titlebar = RectF {
        x: frame.x,
        y: frame.y,
        w: frame.w,
        h: height,
    };
    let hit_radius = design
        .window
        .button_hit_radius
        .max(design.window.control_radius)
        .min(height / 2.0)
        .min(frame.w.max(0.) / 2.);
    let btn_gap = design.window.button_gap.max(hit_radius * 2. + 2.);
    let cy = frame.y + height / 2.0;
    let margin = (design.window.button_radius + design.window.button_margin)
        .max(hit_radius)
        .min(frame.w.max(0.) / 2.);
    let close_x = frame.right() - margin;
    // Retain a drag handle on small dialogs. Drop controls from the left
    // before allowing either a painted icon or its hit disk to overlap.
    let button = |offset: f32| {
        let x = close_x - offset * btn_gap;
        (x - hit_radius >= frame.x + 24.).then_some((x, cy))
    };
    let maximize = button(1.);
    let minimize = button(2.);
    let close = (close_x, cy);
    DecorLayout {
        frame,
        content,
        titlebar,
        minimize,
        maximize,
        close,
        hit_radius,
    }
}

// ---- Hit testing --------------------------------------------------------

pub fn decor_hit(l: &DecorLayout, pos: Point<f64, Logical>) -> DecorHit {
    let design = crate::config::design();
    let (px, py) = (pos.x as f32, pos.y as f32);
    let near = |c: (f32, f32)| {
        let (dx, dy) = (px - c.0, py - c.1);
        dx * dx + dy * dy <= l.hit_radius.powi(2)
    };
    if near(l.close) {
        return DecorHit::Close;
    }
    if l.maximize.is_some_and(near) {
        return DecorHit::Maximize;
    }
    if l.minimize.is_some_and(near) {
        return DecorHit::Minimize;
    }
    // Outer resize bands take precedence over the title bar so every edge is
    // grabbable, including the top one (which otherwise reads as a move).
    let band = design
        .window
        .resize_band
        .min(l.frame.w.min(l.frame.h).max(0.) / 2.);
    if px >= l.frame.x - band
        && px < l.frame.right() + band
        && py >= l.frame.y - band
        && py < l.frame.bottom() + band
    {
        let e = ResizeEdges {
            left: px < l.frame.x + band,
            right: px >= l.frame.right() - band,
            top: py < l.frame.y + band,
            bottom: py >= l.frame.bottom() - band,
        };
        if e != ResizeEdges::default() {
            return DecorHit::Resize(e);
        }
    }
    if l.titlebar.contains(pos) && !l.content.contains(pos) {
        return DecorHit::Move;
    }
    DecorHit::None
}

/// Called only after checking the whole surface tree, including popups.
/// Extend resize out into the shadow, never into client-owned pixels.
pub fn frame_hit(l: &DecorLayout, pos: Point<f64, Logical>, flush: bool) -> DecorHit {
    let (x, y) = (pos.x as f32, pos.y as f32);
    if x >= l.content.x && x < l.content.right() && y >= l.content.y && y < l.content.bottom() {
        return DecorHit::None;
    }
    match decor_hit(l, pos) {
        DecorHit::Resize(_) if flush => {
            if l.titlebar.contains(pos) {
                DecorHit::Move
            } else {
                DecorHit::None
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_resize_uses_the_shadow_and_preserves_every_content_edge() {
        let layout = decor_layout(Rectangle::new((100, 100).into(), (640, 480).into()));
        for (x, y) in [(100., 100.), (100., 300.), (739., 300.), (738., 579.)] {
            assert_eq!(frame_hit(&layout, (x, y).into(), false), DecorHit::None);
        }
        for (x, y, expected) in [
            (94., 300., [true, false, false, false]),
            (746., 300., [false, true, false, false]),
            (200., 586., [false, false, false, true]),
            (200., 51., [false, false, true, false]),
            (95., 51., [true, false, true, false]),
            (744., 585., [false, true, false, true]),
        ] {
            let DecorHit::Resize(edges) = frame_hit(&layout, (x, y).into(), false) else {
                panic!("missing edge at ({x}, {y})");
            };
            assert_eq!([edges.left, edges.right, edges.top, edges.bottom], expected);
            assert_eq!(frame_hit(&layout, (x, y).into(), true), DecorHit::None);
        }
        assert_eq!(frame_hit(&layout, (300., 56.).into(), true), DecorHit::Move);
        assert_eq!(
            frame_hit(&layout, (92., 300.).into(), false),
            DecorHit::None
        );
    }

    #[test]
    fn small_titlebars_keep_the_close_control_inside_the_window() {
        for width in [1, 24, 66, 96, 155, 320] {
            let l = decor_layout(Rectangle::new((50, 90).into(), (width, 210).into()));
            let mut last = l.frame.x;
            for (center, hit) in [
                (l.minimize, DecorHit::Minimize),
                (l.maximize, DecorHit::Maximize),
                (Some(l.close), DecorHit::Close),
            ] {
                if let Some((x, y)) = center {
                    assert!(x - l.hit_radius >= last && x + l.hit_radius <= l.frame.right());
                    assert_eq!(
                        frame_hit(&l, (f64::from(x), f64::from(y)).into(), false),
                        hit
                    );
                    last = x + l.hit_radius;
                }
            }
        }
    }
}
