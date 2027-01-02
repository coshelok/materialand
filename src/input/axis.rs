//! Scroll frames retain source, high-resolution deltas and finger-stop events.
use super::*;
use smithay::{
    backend::input::{Axis, AxisRelativeDirection, AxisSource, Device, Event, PointerAxisEvent},
    input::pointer::AxisFrame,
};
pub fn on_pointer_axis<B: InputBackend>(state: &mut State, event: B::PointerAxisEvent) {
    if state.shell.dismiss_starting() {
        return;
    }
    if state.shell.editing_widgets() || state.shell.editing_tiles() {
        return;
    }
    state.super_tap.cancel();
    super::cancel_swipe(state);
    let invert = crate::config::design().input.touchpad.invert_scroll;
    if let Some(switcher) = &mut state.switcher {
        let axis = if event
            .amount(Axis::Horizontal)
            .is_some_and(|v| v.abs() > 0.01)
        {
            Axis::Horizontal
        } else {
            Axis::Vertical
        };
        switcher.scroll(launcher_delta(
            event.source(),
            event.amount(axis),
            event.amount_v120(axis),
            invert,
        ));
        return;
    }
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let menu_point = state.shell.app_menu_point(w, h, state.cursor);
    if let Some(menu) = &mut state.shell.app_menu {
        if state.swallowed_buttons.is_empty() && menu.layout(w, h).rect.contains(menu_point) {
            let delta = launcher_delta(
                event.source(),
                event.amount(Axis::Vertical),
                event.amount_v120(Axis::Vertical),
                invert,
            );
            menu.scroll(delta, w, h);
        }
        return;
    }
    if !state.session_mode && event.source() == AxisSource::Continuous {
        let sign = scroll_sign(AxisSource::Finger, invert);
        if super::touchpad_scroll::nested_home(
            state,
            event.device().id(),
            event.amount(Axis::Horizontal).unwrap_or_default() * sign,
            event.amount(Axis::Vertical).unwrap_or_default() * sign,
            event.time_msec(),
        ) {
            return;
        }
    }
    if event.source() == AxisSource::Finger {
        let sign = scroll_sign(event.source(), invert);
        if super::touchpad_scroll::input(
            state,
            event.device().id(),
            event.amount(Axis::Horizontal).map(|v| v * sign),
            event.amount(Axis::Vertical).map(|v| v * sign),
            event.time_msec(),
        ) {
            return;
        }
    } else {
        super::stop_touchpad_scroll(state);
    }
    if !matches!(state.interaction, Interaction::None) || state.shortcut_drag.is_some() {
        return;
    }
    if state.shell.calendar.open
        || state.shell.power_open
        || state.shell.brightness_open
        || !state.swallowed_buttons.is_empty()
    {
        return;
    }

    if state.overview.open {
        let axis = if event
            .amount(Axis::Horizontal)
            .is_some_and(|v| v.abs() > 0.01)
        {
            Axis::Horizontal
        } else {
            Axis::Vertical
        };
        let delta = launcher_delta(
            event.source(),
            event.amount(axis),
            event.amount_v120(axis),
            invert,
        );
        state.overview.scroll(delta, state.shell.reduce_motion);
        return;
    }
    if state.shell.quick_settings_open && !state.pointer.is_grabbed() {
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let delta = launcher_delta(
            event.source(),
            event.amount(Axis::Vertical),
            event.amount_v120(Axis::Vertical),
            invert,
        ) as f32;
        let pos = state
            .shell
            .quick_settings_placement(w, h, state.shell.quick_settings_progress())
            .unmap(state.cursor);
        if shell::shade_split(w) && shell::notification_panel(w, h).contains(pos) {
            state.shell.scroll_notifications(delta, w, h);
        } else if shell::quick_settings_rect(w, h).contains(pos) {
            let max = state.shell.shade_scroll_limit(w, h);
            state.shell.scroll_shade(delta, max);
        }
        return;
    }
    if state.shell.launcher_open && !state.pointer.is_grabbed() {
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let pos = state
            .shell
            .launcher_placement(w, h, state.shell.launcher_progress())
            .unmap(state.cursor);
        if state.shell.result_layout(w, h).viewport.contains(pos) {
            let delta = launcher_delta(
                event.source(),
                event.amount(Axis::Vertical),
                event.amount_v120(Axis::Vertical),
                invert,
            );
            state.shell.scroll_launcher(w, h, delta as f32);
        }
        return;
    }
    if !matches!(
        super::target::target(state, state.cursor),
        super::target::Target::Window(crate::desktop::hit_test::WindowHit::Client { .. })
    ) && !state.pointer.is_grabbed()
    {
        return;
    }
    let mut frame = AxisFrame::new(event.time_msec()).source(event.source());
    for axis in [Axis::Horizontal, Axis::Vertical] {
        frame = append_axis(
            frame,
            axis,
            event.source(),
            event.amount(axis),
            event.amount_v120(axis),
            event.relative_direction(axis),
            invert,
        );
    }
    let pointer = state.pointer.clone();
    pointer.axis(state, frame);
    pointer.frame(state);
}

