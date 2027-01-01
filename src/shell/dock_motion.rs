//! Dock width and icon positions share the same live geometry as hit testing.
use super::*;
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum DockId {
    Launcher,
    App(String),
    Window(Window),
}
impl DockItem {
    fn id(&self) -> DockId {
        match self {
            Self::Launcher => DockId::Launcher,
            Self::Launch(app) => DockId::App(app.identity()),
            Self::Focus {
                app: Some(app),
                pinned: true,
                ..
            } => DockId::App(app.identity()),
            Self::Focus { window, .. } => DockId::Window(window.clone()),
        }
    }
    pub fn application(&self) -> Option<&AppEntry> {
        match self {
            Self::Launch(app) | Self::Focus { app: Some(app), .. } => Some(app),
            _ => None,
        }
    }
}
struct Slot {
    x: Spring,
    size: Spring,
}
#[derive(Default)]
pub(super) struct DockMotion {
    width: Option<Spring>,
    center: Option<Spring>,
    output_width: Option<f32>,
    order: Vec<DockId>,
    slots: HashMap<DockId, Slot>,
}
impl DockMotion {
    fn sync(&mut self, w: f32, center: f32, items: &[DockItem], reduced: bool) -> bool {
        let speed = config::design().motion.dock_speed;
        let ids: Vec<_> = items.iter().map(DockItem::id).collect();
        let first = self.width.is_none();
        let changed = ids != self.order;
        self.order = ids;
        let width = dock_rect(w, 0.0, items.len()).w;
        let position = self
            .center
            .get_or_insert_with(|| Spring::spatial(center).scaled(speed));
        position.set_target(center);
        if reduced {
            position.snap(center);
        }
        let spring = self
            .width
            .get_or_insert_with(|| Spring::spatial(width).scaled(speed));
        spring.set_target(width);
        if reduced {
            spring.snap(width);
        }
        self.slots.retain(|id, _| self.order.contains(id));
        for (i, id) in self.order.iter().enumerate() {
            let rect = dock_item_rect(w, 0.0, items.len(), i);
            let x = rect.x + rect.w / 2.0 - w / 2.0;
            // A new icon grows from a free edge of the current row. Starting
            // at its final centre would overlap its neighbour as the row
            // compresses. Use the same spatial spring for both edges.
            if !self.slots.contains_key(id) {
                let mut origin = Spring::spatial(x).scaled(speed);
                let mut size = rect.w;
                if !first && !reduced {
                    let edge = |slot: &Slot, side: f32| {
                        (
                            slot.x.value() + side * slot.size.value() / 2.,
                            slot.x.velocity() + side * slot.size.velocity() / 2.,
                        )
                    };
                    let anchor = i
                        .checked_sub(1)
                        .and_then(|j| self.slots.get(&self.order[j]))
                        .map(|slot| edge(slot, 1.))
                        .or_else(|| {
                            self.order[i + 1..]
                                .iter()
                                .find_map(|next| self.slots.get(next))
                                .map(|slot| edge(slot, -1.))
                        });
                    if let Some((position, velocity)) = anchor {
                        origin.snap(position);
                        origin.set_velocity(velocity);
                    }
                    size = 0.;
                }
                self.slots.insert(
                    id.clone(),
                    Slot {
                        x: origin,
                        size: Spring::spatial(size).scaled(speed),
                    },
                );
            }
            let slot = self.slots.get_mut(id).unwrap();
            slot.x.set_target(x);
            slot.size.set_target(rect.w);
            if reduced {
                slot.x.snap(x);
                slot.size.snap(rect.w);
            }
        }
        changed
    }
    pub(super) fn tick(&mut self, dt: f32) -> bool {
        let mut active = self.width.as_mut().is_some_and(|s| s.step(dt));
        active |= self.center.as_mut().is_some_and(|s| s.step(dt));
        for slot in self.slots.values_mut() {
            active |= slot.x.step(dt);
            active |= slot.size.step(dt);
        }
        active
    }
    pub(super) fn retune(&mut self, spatial: Spring) {
        for spring in self.width.iter_mut().chain(self.center.iter_mut()) {
            spring.retune(spatial);
        }
        for slot in self.slots.values_mut() {
            slot.x.retune(spatial);
            slot.size.retune(spatial);
        }
    }

    pub(super) fn snap(&mut self) {
        if let Some(center) = &mut self.center {
            center.finish();
        }
        if let Some(width) = &mut self.width {
            width.finish();
        }
        for slot in self.slots.values_mut() {
            slot.x.finish();
            slot.size.finish();
        }
    }

