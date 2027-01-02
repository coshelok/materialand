//! Live recent windows include minimized clients, never invented background tasks.
use super::*;
use crate::{
    motion::Spring,
    shell::{self, RectF, WindowPose},
};
mod card_motion;
mod carousel;
mod grid;
mod presentation;
use super::split::Side;
use card_motion::CardMotion;
pub(crate) use carousel::Carousel;
use carousel::Drag;
pub(crate) use grid::{Cells, TaskGrid};
#[cfg(test)]
pub(crate) use presentation::{card_pose, interpolate_frame};
#[derive(Clone)]
pub struct SplitChoice {
    pub window: Window,
    pub side: Side,
}
#[derive(Clone)]
pub struct OverviewItem {
    pub window: Window,
    /// Reference aspect and dismissal bounds from the first frame of this session.
    pub origin: WindowPose,
    /// Keep the label width stable while the controls fade out.
    pub(crate) minimized: bool,
    /// Keep a departing window above the stack through the entire handoff.
    departing: bool,
    home_exit: Option<presentation::HomeExit>,
    motion: CardMotion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverviewAction {
    Select,
    Options,
    Close,
    Split,
    Previous,
    Next,
    SwapSides,
    CancelSplit,
    AllApps,
}
fn footer_action(width: f32, local: Point<f64, Logical>) -> OverviewAction {
    let buttons = shell::recent_action_rects(width);
    if buttons[1].contains_rounded(local, buttons[1].h / 2.0) {
        OverviewAction::Close
    } else if buttons[0].contains_rounded(local, buttons[0].h / 2.0) {
        OverviewAction::Split
    } else {
        OverviewAction::Select
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverviewHit {
    pub index: usize,
    pub action: OverviewAction,
}
pub struct Overview {
    pub notice: Option<String>,
    pub open: bool,
    pub items: Vec<OverviewItem>,
    pub selected: usize,
    pub pending_split: Option<SplitChoice>,
    exiting_split: Option<Side>,
    pub pressed: Option<OverviewHit>,
    pub background_pressed: bool,
    scroll_accum: f64,
    pub drag_start: Point<f64, Logical>,
    pub drag_y: f32,
    drag_base: f32,
    drag: Drag,
    pan_velocity: card_motion::DragVelocity,
    progress: Spring,
    position: Spring,
    grid_page: Spring,
    dimensions: grid::Dimensions,
    reduced: bool,
}
impl Default for Overview {
    fn default() -> Self {
        Self {
            notice: None,
            open: false,
            items: vec![],
            selected: 0,
            pending_split: None,
            exiting_split: None,
            pressed: None,
            background_pressed: false,
            scroll_accum: 0.0,
            drag_start: (0.0, 0.0).into(),
            drag_y: 0.0,
            drag_base: 0.0,
            drag: Drag::Tap,
            pan_velocity: card_motion::DragVelocity::default(),
            progress: Spring::at(
                0.0,
                config::design().overview.transition_stiffness,
                config::design().overview.transition_damping,
            ),
            position: card_motion::row_spring(0.0),
            grid_page: card_motion::row_spring(0.0),
            dimensions: grid::Dimensions::default(),
            reduced: false,
        }
    }
}
impl Overview {
    pub(crate) fn retune_motion(&mut self) {
        let d = &config::design().overview;
        let mut transition = self.progress;
        transition.set_panel_target(self.open, d.transition_stiffness, d.transition_damping);
        self.progress.retune(transition);
        let row = card_motion::row_spring(0.);
        self.position.retune(row);
        self.grid_page.retune(row);
        self.dimensions.retune(row);
        let dismiss = Spring::at(0., d.dismiss_stiffness, d.dismiss_damping);
        for item in &mut self.items {
            item.motion.retune(row, dismiss);
        }
    }

    pub(crate) fn retarget_progress(&mut self, open: bool) {
        let d = &config::design().overview;
        self.progress
            .set_panel_target(open, d.transition_stiffness, d.transition_damping);
    }
    pub fn drag_progress(&mut self, progress: f32) {
        self.progress.snap(progress);
    }
    pub fn release_gesture(&mut self, open: bool, velocity: f32, reduced: bool) {
        self.open = open;
        self.retarget_progress(open);
        if reduced {
            self.progress.finish();
        } else {
            self.progress.set_velocity(velocity);
        }
    }
    pub fn visible(&self) -> bool {
        self.open || !self.progress.settled()
    }
    pub fn progress(&self) -> f32 {
        self.progress.value().clamp(0.0, 1.0)
    }
    pub fn motion_progress(&self) -> f32 {
        self.progress.value()
    }
    pub fn has_cards(&self) -> bool {
        self.items.iter().any(|i| i.motion.occupies_slot())
    }
    pub fn card_offset(&self, index: usize) -> f32 {
        self.items.get(index).map_or(0.0, |i| i.motion.offset())
    }
    pub(crate) fn task_grid(&self, w: f32, h: f32) -> Option<TaskGrid> {
        if self.items.is_empty() {
            return None;
        }
        self.dimensions.layout(w, h)
    }

    pub(crate) fn vertical_step(&self, w: f32, h: f32) -> i32 {
        if self.task_grid(w, h).is_some() {
            self.dimensions.columns() as i32
        } else {
            1
        }
    }

    pub fn card_size(&self, w: f32, h: f32) -> (f32, f32) {
        if shell::android_mode() {
            if let Some(grid) = self.task_grid(w, h) {
                return grid.size();
            }
            let r = Carousel::new(w, h).preview;
            return (r.w, r.h);
        }
        let d = &config::design().overview;
        if Self::grid_layout(w, h) {
            let columns = d.grid_columns as f32;
            let rows = d.grid_rows as f32;
            let width = ((w - 2.0 * d.margin - (columns - 1.0) * d.gap) / columns)
                .min(d.card_width)
                .max(1.0);
            let height = ((h - d.header_height - shell::bottom_inset() - (rows - 1.0) * d.gap)
                / rows
                - d.app_header_height
                - d.footer_height)
                .min(width * d.card_height / d.card_width)
                .max(1.0);
            return (width, height);
        }
        let width = d.card_width.min((w - 2.0 * d.margin).max(1.0));
        let height = d
            .card_height
            .min(
                (h - d.header_height
                    - d.app_header_height
                    - d.footer_height
                    - shell::bottom_inset()
                    - d.gap)
                    .max(1.0),
            )
            .min(width * d.card_height / d.card_width);
        (height * d.card_width / d.card_height, height)
    }
    pub fn card(&self, w: f32, h: f32, index: usize) -> RectF {
        if shell::android_mode() {
            if let (Some(grid), Some(item)) = (self.task_grid(w, h), self.items.get(index)) {
                return grid.card(
                    item.motion.grid_position(),
                    self.grid_page.value(),
                    item.motion.offset(),
                );
            }
            let layout = Carousel::new(w, h);
            return if let Some(item) = self.items.get(index) {
                layout.fit(
                    item.motion.slot() - self.position.value(),
                    item.motion.offset(),
                    item.origin.source,
                )
            } else {
                layout.card(index as f32 - self.position.value(), 0.)
            };
        }
        let d = &config::design().overview;
        let (width, height) = self.card_size(w, h);
        if Self::grid_layout(w, h) {
            let rows = d.grid_rows as f32;
            let (x, y) = self
                .items
                .get(index)
                .map_or(((index as f32 / rows).floor(), index as f32 % rows), |i| {
                    i.motion.grid_position()
                });
            let columns = d.grid_columns as f32;
            return RectF {
                x: (w - columns * width - (columns - 1.0) * d.gap) / 2.0
                    + (x - self.grid_page.value() * columns) * (width + d.gap),
                y: d.header_height
                    + d.app_header_height
                    + y * (height + d.app_header_height + d.footer_height + d.gap)
                    + self.card_offset(index),
                w: width,
                h: height,
            };
        }
        let distance = self
            .items
            .get(index)
            .map_or(index as f32, |i| i.motion.slot())
            - self.position.value();
        let depth = distance.abs().min(1.0);
        let scale = 1.0 - (1.0 - d.side_scale) * depth;
        RectF {
            x: (w - width * scale) / 2.0 + distance * (width + d.gap),
            y: d.header_height
                + d.app_header_height
                + (h - d.header_height
                    - d.app_header_height
                    - shell::bottom_inset()
                    - height
                    - d.footer_height)
                    .max(0.0)
                    / 2.0
                + d.side_offset * depth
                + (height - height * scale) / 2.0
                + self.card_offset(index),
            w: width * scale,
            h: height * scale,
        }
    }
    pub fn grid_layout(w: f32, h: f32) -> bool {
        let d = &config::design().overview;
        !shell::android_mode()
            && w >= d.grid_threshold
            && h - shell::bottom_inset() - d.header_height
                >= d.grid_rows as f32 * (d.app_header_height + d.footer_height + 120.0)
                    + (d.grid_rows - 1) as f32 * d.gap
    }
    pub fn scroll(&mut self, delta: f64, reduced: bool) {
        if !delta.is_finite() || self.pressed.is_some() || self.background_pressed {
            return;
        }
        self.scroll_accum += delta;
        // A 120-unit mouse wheel notch is normalized to 84 by input::axis.
        let threshold = if shell::android_mode() {
            84.
        } else {
            (config::design().overview.card_width / 4.).max(24.) as f64
        };
        let steps = (self.scroll_accum / threshold).trunc() as i32;
        if steps != 0 {
            self.scroll_accum -= f64::from(steps) * threshold;
            self.navigate(steps, reduced);
        }
    }
    pub fn navigate(&mut self, delta: i32, reduced: bool) {
        if delta == 0
            && self
                .items
                .get(self.selected)
                .is_some_and(|i| !i.motion.dismissing())
        {
            self.center_selected(reduced);
            return;
        }
        let available: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.motion.dismissing())
            .map(|(i, _)| i)
            .collect();
        if available.is_empty() {
            return;
        }
        let selected = available
            .iter()
            .position(|i| *i == self.selected)
            .unwrap_or_else(|| {
                available
                    .iter()
                    .position(|i| *i >= self.selected)
                    .unwrap_or(available.len() - 1)
            });
        let next =
            (selected as i64 + i64::from(delta)).clamp(0, available.len() as i64 - 1) as usize;
        self.selected = available[next];
        self.center_selected(reduced);
    }

    fn center_selected(&mut self, reduced: bool) {
        let slot = self.items[self.selected].motion.slot_target();
        self.position.set_target(slot);
        let d = &config::design().overview;
        let mut page = (slot / (d.grid_columns * d.grid_rows) as f32).floor();
        if shell::android_mode() && page > 0. {
            let count = self
                .items
                .iter()
                .filter(|item| item.motion.occupies_slot())
                .count();
            page = page.min(Cells::last_page(count));
        }
        self.grid_page.set_target(page);
        if reduced {
            self.position.finish();
            self.grid_page.finish();
        }
    }
    pub fn choose_side(&mut self, window: Window, side: Side, reduced: bool) {
        let partner = self
            .items
            .iter()
            .position(|item| item.window != window && !item.motion.dismissing());
        self.pending_split = Some(SplitChoice { window, side });
        self.notice = None;
        if let Some(index) = partner {
            self.selected = index;
            self.navigate(0, reduced);
        }
    }

    pub fn cancel_split_choice(&mut self) -> bool {
        self.notice = None;
        self.pending_split.take().is_some()
    }
    pub(crate) fn visible_split_choice(&self) -> Option<Side> {
        if self.open {
            self.pending_split.as_ref().map(|choice| choice.side)
        } else {
            self.exiting_split
        }
    }

    pub fn close(&mut self, reduced: bool) {
        if self.open {
            // Routing can clear pending_split immediately. Keep its outgoing
            // controls until the card animation has left the screen.
            self.exiting_split = self.pending_split.as_ref().map(|choice| choice.side);
        }
        if let Some(hit) = self.pressed {
            self.cancel_drag(hit.index, reduced);
        }
        self.drag = Drag::Tap;
        self.open = false;
        self.retarget_progress(false);
        self.pressed = None;
        self.background_pressed = false;
        self.scroll_accum = 0.0;
        self.drag_y = 0.0;
        if reduced {
            self.progress.finish();
        }
    }
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.reduced {
            self.progress.finish();
            self.position.finish();
            self.grid_page.finish();
        }
        let mut active =
            self.progress.step_panel(dt) | self.position.step(dt) | self.grid_page.step(dt);
        active |= self.dimensions.tick(dt, self.reduced);
        let arrived = self.open && self.progress.value() >= 1.;
        for item in &mut self.items {
            if arrived {
                item.home_exit = None;
            }
            active |= item.motion.tick(dt, self.reduced);
        }
        self.relayout(self.reduced);
        active
    }
    fn relayout(&mut self, reduced: bool) {
        let cells = shell::android_mode().then(|| {
            let count = self
                .items
                .iter()
                .filter(|item| item.motion.occupies_slot())
                .count();
            let cells = Cells::for_tasks(count);
            self.dimensions.retarget(cells, reduced);
            cells
        });
        let mut slot = 0.0;
        for item in &mut self.items {
            if item.motion.occupies_slot() {
                item.motion.retarget_slot(slot, cells, reduced);
                slot += 1.0;
            }
        }
        // Hold the camera while the selected card is flying out. Choosing its
        // neighbor now would pan the whole row before the gap actually opens.
        if self
            .items
            .get(self.selected)
            .is_some_and(|i| i.motion.dismissing() && i.motion.occupies_slot())
        {
            return;
        }
        if !matches!(self.drag, Drag::Pan { .. }) {
            self.navigate(0, reduced);
        }
    }
    pub fn start_drag(&mut self, hit: OverviewHit, pos: Point<f64, Logical>) {
        self.pressed = Some(hit);
        self.background_pressed = false;
        self.drag = Drag::Tap;
        self.drag_start = pos;
        self.drag_y = 0.0;
        if let Some(item) = self
            .items
            .get_mut(hit.index)
            .filter(|_| hit.action == OverviewAction::Select)
        {
            self.drag_base = item.motion.offset();
            item.motion.hold();
        }
    }
    pub fn drag_to(&mut self, offset: f32, time: u32) {
        self.drag_y = offset.min(0.0);
        if let Some(item) = self.pressed.and_then(|hit| self.items.get_mut(hit.index)) {
            item.motion.drag_to(self.drag_base + self.drag_y, time);
        }
    }
    pub fn cancel_drag(&mut self, index: usize, reduced: bool) {
        if let Some(item) = self.items.get_mut(index).filter(|i| !i.motion.dismissing()) {
            item.motion.return_from_drag(reduced);
        }
    }
    pub fn cancel_press(&mut self, reduced: bool) {
        if matches!(std::mem::take(&mut self.drag), Drag::Pan { .. }) {
            self.navigate(0, reduced);
        }
        if let Some(hit) = self.pressed.take() {
            self.cancel_drag(hit.index, reduced);
        }
        self.background_pressed = false;
        self.drag_y = 0.0;
    }
}
impl State {
    pub fn tick_overview(&mut self, dt: f32) -> bool {
        self.overview.reduced = self.shell.reduce_motion;
        let active = self.overview.tick(dt);
        for item in &mut self.overview.items {
            if item.motion.take_close_request() {
                if let Some(top) = item.window.toplevel() {
                    top.send_close();
                }
            }
        }
        active
    }
    pub fn overview_frame(&self, window: &Window) -> RectF {
        if let Some(frame) = self.window_frame_rect(window) {
            return frame;
        }
        let geometry = Rectangle::new(
            self.window_props(window)
                .minimized_location
                .unwrap_or_default(),
            window.geometry().size,
        );
        if !self.window_props(window).fullscreen && self.window_server_decor(window) {
            shell::decor_layout(geometry).frame
        } else {
            RectF {
                x: geometry.loc.x as f32,
                y: geometry.loc.y as f32,
                w: geometry.size.w.max(1) as f32,
                h: geometry.size.h.max(1) as f32,
            }
        }
    }
    pub fn open_overview(&mut self) {
        crate::input::prepare_shell_overlay(self);
        self.overview.cancel_press(self.shell.reduce_motion);
        self.overview.scroll_accum = 0.0;
        self.shell.cancel_presses();
        self.shell.close_app_menu();
        self.shell.launcher_open = false;
        self.shell.set_launcher_open(false);
        self.shell.set_quick_settings_open(false);
        self.shell.set_calendar_open(false);
        self.shell.set_brightness_open(false);
        self.shell.set_power_open(false);
        self.overview.notice = None;
        let reopening = self.overview.visible();
        if !reopening {
            self.overview.items.clear();
        }
        self.overview.open = true;
        self.overview.pending_split = None;
        self.sync_overview();
        self.overview.retarget_progress(true);
        if self.shell.reduce_motion {
            self.overview.progress.finish();
        }
        // Preserve the camera and its velocity when reversing an exit.
        if reopening {
            let progress = self.overview.progress();
            for item in &mut self.overview.items {
                if let Some(exit) = &mut item.home_exit {
                    exit.reopen(progress);
                }
            }
            return;
        }
        // The layout is a destination for the opening gesture. Only
        // subsequent insertions and dismissals should animate its geometry.
        self.overview.relayout(true);
        let focused = self.windows.focused.as_ref();
        self.overview.selected = self
            .overview
            .items
            .iter()
            .position(|item| Some(&item.window) == focused)
            .unwrap_or(0);
        if self.overview.items.is_empty() {
            self.overview.position.snap(0.);
            self.overview.grid_page.snap(0.);
        } else {
            self.overview.center_selected(true);
        }
    }
    pub fn sync_overview(&mut self) {
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as XdgState;
        for window in self
            .windows
            .props
            .keys()
            .filter(|window| self.window_props(window).minimized)
        {
            if let Some(top) = window.toplevel() {
                let suspended = !self.overview.visible();
                let changed = top.with_pending_state(|s| {
                    let changed = s.states.contains(XdgState::Suspended) != suspended;
                    if suspended {
                        s.states.set(XdgState::Suspended);
                    } else {
                        s.states.unset(XdgState::Suspended);
                    }
                    changed
                });
                if changed {
                    top.send_configure();
                }
            }
        }
        if let Some(shell::MenuTarget::Task { window, .. }) =
            self.shell.app_menu.as_ref().map(|m| &m.target)
        {
            if !self.overview.open
                || !self.windows.order.contains(window)
                || !self.window_has_content(window)
            {
                self.shell.close_app_menu();
            }
        }
        if !self.overview.visible() {
            return;
        }

        let mut order = self.windows.recent.clone();
        for window in &self.windows.order {
            if !order.contains(window) {
                order.insert(0, window.clone());
            }
        }
        let selected = self
            .overview
            .items
            .get(self.overview.selected)
            .map(|i| i.window.clone());
        let pressed = self.overview.pressed.and_then(|hit| {
            self.overview
                .items
                .get(hit.index)
                .map(|i| (i.window.clone(), hit.action))
        });
        self.overview.items = std::mem::take(&mut self.overview.items)
            .into_iter()
            .filter(|item| {
                self.windows.props.contains_key(&item.window)
                    && self.window_has_content(&item.window)
            })
            .collect();
        for window in order.into_iter().rev() {
            if !self.window_has_content(&window)
                || self.overview.items.iter().any(|item| item.window == window)
            {
                continue;
            }
            let frame = self.overview_frame(&window);
            let origin = self.desktop_window_pose(&window, frame);
            let slot = self
                .overview
                .items
                .iter()
                .filter(|i| i.motion.occupies_slot())
                .count() as f32;
            self.overview.items.push(OverviewItem {
                minimized: self.window_props(&window).minimized,
                departing: self.shell.departure_pose(&window).is_some(),
                home_exit: None,
                window,
                origin,
                motion: CardMotion::new(slot),
            });
        }
        if self.overview.open {
            for item in &mut self.overview.items {
                if let Some(props) = self.windows.props.get(&item.window) {
                    item.minimized = props.minimized;
                }
            }
        }
        if let Some(index) = self
            .overview
            .items
            .iter()
            .position(|i| Some(&i.window) == selected.as_ref())
        {
            self.overview.selected = index;
        }
        let was_pressed = pressed.is_some();
        self.overview.pressed = if self
            .overview
            .pressed
            .is_some_and(|hit| hit.action == OverviewAction::AllApps)
        {
            self.overview.pressed
        } else {
            pressed.and_then(|(window, action)| {
                self.overview
                    .items
                    .iter()
                    .position(|i| i.window == window)
                    .map(|index| OverviewHit { index, action })
            })
        };
        if was_pressed && self.overview.pressed.is_none() {
            self.overview.cancel_press(self.shell.reduce_motion);
        }
        self.overview.relayout(self.shell.reduce_motion);
        if self.overview.pending_split.as_ref().is_some_and(|choice| {
            !self
                .overview
                .items
                .iter()
                .any(|i| i.window == choice.window && !i.motion.dismissing())
        }) {
            self.overview.cancel_split_choice();
        }
    }
    pub fn overview_action(&mut self, hit: OverviewHit) {
        if hit.action == OverviewAction::AllApps {
            if self.overview.recent_count().1 == 0 {
                let origin = Carousel::new(self.display.size.w as f32, self.display.size.h as f32)
                    .open_apps();
                crate::input::open_launcher(self, origin);
            }
            return;
        }
        let Some(item) = self.overview.items.get(hit.index).cloned() else {
            return;
        };
        if item.motion.dismissing()
            || !self.windows.order.contains(&item.window)
            || !self.window_has_content(&item.window)
        {
            return;
        }
        if matches!(hit.action, OverviewAction::Select | OverviewAction::Split) {
            if let Some(first) = self.overview.pending_split.clone() {
                if first.window != item.window {
                    if self.start_split(first.window, item.window, first.side) {
                        self.overview.cancel_split_choice();
                    }
                } else if hit.action == OverviewAction::Split {
                    self.overview.cancel_split_choice();
                }
                return;
            }
        }
        match hit.action {
            OverviewAction::AllApps => unreachable!(),
            OverviewAction::Options => {
                if !shell::android_mode() || self.overview.pending_split.is_some() {
                    return;
                }
                let rect = self
                    .overview_pose(
                        self.display.size.w as f32,
                        self.display.size.h as f32,
                        hit.index,
                    )
                    .visible_rect();
                let Some(badge) = Carousel::badge(rect) else {
                    return;
                };
                let meta = self.window_meta(&item.window);
                self.overview.selected = hit.index;
                self.overview.navigate(0, self.shell.reduce_motion);
                self.shell.open_task_menu(item.window, &meta, badge);
            }
            OverviewAction::Previous => self.overview.navigate(-1, self.shell.reduce_motion),
            OverviewAction::Next => self.overview.navigate(1, self.shell.reduce_motion),
            OverviewAction::SwapSides => {
                if let Some(choice) = self.overview.pending_split.as_mut() {
                    choice.side = match choice.side {
                        Side::Left => Side::Right,
                        Side::Right => Side::Left,
                    };
                    self.overview.notice = None;
                }
            }
            OverviewAction::CancelSplit => {
                self.overview.cancel_split_choice();
            }
            OverviewAction::Close => {
                let card = self.overview.card(
                    self.display.size.w as f32,
                    self.display.size.h as f32,
                    hit.index,
                );
                let edge = -((self.display.size.h as f32)
                    .max(item.origin.target.bottom())
                    .max(card.bottom() - item.motion.offset())
                    + config::design().overview.footer_height
                    + config::design().shadow.padding);
                self.overview.items[hit.index]
                    .motion
                    .dismiss(edge, self.shell.reduce_motion);
                if self
                    .overview
                    .pending_split
                    .as_ref()
                    .is_some_and(|c| c.window == item.window)
                {
                    self.overview.cancel_split_choice();
                }
                if self.shell.reduce_motion {
                    self.tick_overview(0.0);
                }
            }
            OverviewAction::Split => {
                self.overview
                    .choose_side(item.window, Side::Left, self.shell.reduce_motion);
            }
            OverviewAction::Select => {
                if self.window_props(&item.window).minimized {
                    let serial = self.next_serial();
                    self.restore_window(&item.window, serial);
                    // A partial reveal still depends on the desktop endpoint.
                    // Restore reverses its departure or starts with zero alpha.
                    if self.overview.progress.target() == 1. && self.overview.progress.settled() {
                        self.shell.cancel_window_open(&item.window);
                    }
                }
                self.windows.space.raise_element(&item.window, false);
                let serial = self.next_serial();
                self.focus_window(Some(item.window.clone()), serial);
                self.overview.close(self.shell.reduce_motion);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_footer_gaps_and_rounded_corners_do_not_close_apps() {
        assert_eq!(
            footer_action(500.0, (450.0, 32.0).into()),
            OverviewAction::Close
        );
        assert_eq!(
            footer_action(500.0, (350.0, 32.0).into()),
            OverviewAction::Split
        );
        for point in [(382.0, 32.0), (499.0, 8.0), (450.0, 2.0)] {
            assert_eq!(footer_action(500.0, point.into()), OverviewAction::Select);
        }
    }
    #[test]
    fn recent_cards_fit_the_work_area_and_neighbors_have_depth() {
        let overview = Overview::default();
        for (w, h) in [(640.0, 480.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let center = overview.card(w, h, 0);
            let neighbor = overview.card(w, h, 1);
            let d = &config::design().overview;
            assert!(center.x >= 0.0 && center.right() <= w);
            assert!(center.y - d.app_header_height >= shell::top_inset());
            assert!(center.bottom() + d.footer_height <= h - shell::bottom_inset());
            if Overview::grid_layout(w, h) {
                assert_eq!(neighbor.w, center.w);
                assert!(neighbor.y >= center.bottom() + d.footer_height);
                for index in 0..d.grid_rows * d.grid_columns {
                    let card = overview.card(w, h, index);
                    assert!(card.x >= 0.0 && card.right() <= w);
                    assert!(card.bottom() + d.footer_height <= h - shell::bottom_inset() + 0.01);
                }
            } else {
                assert!(neighbor.w < center.w && neighbor.h < center.h);
            }
            assert!(neighbor.y > center.y);
        }
    }
    #[test]
    fn enabling_reduced_motion_finishes_an_interrupted_overview_entrance() {
        let mut overview = Overview::default();
        overview.retarget_progress(true);
        overview.tick(0.03);
        assert!(overview.progress() > 0.0 && overview.progress() < 1.0);
        overview.reduced = true;
        assert!(!overview.tick(0.01));
        assert_eq!(overview.progress(), 1.0);
    }

    #[test]
    fn overview_rebounds_on_entry_and_exits_without_bounce_at_every_refresh_rate() {
        for hz in [60, 90, 120, 144, 240] {
            let mut overview = Overview {
                open: true,
                ..Default::default()
            };
            overview.retarget_progress(true);
            let dt = 1.0 / hz as f32;
            overview.tick(dt);
            assert!(overview.motion_progress() > 0.0 && overview.motion_progress() < 0.05);
            let mut overshot = false;
            for _ in 0..hz * 3 {
                overview.tick(dt);
                overshot |= overview.motion_progress() > 1.001;
                assert!((0.0..=1.0).contains(&overview.progress()));
            }
            assert!(overshot);
            assert_eq!(overview.motion_progress(), 1.0);
            overview.close(false);
            let mut previous = overview.motion_progress();
            for _ in 0..hz * 3 {
                overview.tick(dt);
                let progress = overview.motion_progress();
                assert!(progress >= 0.0 && progress <= previous);
                previous = progress;
            }
            assert!(!overview.visible());
            overview.progress.snap(1.0);
            overview.close(true);
            assert!(!overview.visible());
        }
    }
    #[test]
    fn fine_scroll_accumulates_and_closing_clears_pending_background_click() {
        let mut overview = Overview::default();
        let threshold = f64::from(config::design().overview.card_width / 4.0);
        overview.scroll(threshold / 4.0, true);
        assert!((overview.scroll_accum - threshold / 4.0).abs() < 0.001);
        overview.scroll(threshold, true);
        assert!((overview.scroll_accum - threshold / 4.0).abs() < 0.001);
        overview.background_pressed = true;
        overview.close(true);
        assert!(!overview.background_pressed);
        assert_eq!(overview.scroll_accum, 0.0);
    }
}