fn scroll_sign(source: AxisSource, invert: bool) -> f64 {
    if invert && source == AxisSource::Finger {
        -1.0
    } else {
        1.0
    }
}

fn launcher_delta(
    source: AxisSource,
    amount: Option<f64>,
    discrete: Option<f64>,
    invert: bool,
) -> f64 {
    let delta = if matches!(source, AxisSource::Wheel | AxisSource::WheelTilt) {
        discrete
            .map(|value| value * 84.0 / 120.0)
            .unwrap_or_else(|| amount.unwrap_or(0.0) * 4.0)
    } else {
        amount.unwrap_or(0.0)
    };
    delta * scroll_sign(source, invert)
}

fn append_axis(
    mut frame: AxisFrame,
    axis: Axis,
    source: AxisSource,
    raw: Option<f64>,
    discrete: Option<f64>,
    direction: AxisRelativeDirection,
    invert: bool,
) -> AxisFrame {
    let sign = scroll_sign(source, invert);
    let amount = raw.unwrap_or_else(|| discrete.unwrap_or(0.0) * 15.0 / 120.0) * sign;
    if amount != 0.0 {
        let direction = if sign < 0.0 {
            match direction {
                AxisRelativeDirection::Identical => AxisRelativeDirection::Inverted,
                AxisRelativeDirection::Inverted => AxisRelativeDirection::Identical,
            }
        } else {
            direction
        };
        frame = frame
            .value(axis, amount)
            .relative_direction(axis, direction);
        if let Some(value) = discrete {
            frame = frame.v120(axis, (value * sign) as i32);
        }
    } else if source == AxisSource::Finger && raw == Some(0.0) {
        frame = frame.stop(axis);
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launcher_matches_client_scroll_direction_without_changing_wheel_speed() {
        assert_eq!(
            launcher_delta(AxisSource::Finger, Some(9.25), None, true),
            -9.25
        );
        assert_eq!(
            launcher_delta(AxisSource::Finger, Some(9.25), None, false),
            9.25
        );
        for source in [AxisSource::Wheel, AxisSource::WheelTilt] {
            assert_eq!(launcher_delta(source, None, Some(120.0), true), 84.0);
            assert_eq!(launcher_delta(source, Some(3.0), None, true), 12.0);
        }
    }
    #[test]
    fn inversion_applies_only_to_finger_scrolling_and_preserves_precision() {
        for source in [
            AxisSource::Finger,
            AxisSource::Wheel,
            AxisSource::WheelTilt,
            AxisSource::Continuous,
        ] {
            for invert in [false, true] {
                let frame = append_axis(
                    AxisFrame::new(42).source(source),
                    Axis::Vertical,
                    source,
                    Some(0.125),
                    Some(120.0),
                    AxisRelativeDirection::Identical,
                    invert,
                );
                let expected = if invert && source == AxisSource::Finger {
                    -1.0
                } else {
                    1.0
                };
                assert_eq!(frame.axis.1, 0.125 * expected);
                assert_eq!(frame.v120.unwrap().1, (120.0 * expected) as i32);
                assert_eq!(
                    frame.relative_direction.1,
                    if expected < 0.0 {
                        AxisRelativeDirection::Inverted
                    } else {
                        AxisRelativeDirection::Identical
                    }
                );
                assert_eq!(frame.source, Some(source));
                assert_eq!(frame.time, 42);
            }
        }
    }
    #[test]
    fn horizontal_motion_inverts_and_finger_stop_events_survive() {
        let frame = append_axis(
            AxisFrame::new(1),
            Axis::Horizontal,
            AxisSource::Finger,
            Some(-3.5),
            None,
            AxisRelativeDirection::Inverted,
            true,
        );
        assert_eq!(frame.axis.0, 3.5);
        assert_eq!(frame.relative_direction.0, AxisRelativeDirection::Identical);
        let frame = append_axis(
            frame,
            Axis::Vertical,
            AxisSource::Finger,
            Some(0.0),
            None,
            AxisRelativeDirection::Identical,
            true,
        );
        assert!(frame.stop.1);
        assert!(frame.v120.is_none());
        let absent = append_axis(
            AxisFrame::new(1),
            Axis::Vertical,
            AxisSource::Finger,
            None,
            None,
            AxisRelativeDirection::Identical,
            true,
        );
        assert!(!absent.stop.1);
    }
}