    #[cfg(test)]
    fn active(&self) -> bool {
        self.width.is_some_and(|s| !s.settled())
            || self.center.is_some_and(|s| !s.settled())
            || self
                .slots
                .values()
                .any(|s| !s.x.settled() || !s.size.settled())
    }
}
impl Shell {
    /// Output resize invalidates the old screen coordinates; do not animate
    /// through an offscreen taskbar after rotating or shrinking the display.
    pub fn reflow_dock(&mut self, w: f32, h: f32, home: bool, overview: bool, items: &[DockItem]) {
        self.sync_home_context(w, h, home, overview);
        self.sync_dock(w, items);
        self.dock_motion.snap();
    }
    /// Reserve the same row for a short favorites list and a busy taskbar.
    /// Use the animated width so the field and the leftmost icon travel together.
    pub fn home_search_rect(&self, w: f32, h: f32) -> RectF {
        let mut r = home_layout(w, h).search;
        if android_mode() && tablet_home_shelf(w, h) {
            if let Some(width) = self
                .dock_motion
                .width
                .filter(|_| self.dock_motion.output_width == Some(w))
            {
                let (left, search, available) = home_shelf_metrics(w);
                let rest = left + search + 24. + available / 2.;
                let center = self.dock_motion.center.map_or(rest, |s| s.value());
                // Both width and centre are moving when returning from
                // Recents. Keep the inner edges separated for the entire trip.
                r.x = (center - width.value() * 0.5 - 24. - r.w).round().max(0.);
            }
        }
        r
    }
    pub fn sync_dock(&mut self, w: f32, items: &[DockItem]) -> bool {
        let (center, available) = self.taskbar_space(w);
        let resized = self.dock_motion.output_width.is_some_and(|old| old != w);
        self.dock_motion.output_width = Some(w);
        let changed =
            self.dock_motion
                .sync(available, center, items, self.reduce_motion || resized);
        if changed || resized {
            self.press_dock = None;
            self.hover_dock = None;
            self.press
                .retain(|key, _| !matches!(key, PressKey::Dock(_)));
        }
        changed || resized
    }
    pub fn dock_rect(&self, w: f32, h: f32, count: usize) -> RectF {
        let design = crate::config::design();
        let (center, available) = self.taskbar_space(w);
        let mut rect = dock_rect(available, h, count);
        rect.x += center - available / 2.0;
        if let Some(width) = self
            .dock_motion
            .width
            .as_ref()
            .filter(|_| self.dock_motion.output_width == Some(w))
        {
            rect.w = width.value().clamp(
                2.0 * design.dock.padding,
                (w - 2.0 * design.dock.margin).max(2.0 * design.dock.padding),
            );
            rect.x = self.dock_motion.center.map_or(center, |s| s.value()) - rect.w / 2.0;
        }
        if smart_dock() {
            rect.x = 0.0;
            rect.w = w;
        }
        rect.y += self.dock_y_offset(w);
        rect
    }
    pub fn dock_item_rect(&self, w: f32, h: f32, count: usize, index: usize) -> RectF {
        let design = crate::config::design();
        let slot = self
            .dock_motion
            .order
            .get(index)
            .filter(|_| self.dock_motion.output_width == Some(w))
            .and_then(|id| self.dock_motion.slots.get(id));
        if let Some(slot) = slot {
            let size = slot.size.value().max(0.0);
            RectF {
                x: self.dock_motion.center.map_or(w / 2.0, |s| s.value()) + slot.x.value()
                    - size / 2.0,
                y: h - design.dock.margin - design.dock.height / 2.0 - size / 2.0
                    + self.dock_y_offset(w),
                w: size,
                h: size,
            }
        } else {
            let (center, available) = self.taskbar_space(w);
            let mut rect = dock_item_rect(available, h, count, index);
            rect.x += center - available / 2.0;
            rect.y += self.dock_y_offset(w);
            rect
        }
    }
    pub fn dock_hit(
        &self,
        w: f32,
        h: f32,
        count: usize,
        point: Point<f64, Logical>,
    ) -> Option<usize> {
        if !self.taskbar_interactive() {
            return None;
        }
        if self.dock_motion.width.is_none() || self.dock_motion.output_width != Some(w) {
            let (center, available) = self.taskbar_space(w);
            return dock_hit(
                available,
                h,
                count,
                (
                    point.x - f64::from(center - available / 2.0),
                    point.y - f64::from(self.dock_y_offset(w)),
                )
                    .into(),
            );
        }
        (0..count).find(|&i| {
            let rect = self.dock_item_rect(w, h, count, i);
            rect.w > 8.0 && rect.contains(point)
        })
    }
    #[cfg(test)]
    pub(super) fn dock_animating(&self) -> bool {
        self.dock_motion.active()
    }
}
