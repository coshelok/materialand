//! Free placement uses normalized travel inside the Home viewport. Saved
//! shortcuts keep their cells. An invalid drop returns to its last valid pose.
use super::{layout::HomeLayout, *};
use crate::config::widgets::{Slot, Store, BUILTINS, LIMIT};
use crate::shell::placement::CardPlacement;
use smithay::input::keyboard::Keysym;
mod editor;
mod paint;

type Cursor = Point<f64, Logical>;

#[derive(Default)]
pub(super) struct Board {
    store: Store,
    entry: Option<Spring>,
    invalid: bool,
    edit: Option<Edit>,
    textures: HashMap<String, LayerCache>,
    panel: LayerCache,
    outline: LayerCache,
}

struct Edit {
    slots: Vec<Slot>,
    selected: Option<usize>,
    picker: Option<usize>,
    drag: Option<(Cursor, Slot, bool)>,
    error: Option<&'static str>,
    reset: bool,
    original_page: usize,
    // Preserve the actual Home composition behind the first catalog visit.
    initial: bool,
    picker_drag: Option<(Cursor, usize)>,
    from_catalog: Option<CatalogDrag>,
}

// Picking an item can create a page, select an existing instance or leave
// the default arrangement. Keep the pre-drag state until a valid drop.
struct CatalogDrag {
    page: usize,
    count: usize,
    selected: Option<usize>,
    picker: usize,
    initial: bool,
    reset: bool,
}

impl Edit {
    fn rollback_drag(&mut self, before: Slot, i: usize, page: &mut usize) {
        self.slots[i] = before;
        if let Some(origin) = self.from_catalog.take() {
            self.slots.truncate(origin.count);
            self.selected = origin.selected;
            self.picker = Some(origin.picker);
            self.initial = origin.initial;
            self.reset = origin.reset;
            *page = origin.page;
        }
    }
}

impl Board {
    pub(super) fn load(&mut self, path: std::path::PathBuf) {
        match Store::load(path) {
            Ok(store) => {
                self.store = store;
                self.invalid = false;
            }
            Err(error) => {
                self.invalid = true;
                tracing::warn!(%error,"Widget layout kept untouched");
            }
        }
    }

    pub(super) fn slots(&self) -> Option<&[Slot]> {
        if !android_mode() {
            return None;
        }
        self.edit
            .as_ref()
            .filter(|e| !e.initial)
            .map(|e| e.slots.as_slice())
            .or(self.store.slots.as_deref())
    }
    fn count(&self) -> usize {
        BUILTINS.len() + self.store.catalog.len()
    }
    fn id(&self, i: usize) -> &str {
        if let Some(id) = BUILTINS.get(i) {
            id
        } else {
            &self.store.catalog[i - BUILTINS.len()].0
        }
    }
    fn label(&self, id: &str) -> &str {
        match id {
            "clock" => ui("Digital clock", "Цифровые часы"),
            "analog" => ui("Analog clock", "Со стрелками"),
            "date" => ui("Date", "Дата"),
            "focus" => ui("Focus timer", "Таймер"),
            "player" => ui("Media player", "Плеер"),
            "battery" => ui("Battery", "Батарея"),
            _ => self
                .store
                .catalog
                .iter()
                .find(|(name, _)| name == id)
                .map_or(ui("Unavailable", "Недоступно"), |(_, d)| &d.title),
        }
    }
}

