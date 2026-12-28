//! Pointer movement belongs to the initial press. A click on a maximized or
//! split titlebar does not detach it. A drag restores beneath the same hand.
use super::*;

fn restore_anchor(
    pointer: Point<f64, Logical>,
    geometry: Rectangle<i32, Logical>,
    size: Size<i32, Logical>,
) -> Point<i32, Logical> {
    let fraction =
        ((pointer.x - f64::from(geometry.loc.x)) / f64::from(geometry.size.w.max(1))).clamp(0., 1.);
    // The titlebar of an SSD window lies above the client, so keep negative
    // vertical offsets. A client may also start a move from its content.
    let y = (pointer.y - f64::from(geometry.loc.y)).min(f64::from(size.h.max(1) - 1));
    (pointer - Point::from((fraction * f64::from(size.w), y))).to_i32_round()
}

impl State {
    pub fn begin_move(&mut self, window: Window, button: u32) {
        let Some(geometry) = self.windows.space.element_geometry(&window) else {
            return;
        };
        let props = self.window_props(&window);
        if props.fullscreen || props.minimized || self.windows.pending_mode.contains_key(&window) {
            return;
        }
        self.interaction = Interaction::Move {
            button,
            window,
            start_pointer: self.cursor,
            start_location: geometry.loc,
            dragging: false,
        };
    }

    pub fn drag_window(&mut self, pointer: Point<f64, Logical>) {
        let Interaction::Move {
            button,
            window,
            start_pointer,
            mut start_location,
            dragging,
        } = self.interaction.clone()
        else {
            return;
        };
        let delta = pointer - start_pointer;
        if !dragging {
            if delta.x.hypot(delta.y) < f64::from(config::design().drag.threshold) {
                return;
            }
            self.shell.decoration_controls.cancel_title();
            let Some(geometry) = self.windows.space.element_geometry(&window) else {
                self.interaction = Interaction::None;
                return;
            };
            let props = self.window_props(&window);
            if let Some(size) = self.split_restore_size(&window) {
                self.end_split();
                start_location = restore_anchor(start_pointer, geometry, size);
            } else if props.maximized {
                let desired = self.normal_restore_geometry(&window).size;
                self.set_maximized(&window, false);
                start_location = restore_anchor(start_pointer, geometry, desired);
            }
            self.interaction = Interaction::Move {
                button,
                window: window.clone(),
                start_pointer,
                start_location,
                dragging: true,
            };
        }
        let target = self.reachable_window_location(&window, start_location + delta.to_i32_round());
        if let Some(pending) = self.windows.pending_mode.get_mut(&window) {
            // Moving the old, maximized buffer before the configure is
            // acknowledged would expose a blank area and snap back on commit.
            pending.location = target;
        } else {
            self.windows.space.map_element(window, target, false);
            self.windows.space.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restored_drag_keeps_the_same_relative_horizontal_grip_and_title_offset() {
        let geom = Rectangle::new((10, 84).into(), (1800, 900).into());
        let target = (800, 500).into();
        for (x, expected) in [(10., 10), (460., 260), (910., 510), (1810., 1010)] {
            let loc = restore_anchor((x, 62.).into(), geom, target);
            assert_eq!(loc, (expected, 84).into());
        }
        assert_eq!(
            restore_anchor((910., 704.).into(), geom, target),
            (510, 205).into()
        );
    }
}
