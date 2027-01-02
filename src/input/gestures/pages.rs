//! Shared Home paging for a pointer drag, finger scroll and touchpad swipe.
use super::*;

pub(in crate::input) struct PageDrag {
    size: (i32, i32),
    original: usize,
    nearest: f32,
    position: f32,
    travel: f32,
    last_page: f32,
    sample: Option<(u32, f32)>,
    velocity: f32,
}

impl PageDrag {
    pub(in crate::input) fn begin(state: &State, pointer: bool) -> Self {
        let size = (state.display.size.w, state.display.size.h);
        let (w, h) = (size.0 as f32, size.1 as f32);
        let design = config::design();
        let travel = if pointer {
            shell::home_layout(w, h).page_pitch(design.home.page_gap)
        } else {
            2. * design.input.touchpad.swipe_distance
        };
        let position = state.shell.home_page_position();
        Self {
            size,
            original: state.shell.home_page(),
            nearest: position.round(),
            position,
            travel: travel.max(1.),
            last_page: (state.shell.home_pages(w, h) - 1) as f32,
            // A fast direct flick can arrive as one coalesced motion
            // between the initial press and button-up.
            sample: state.launcher_swipe.direct.map(|d| (d.started, position)),
            velocity: 0.,
        }
    }

    pub(in crate::input) fn owns(&self, state: &State) -> bool {
        self.size == (state.display.size.w, state.display.size.h)
            && SwipeContext::current(state) == SwipeContext::Desktop
            && state.windows.space.elements().next().is_none()
    }

    /// Positive input exposes the following page. Integrate actual movement
    /// so reversing immediately pulls away from a clamped boundary.
    pub(in crate::input) fn update(&mut self, state: &mut State, delta: f64, time: u32) {
        if delta == 0. {
            return; // A duplicate position on release is not a new speed sample.
        }
        // Allow catching an in-flight transition even if the previous page
        // target is now several slots away.
        let min = (self.nearest - 1.).max(0.).min(self.position);
        let max = (self.nearest + 1.).min(self.last_page).max(self.position);
        self.position = (self.position + delta as f32 / self.travel).clamp(min, max);
        state.shell.drag_home_page(self.position);
        if let Some((last, previous)) = self.sample {
            let elapsed = time.wrapping_sub(last);
            if elapsed == 0 {
                return; // Coalesced events still contribute to the next sample.
            }
            self.velocity = if elapsed <= 100 {
                let speed = (self.position - previous) * 1000. / elapsed as f32;
                crate::motion::filtered_velocity(self.velocity, speed, elapsed, 5.)
            } else {
                0.
            };
        }
        self.sample = Some((time, self.position));
    }

    pub(in crate::input) fn finish(self, state: &mut State, release: Option<u32>) {
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let Some(time) = release.filter(|_| self.owns(state)) else {
            state.shell.release_home_page(w, h, self.original, 0.);
            return;
        };
        let mut velocity = if self
            .sample
            .is_some_and(|(t, _)| time.wrapping_sub(t) <= 100)
        {
            self.velocity
        } else {
            0.
        };
        let distance = self.position - self.nearest;
        // A deliberate reverse flick cancels a page turn. In particular it
        // must not carry a user two pages across their original destination.
        let reverse = distance * velocity < 0. && velocity.abs() >= 1.2;
        let projected = distance + (velocity * 0.12).clamp(-0.4, 0.4);
        let advance = !reverse && distance.abs() > 0.04 && projected.abs() >= 0.4;
        let page = if advance {
            self.nearest + distance.signum()
        } else {
            self.nearest
        };
        let page = page.clamp(0., self.last_page);
        if (self.position == 0. && velocity < 0.)
            || (self.position == self.last_page && velocity > 0.)
        {
            velocity = 0.;
        }
        state.shell.release_home_page(w, h, page as usize, velocity);
    }
}