fn base(id: &str) -> RectF {
    let (w, h) = match id {
        "analog" => (232., 232.),
        "clock" => (416., 180.),
        "date" => (350., 116.),
        "focus" => (dial::WIDTH, 200.),
        "player" => (360., 200.),
        "battery" => (232., 160.),
        _ => (364., 172.),
    };
    RectF { x: 0., y: 0., w, h }
}
fn canvas(l: HomeLayout) -> RectF {
    RectF {
        h: (l.grid.bottom() - l.area.y).max(1.),
        ..l.area
    }
}
fn geometry(slot: &Slot, area: RectF, position: f32) -> CardPlacement {
    let source = base(&slot.id);
    let scale = slot.scale.min(area.w / source.w).min(area.h / source.h);
    let w = (source.w * scale).round().max(1.);
    let h = (source.h * scale).round().max(1.);
    let target = RectF {
        x: area.x
            + (area.w - w) * slot.x
            + (slot.page as f32 - position)
                * (layout::page_view(area).w + config::design().home.page_gap),
        y: area.y + (area.h - h) * slot.y,
        w,
        h,
    };
    CardPlacement { source, target }
}
fn locate(slot: &mut Slot, area: RectF, x: f32, y: f32) {
    let r = geometry(slot, area, slot.page as f32).target;
    slot.x = ((x - area.x) / (area.w - r.w).max(1.)).clamp(0., 1.);
    slot.y = ((y - area.y) / (area.h - r.h).max(1.)).clamp(0., 1.);
}
fn overlaps(a: RectF, b: RectF) -> bool {
    a.x < b.right() + 6. && b.x < a.right() + 6. && a.y < b.bottom() + 6. && b.y < a.bottom() + 6.
}
impl Home {
    fn default_slots(&self, l: HomeLayout) -> Vec<Slot> {
        let d = config::design();
        let mut list = Vec::new();
        for (show, id) in [
            (
                d.home.show_clock,
                if d.android.clock == "analog" {
                    "analog"
                } else {
                    "clock"
                },
            ),
            (d.home.show_date, "date"),
            (d.android.show_timer, "focus"),
            (d.android.show_player, "player"),
        ] {
            if !show {
                continue;
            }
            if let Some(mut slot) = self.free_slot(l, &list, id, 0) {
                if d.home.clock_side == "right" {
                    slot.x = 1. - slot.x;
                }
                if !self.vacant(l, &list, &slot) {
                    slot.x = 1. - slot.x;
                }
                list.push(slot);
            }
        }
        list
    }

    fn vacant(&self, layout: HomeLayout, slots: &[Slot], candidate: &Slot) -> bool {
        let area = canvas(layout);
        let page = candidate.page as f32;
        let r = geometry(candidate, area, page).target;
        !slots.iter().any(|s| {
            s.id != candidate.id
                && s.page == candidate.page
                && overlaps(r, geometry(s, area, page).target)
        }) && !self
            .cells(layout)
            .values()
            .any(|&cell| cell.page == candidate.page && overlaps(r, layout.tile(cell, page, 0.)))
    }

    fn free_slot(&self, layout: HomeLayout, slots: &[Slot], id: &str, page: usize) -> Option<Slot> {
        let area = canvas(layout);
        let mut slot = Slot {
            id: id.into(),
            page,
            x: 0.,
            y: 0.,
            scale: 1.,
        };
        // Search in coarse steps, including the far edge. This runs on
        // insertion only, never on a frame tick or during pointer motion.
        let cells = self.cells(layout);
        let mut taken: Vec<_> = slots
            .iter()
            .filter(|s| s.page == page)
            .map(|s| geometry(s, area, page as f32).target)
            .collect();
        taken.extend(
            cells
                .values()
                .filter(|c| c.page == page)
                .map(|c| layout.tile(*c, page as f32, 0.)),
        );
        for scale in [1., 0.8, 0.65] {
            slot.scale = scale;
            for y in 0..=24 {
                for x in 0..=40 {
                    slot.x = x as f32 / 40.;
                    slot.y = y as f32 / 24.;
                    let rect = geometry(&slot, area, page as f32).target;
                    if !taken.iter().any(|&r| overlaps(r, rect)) {
                        return Some(slot);
                    }
                }
            }
        }
        None
    }

    pub(super) fn widget_occupies(&self, layout: HomeLayout, cell: workspace::Cell) -> bool {
        self.board.slots().is_some_and(|slots| {
            slots.iter().filter(|s| s.page == cell.page).any(|s| {
                overlaps(
                    layout.tile(cell, cell.page as f32, 0.),
                    geometry(s, canvas(layout), cell.page as f32).target,
                )
            })
        })
    }
}

impl Shell {
    pub fn editing_widgets(&self) -> bool {
        self.home.board.edit.is_some()
    }

    /// The placement bar replaces the dock, search and navigation targets.
    pub fn placing_widgets(&self) -> bool {
        self.home
            .board
            .edit
            .as_ref()
            .is_some_and(|e| e.picker.is_none())
    }

    pub fn manual_widgets(&self) -> bool {
        self.home.board.slots().is_some()
    }

