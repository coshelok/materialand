//! A shared elevated pastel capsule; exterior shadow pixels never receive input.
use super::*;

pub fn floating_dock_padding() -> f32 {
    config::design().floating_dock.shadow_padding.ceil()
}
pub(super) fn foreground(theme: &Theme) -> Color {
    if tablet_mode() || smart_dock() {
        theme.on_surface
    } else {
        theme.on_secondary_fixed
    }
}
pub(super) fn surface(theme: &Theme, w: f32, h: f32, opacity: f32) -> Surface {
    let d = &config::design().floating_dock;
    let pad = floating_dock_padding();
    let mut surface = Surface::new((w.ceil() + 2.0 * pad) as u32, (h.ceil() + 2.0 * pad) as u32);
    if smart_dock() {
        surface.fill_round_rect(pad, pad, w, h, 0.0, theme.surface_container);
        return surface;
    }
    surface.shadow_round_rect(
        pad,
        pad,
        w,
        h,
        h / 2.0,
        d.shadow_spread,
        Theme::with_alpha(theme.shadow, theme.shadow.alpha() * opacity),
    );
    let fill = if tablet_mode() || smart_dock() {
        theme.surface_container
    } else {
        Theme::mix(theme.secondary_fixed, theme.primary_fixed, d.tint_mix)
    };
    surface.fill_round_rect(
        pad,
        pad,
        w,
        h,
        h / 2.0,
        Theme::with_alpha(fill, d.background_alpha * opacity),
    );
    surface.stroke_round_rect(
        pad,
        pad,
        w,
        h,
        h / 2.0,
        d.outline_width,
        Theme::with_alpha(foreground(theme), d.outline_alpha * opacity),
    );
    surface
}
