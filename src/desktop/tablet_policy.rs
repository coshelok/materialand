//! Tablet primary apps fill the work area; dialogs keep their client size limits.
use super::*;

fn should_fill(
    tablet: bool,
    parent: bool,
    explicit: bool,
    area: Size<i32, Logical>,
    constrained: Size<i32, Logical>,
) -> bool {
    tablet && !parent && !explicit && area == constrained
}

impl State {
    pub(super) fn prepare_initial_tablet_window(&mut self, window: &Window) {
        let Some(top) = window.toplevel() else {
            return;
        };
        let props = self.window_props(window);
        let area = self.window_available_area(window);
        let fill = should_fill(
            (crate::shell::tablet_mode() || crate::shell::smart_dock())
                && config::design().navigation.tablet_maximize_apps,
            top.parent().is_some(),
            props.maximized || props.fullscreen,
            area.size,
            self.constrained_size(window, area.size),
        );
        if !fill {
            if (crate::shell::tablet_mode() || crate::shell::smart_dock())
                && !props.maximized
                && !props.fullscreen
            {
                let size = if top.parent().is_some() {
                    None
                } else {
                    Some(self.constrained_size(window, self.initial_window_size()))
                };
                top.with_pending_state(|pending| pending.size = size);
            }
            return;
        }
        let normal_size = self.constrained_size(window, self.initial_window_size());
        let normal = Rectangle::new(
            (
                area.loc.x + (area.size.w - normal_size.w).max(0) / 2,
                area.loc.y + (area.size.h - normal_size.h).max(0) / 2,
            )
                .into(),
            normal_size,
        );
        let p = self.props_mut(window);
        p.maximized = true;
        p.tablet_managed = true;
        p.saved = Some(normal);
        top.with_pending_state(|pending| {
            pending.states.set(smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized);
            pending.size = Some(area.size);
            pending.bounds = Some(area.size);
        });
    }

    pub(super) fn initial_tablet_location(&self, window: &Window) -> Option<Point<i32, Logical>> {
        if !crate::shell::tablet_mode() && !crate::shell::smart_dock() {
            return None;
        }
        let props = self.window_props(window);
        if props.fullscreen {
            return Some(self.output_rect().loc);
        }
        if props.maximized {
            return Some(self.window_available_area(window).loc);
        }
        let parent = window.toplevel().and_then(|top| top.parent());
        let parent_area = parent.and_then(|surface| {
            self.windows
                .space
                .elements()
                .find(|candidate| candidate.wl_surface().as_deref() == Some(&surface))
                .and_then(|parent| self.windows.space.element_geometry(parent))
        });
        let area = parent_area.unwrap_or_else(|| self.window_available_area(window));
        let size = window.geometry().size;
        Some(
            self.reachable_window_location(
                window,
                (
                    area.loc.x + (area.size.w - size.w).max(0) / 2,
                    area.loc.y + (area.size.h - size.h).max(0) / 2,
                )
                    .into(),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_apps_fill_but_dialogs_constraints_and_explicit_modes_are_respected() {
        let area: Size<i32, Logical> = (1280, 668).into();
        assert!(should_fill(true, false, false, area, area));
        for (tablet, parent, explicit, constrained) in [
            (false, false, false, area),
            (true, true, false, area),
            (true, false, true, area),
            (true, false, false, (640, 480).into()),
            (true, false, false, (1600, 900).into()),
        ] {
            assert!(!should_fill(tablet, parent, explicit, area, constrained));
        }
    }
}