    pub fn open_widget_editor(&mut self, w: f32, h: f32) {
        if !android_mode() || self.editing_widgets() {
            return;
        }
        let l = home_layout(w, h);
        let home = &mut self.home;
        home.board.store.reload();
        home.board.textures.clear();
        home.board.panel.clear();
        home.cache.clear();
        home.position.snap(home.page as f32);
        home.last_size = (w, h);
        home.board.start(self.reduce_motion);
        let slots = home
            .board
            .store
            .slots
            .clone()
            .unwrap_or_else(|| home.default_slots(l));
        let error = home
            .board
            .invalid
            .then(|| ui("Invalid widgets.json", "Ошибка в widgets.json"));
        home.board.edit = Some(Edit {
            slots,
            selected: None,
            picker: Some(0),
            drag: None,
            error,
            reset: home.board.store.slots.is_none(),
            initial: true,
            picker_drag: None,
            from_catalog: None,
            original_page: home.page,
        });
    }

    pub fn close_widget_editor(&mut self, save: bool) {
        let Some(mut edit) = self.home.board.edit.take() else {
            return;
        };
        if save {
            let board = &mut self.home.board;
            if board.invalid
                || board
                    .store
                    .save((!edit.reset).then(|| edit.slots.clone()))
                    .is_err()
            {
                edit.error = Some(ui("Cannot save layout", "Не удалось сохранить"));
                board.edit = Some(edit);
                return;
            }
            self.style_previews = None;
            self.qs_layer.clear();
        } else {
            self.home.page = edit.original_page;
        }
        self.home.board.panel.clear();
        self.home.board.outline.clear();
        self.home.board.entry = None;
        self.home.board.textures.clear();
        self.home.cache.clear();
        let (w, h) = self.home.last_size;
        self.home.page = self.home.page.min(self.home_pages(w, h) - 1);
        self.home.position.snap(self.home.page as f32);
    }

    pub fn cancel_widget_drag(&mut self) {
        if let Some(edit) = self.home.board.edit.as_mut() {
            edit.picker_drag = None;
            if let (Some((_, previous, _)), Some(i)) = (edit.drag.take(), edit.selected) {
                edit.rollback_drag(previous, i, &mut self.home.page);
                self.home.position.snap(self.home.page as f32);
            }
        }
    }

    pub(super) fn board_hit(&self, l: HomeLayout, p: Cursor) -> Option<HomeHit> {
        if self.home.remove_target || !layout::page_view(canvas(l)).contains(p) {
            return None;
        }
        for slot in self.home.board.slots()?.iter().rev() {
            let pose = self.widget_pose(slot, l);
            let local = pose.unmap(p);
            let r = pose.source;
            let radius = match slot.id.as_str() {
                "clock" => r.h / 2.,
                "date" => 40.,
                _ => 42.,
            };
            let hit = if slot.id == "analog" {
                let (dx, dy) = (local.x as f32 - r.w / 2., local.y as f32 - r.h / 2.);
                dx.hypot(dy) <= HomeLayout::face_radius(r.w / 2. - 2., dy.atan2(dx))
            } else {
                r.contains_rounded(local, radius)
            };
            if !hit {
                continue;
            }
            return match slot.id.as_str() {
                "clock" | "analog" | "date" => Some(HomeHit::Calendar),
                "focus" => dial::hit(&self.home.timer, local).map(HomeHit::Focus),
                "player" => player::hit(self.player.as_ref()?, local)
                    .map(|cmd| HomeHit::Player(cmd, self.media_revision)),
                _ => None,
            };
        }
        None
    }

    fn widget_pose(&self, slot: &Slot, l: HomeLayout) -> CardPlacement {
        let mut pose = geometry(slot, canvas(l), self.home.position.value());
        let scale = match slot.id.as_str() {
            "focus" => self.press_scale(PressKey::Timer),
            "player" => self.press_scale(PressKey::Player),
            _ => 1.,
        };
        let r = &mut pose.target;
        r.x += r.w * (1. - scale) * 0.5;
        r.y += r.h * (1. - scale) * 0.5;
        r.w *= scale;
        r.h *= scale;
        pose
    }
}

#[cfg(test)]
mod tests;
