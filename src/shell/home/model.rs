//! Sparse placement transactions preserve gaps and never reorder unrelated apps.
use super::*;
impl Shell {
    pub fn load_home(&mut self) {
        if let Some(path) = config::pins_path().map(|p| p.with_file_name("home-apps")) {
            self.home.board.load(path.with_file_name("widgets.json"));
            if let Err(error) = self.load_home_at(path) {
                tracing::warn!(%error, "could not load home workspace; keeping file untouched");
                // Refuse writes after a malformed file instead of overwriting user data.
                self.home
                    .workspace
                    .set_path("/dev/null/workspace.json".into());
            }
        }
    }
    fn load_home_at(&mut self, path: std::path::PathBuf) -> std::io::Result<()> {
        self.home.workspace = config::Workspace::load(path)?;
        self.resolve_home_apps();
        Ok(())
    }
    #[cfg(test)]
    pub(in crate::shell) fn preview_new_workspace(&mut self) {
        self.home.workspace.implicit = true;
        self.resolve_home_apps();
    }
    pub(in crate::shell) fn resolve_home_apps(&mut self) {
        if self.home.workspace.implicit {
            self.home.workspace.entries = self.home_suggestions();
        }
        self.home.apps = self
            .home
            .workspace
            .entries
            .iter()
            .filter_map(|s| self.catalog_app(&s.id))
            .collect();
        self.home.icon_motion.clear();
        self.home.released = None;
        self.home.cache.clear();
    }
    pub fn is_on_home(&self, app: &AppEntry) -> bool {
        self.home.workspace.contains(&app.identity())
    }
    pub fn toggle_home_app(&mut self, app: AppEntry) -> std::io::Result<()> {
        let id = app.identity();
        let (w, h) = self.home.last_size;
        let layout = home_layout(w, h);
        let mut entries = self.home.anchored(layout);
        if self.is_on_home(&app) {
            entries.retain(|s| s.id != id);
            self.home.workspace.commit(entries)?;
            self.home.apps.retain(|a| a.identity() != id);
            self.home.icon_motion.remove(&id);
            if self.home.released.as_ref() == Some(&id) {
                self.home.released = None;
            }
        } else {
            let cells = self.home.cells(layout);
            let cell = (0..)
                .map(|i| layout.cell_at_slot(i))
                .find(|c| !self.home.widget_occupies(layout, *c) && !cells.values().any(|v| v == c))
                .unwrap();
            entries.push(config::Shortcut {
                id,
                anchor: Some(layout.anchor(cell)),
            });
            self.home.workspace.commit(entries)?;
            self.home.apps.push(app);
        }
        self.home.cache.clear();
        Ok(())
    }
    pub fn place_home_app(&mut self, app: AppEntry, slot: usize) -> std::io::Result<()> {
        let (w, h) = self.home.last_size;
        let layout = home_layout(w, h);
        let cell = layout.cell_at_slot(slot);
        if self.home.widget_occupies(layout, cell) {
            return Err(std::io::Error::other("Cell occupied by a widget"));
        }
        let id = app.identity();
        let cells = self.home.cells(layout);
        let previous = cells.get(&id).copied();
        let occupied = cells
            .iter()
            .find(|(other, c)| **other != id && **c == cell)
            .map(|(id, _)| id.clone());
        let mut entries = self.home.anchored(layout);
        if let Some(other) = occupied {
            let replacement = previous.unwrap_or_else(|| {
                (0..)
                    .map(|i| layout.cell_at_slot(i))
                    .find(|c| {
                        *c != cell
                            && !self.home.widget_occupies(layout, *c)
                            && !cells.values().any(|v| v == c)
                    })
                    .unwrap()
            });
            entries.iter_mut().find(|s| s.id == other).unwrap().anchor =
                Some(layout.anchor(replacement));
        }
        if let Some(entry) = entries.iter_mut().find(|s| s.id == id) {
            entry.anchor = Some(layout.anchor(cell));
        } else {
            entries.push(config::Shortcut {
                id: id.clone(),
                anchor: Some(layout.anchor(cell)),
            });
        }
        self.home.workspace.commit(entries)?;
        if !self.home.apps.iter().any(|a| a.identity() == id) {
            self.home.apps.push(app);
        }
        self.home.cache.clear();
        Ok(())
    }
    pub fn home_reorder_snapshot(&self, w: f32, h: f32) -> HashMap<String, RectF> {
        self.home
            .apps
            .iter()
            .enumerate()
            .map(|(i, a)| (a.identity(), self.home_tile_rect(w, h, i)))
            .collect()
    }
    pub fn animate_home_reorder(&mut self, w: f32, h: f32, before: HashMap<String, RectF>) {
        let previous = std::mem::take(&mut self.home.icon_motion);
        let released = self.dragged_identity.take();
        self.home.released = None;
        if self.reduce_motion {
            return;
        }
        for (i, app) in self.home.apps.iter().enumerate() {
            if let Some(from) = before.get(&app.identity()) {
                let target = self.home_tile_rect(w, h, i);
                if *from == target {
                    continue;
                }
                let mut x = Spring::spatial(from.x - target.x);
                let mut y = Spring::spatial(from.y - target.y);
                if let Some((old_x, old_y)) = previous
                    .get(&app.identity())
                    .filter(|_| released.as_ref() != Some(&app.identity()))
                {
                    x.set_velocity(old_x.velocity());
                    y.set_velocity(old_y.velocity());
                }
                x.set_target(0.0);
                y.set_target(0.0);
                self.home.icon_motion.insert(app.identity(), (x, y));
            }
        }
        // A drop exactly on target has no spring of its own. It still
        // belongs above the displaced neighbour until the swap finishes.
        if !self.home.icon_motion.is_empty() {
            self.home.released =
                released.filter(|id| self.home.apps.iter().any(|app| app.identity() == *id));
        }
    }
    pub fn home_drop_index(&self, w: f32, h: f32, pos: Point<f64, Logical>) -> Option<usize> {
        let layout = home_layout(w, h);
        if !layout.grid.contains(pos) {
            return None;
        }
        let c = workspace::Cell {
            page: self.home.page,
            column: (((pos.x as f32 - layout.grid.x) / layout.grid.w * layout.columns as f32)
                as usize)
                .min(layout.columns - 1),
            row: (((pos.y as f32 - layout.grid.y) / layout.grid.h * layout.rows as f32) as usize)
                .min(layout.rows - 1),
        };
        (!self.home.widget_occupies(layout, c)).then(|| layout.slot(c))
    }
    pub fn reveal_home(&mut self) {
        // Android Home already emerges through the window and workspace
        // opacity tracks. Starting a second entrance while fully covered
        // still displaces the first revealed shortcuts by a whole line.
        if self.reduce_motion || android_mode() {
            self.home.reveal.snap(1.);
        } else {
            self.home.reveal.snap(0.);
        }
        self.home.reveal.set_target(1.0);
    }
    pub fn home_offset(&self) -> f32 {
        let d = config::design();
        d.motion.home_offset
            * (1.0
                - self
                    .home
                    .reveal
                    .value()
                    .clamp(0.0, d.motion.overshoot_limit))
    }
    pub(crate) fn home_page_position(&self) -> f32 {
        self.home.position.value()
    }
    pub(crate) fn home_page(&self) -> usize {
        self.home.page
    }
    /// While held, the spring is at rest at the actual fractional position.
    pub(crate) fn drag_home_page(&mut self, position: f32) {
        self.home.position.snap(position);
        self.home.page = position.round() as usize;
    }
    pub(crate) fn release_home_page(&mut self, w: f32, h: f32, page: usize, velocity: f32) {
        self.home.page = page.min(self.home_pages(w, h) - 1);
        self.home.position.set_target(self.home.page as f32);
        if self.reduce_motion {
            self.home.position.finish();
        } else {
            // At the last few pixels of a flick, carrying the full speed
            // beyond the selected page exposes a strip of the following one.
            // Keep the measured velocity up to the spring's braking envelope.
            let distance = self.home.page as f32 - self.home.position.value();
            let limit = distance.abs() * config::design().motion.spatial_stiffness.sqrt() * 0.9;
            let release = if distance * velocity >= 0. {
                velocity.clamp(-limit, limit)
            } else {
                velocity
            };
            self.home.position.set_velocity(release);
        }
    }
    pub fn turn_home_page(&mut self, w: f32, h: f32, delta: i32) {
        let extra = usize::from(self.dragged_identity.is_some());
        self.home.page = (self.home.page as i64 + i64::from(delta))
            .clamp(0, (self.home_pages(w, h) + extra - 1) as i64) as usize;
        self.home.position.set_target(self.home.page as f32);
        if let Some(key) = self.home.pressed.take().and_then(HomeHit::widget_key) {
            self.press_end(key);
        }
        if self.reduce_motion {
            self.home.position.finish();
        }
    }
    pub fn clamp_home_page(&mut self, w: f32, h: f32) {
        self.home.last_size = (w, h);
        // The widget editor may deliberately visit an empty destination.
        if !self.editing_widgets()
            && self.dragged_identity.is_none()
            && self.home.page >= self.home_pages(w, h)
        {
            self.turn_home_page(w, h, 0);
        }
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
