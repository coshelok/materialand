//! Vector paths.
use super::*;
pub(super) fn rect(x: f32, y: f32, w: f32, h: f32) -> tiny_skia::Rect {
    tiny_skia::Rect::from_xywh(x, y, w, h)
        .unwrap_or_else(|| tiny_skia::Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap())
}

/// Build a closed polygon path from a list of points.
pub fn polygon_path(points: &[(f32, f32)]) -> Path {
    let mut pb = PathBuilder::new();
    if let Some((&(x0, y0), rest)) = points.split_first() {
        pb.move_to(x0, y0);
        for &(x, y) in rest {
            pb.line_to(x, y);
        }
        pb.close();
    } else {
        pb.move_to(0.0, 0.0);
    }
    pb.finish().unwrap_or_else(|| {
        let mut p = PathBuilder::new();
        p.move_to(0.0, 0.0);
        p.finish().unwrap()
    })
}

pub fn round_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Path {
    row_path(x, y, w, h, radius, radius)
}

/// Connected lists use smaller inner corners and round off both ends.
pub fn row_path(x: f32, y: f32, w: f32, h: f32, top: f32, bottom: f32) -> Path {
    let limit = w.min(h) * 0.5;
    let (a, b) = (top.min(limit).max(0.), bottom.min(limit).max(0.));
    let mut pb = PathBuilder::new();
    if a.max(b) <= 0.01 {
        pb.push_rect(rect(x, y, w, h));
        return pb.finish().unwrap();
    }
    // Cubic quarter circles agree with the rounded shader and pointer test.
    // Quadratics through the corner made a half-height capsule bulge out.
    let (ta, tb) = (a * 0.447_715_2, b * 0.447_715_2);
    pb.move_to(x + a, y);
    pb.line_to(x + w - a, y);
    pb.cubic_to(x + w - ta, y, x + w, y + ta, x + w, y + a);
    pb.line_to(x + w, y + h - b);
    pb.cubic_to(x + w, y + h - tb, x + w - tb, y + h, x + w - b, y + h);
    pb.line_to(x + b, y + h);
    pb.cubic_to(x + tb, y + h, x, y + h - tb, x, y + h - b);
    pb.line_to(x, y + a);
    pb.cubic_to(x, y + ta, x + ta, y, x + a, y);
    pb.close();
    pb.finish().unwrap()
}

/// Material's twelve-lobed silhouette for non-interactive empty states.
pub(crate) fn scallop(x: f32, cy: f32, r: f32) -> Path {
    let mut path = PathBuilder::new();
    for i in 0..192 {
        let a = i as f32 * std::f32::consts::TAU / 192.;
        let radius = r * (0.945 + 0.055 * (12. * a).cos());
        let (dy, dx) = a.sin_cos();
        let (px, py) = (x + radius * dx, cy + radius * dy);
        if i == 0 {
            path.move_to(px, py);
        } else {
            path.line_to(px, py);
        }
    }
    path.close();
    path.finish().unwrap()
}
