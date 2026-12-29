//! Clock sheet geometry, shared by rendering and pointer handling.
use super::*;
pub fn calendar_rect(w: f32, h: f32) -> RectF {
    let design = crate::config::design();
    if android_mode() {
        let gap = 16.;
        let y = top_inset() + gap;
        let width = (w - 2. * gap).clamp(
            1.,
            if design.android.clock == "analog" {
                592.
            } else {
                472.
            },
        );
        return RectF {
            x: (home_layout(w, h).area.x - gap)
                .max(gap)
                .min((w - width).max(0.)),
            y,
            w: width,
            h: (h - y - gap).clamp(1., 616.),
        };
    }
    if smart_dock() {
        let gap = 8.0f32.min(w / 8.0).min(h / 8.0);
        let width = design.calendar.width.min((w - 2.0 * gap).max(1.0));
        let bottom = (h - bottom_inset() - gap).max(1.0);
        let height = design.calendar.height.min((bottom - gap).max(1.0));
        return RectF {
            x: w - gap - width,
            y: bottom - height,
            w: width,
            h: height,
        };
    }
    let bar = topbar_rect(w);
    RectF {
        x: bar.x + design.panels.edge_inset,
        y: bar.bottom() + design.panels.edge_inset,
        w: design
            .calendar
            .width
            .min((bar.w - 2.0 * design.panels.edge_inset).max(1.0)),
        h: design
            .calendar
            .height
            .min((h - bar.bottom() - design.panels.bottom_gap).max(1.0)),
    }
}
pub(super) fn nav_rect(card: RectF, action: CalendarAction) -> Option<RectF> {
    let design = crate::config::design();
    let (x, w) = match action {
        CalendarAction::Previous => (
            card.w
                - design.calendar.nav_right
                - 2.0 * design.calendar.nav_width
                - design.calendar.nav_gap,
            design.calendar.nav_width,
        ),
        CalendarAction::Next => (
            card.w - design.calendar.nav_right - design.calendar.nav_width,
            design.calendar.nav_width,
        ),
        CalendarAction::Today | CalendarAction::Cell(_) => return None,
    };
    Some(RectF {
        x: card.x + x,
        y: card.y + design.calendar.nav_y,
        w,
        h: design.calendar.nav_height,
    })
}
pub fn calendar_hit(w: f32, h: f32, pos: Point<f64, Logical>) -> Option<CalendarAction> {
    let card = calendar_rect(w, h);
    if android_mode() {
        return picker::Picker::new(card).hit(pos);
    }
    [CalendarAction::Previous, CalendarAction::Next]
        .into_iter()
        .find(|a| nav_rect(card, *a).is_some_and(|r| r.contains(pos)))
}
