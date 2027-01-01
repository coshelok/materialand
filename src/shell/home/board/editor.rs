//! All controls, preview hits and keyboard traversal share the same grid.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Add,
    Pick(usize),
    Prev,
    Next,
    Shrink,
    Grow,
    Remove,
    Reset,
    Cancel,
    Done,
}
use Action::*;

pub(super) struct Controls {
    pub panel: RectF,
    pub buttons: Vec<(Action, RectF)>,
    pub columns: usize,
    pub capacity: usize,
}

impl Controls {
    pub fn new(board: &Board, w: f32, h: f32) -> Self {
        let edit = board.edit.as_ref().unwrap();
        let width = (w - 20.).clamp(1., if edit.picker.is_some() { 844. } else { 648. });
        let mut buttons = vec![];
        let mut columns = 1;
        let mut capacity = 1;
        let mut panel = RectF {
            x: (w - width) / 2.,
            y: 0.,
            w: width,
            h: 0.,
        };
        if let Some(selected) = edit.picker {
            panel.h = (h - 24.).clamp(1., 600.);
            panel.y = (h - panel.h) / 2.;
            columns = ((width / 218.) as usize).clamp(1, 3);
            let rows = if panel.h > 440. { 2 } else { 1 };
            capacity = rows * columns;
            let first = selected / capacity * capacity;
            let count = (board.count() - first).min(capacity);
            let used_rows = count.div_ceil(columns);
            if used_rows < rows {
                panel.h = panel.h.min(398.);
                panel.y = (h - panel.h) / 2.;
            }
            let col = ((width - 32.) / columns.min(count) as f32).max(1.);
            let row = ((panel.h - 138.) / used_rows as f32).max(1.);
            for i in first..(first + capacity).min(board.count()) {
                let len = (count - (i - first) / columns * columns).min(columns);
                let left = panel.x + (panel.w - col * len as f32) * 0.5;
                buttons.push((
                    Pick(i),
                    RectF {
                        x: left + 4. + ((i - first) % columns) as f32 * col,
                        y: panel.y + 76. + ((i - first) / columns) as f32 * row,
                        w: (col - 8.).max(1.),
                        h: (row - 8.).max(1.),
                    },
                ));
            }
            let side = width.min(180.) / 4.;
            for (action, x, y) in [
                (Cancel, panel.right() - side - 16., panel.y + 12.),
                (Prev, panel.x + 16., panel.bottom() - 56.),
                (Next, panel.right() - side - 16., panel.bottom() - 56.),
            ] {
                if action != Cancel && board.count() <= capacity {
                    continue;
                }
                buttons.push((
                    action,
                    RectF {
                        x,
                        y,
                        w: side,
                        h: 44.,
                    },
                ));
            }
        } else {
            let actions = [Add, Prev, Next, Shrink, Grow, Remove, Reset, Cancel, Done];
            let across = if width < 404. { 5 } else { actions.len() };
            let step = ((width - 20.) / across as f32).max(1.);
            panel.h = if across < actions.len() { 142. } else { 94. };
            panel.y = (h - panel.h - 12.).max(0.);
            for (i, action) in actions.into_iter().enumerate() {
                buttons.push((
                    action,
                    RectF {
                        x: panel.x + 12. + (i % across) as f32 * step,
                        y: panel.y + 38. + (i / across) as f32 * 48.,
                        w: (step - 4.).max(1.),
                        h: 44.,
                    },
                ));
            }
        }
        Self {
            panel,
            buttons,
            columns,
            capacity,
        }
    }
}
impl Board {
    pub(in crate::shell::home) fn tick(&mut self, dt: f32) -> bool {
        self.entry.as_mut().is_some_and(|s| s.step(dt))
    }
    pub(in crate::shell::home) fn finish(&mut self) {
        if let Some(s) = &mut self.entry {
            s.finish();
        }
    }
    pub(super) fn placement(&self, panel: RectF) -> CardPlacement {
        let p = self.entry.as_ref().map_or(1., |s| s.value().clamp(0., 1.));
        let inset = 0.035 * (1. - p);
        CardPlacement {
            source: panel,
            target: RectF {
                x: panel.x + panel.w * inset,
                y: panel.y + panel.h * inset + 24. * (1. - p),
                w: panel.w * (1. - 2. * inset),
                h: panel.h * (1. - 2. * inset),
            },
        }
    }
    pub(super) fn start(&mut self, reduced: bool) {
        self.entry = (!reduced).then(|| {
            let mut s = Spring::spatial(0.).scaled(config::design().motion.widget_speed);
            s.set_target(1.);
            s
        });
    }
}
fn occupied() -> &'static str {
    ui("Space occupied", "Место занято")
}

impl Shell {
    fn widget_action(&mut self, action: Action) {
        let home = &mut self.home;
        let Some(mut e) = home.board.edit.take() else {
            return;
        };
        let (w, h) = home.last_size;
        let l = home_layout(w, h);
        let mut close = None;
        e.error = None;
        match action {
            Add => {
                e.picker = Some(0);
                home.board.start(self.reduce_motion);
            }
            Cancel if e.picker.is_some() => e.picker = None,
            Cancel | Done => close = Some(action == Done),
            Pick(index) => {
                let id = home.board.id(index);
                if let Some(i) = e.slots.iter().position(|s| s.id == id) {
                    e.selected = Some(i);
                    e.picker = None;
                    home.page = e.slots[i].page;
                } else if e.slots.len() < LIMIT {
                    let last = e
                        .slots
                        .iter()
                        .map(|s| s.page)
                        .max()
                        .unwrap_or(0)
                        .max(home.cells(l).values().map(|c| c.page).max().unwrap_or(0));
                    let slot = home
                        .free_slot(l, &e.slots, id, home.page)
                        .or_else(|| home.free_slot(l, &e.slots, id, (last + 1).min(4096)));
                    if let Some(slot) = slot {
                        home.page = slot.page;
                        e.selected = Some(e.slots.len());
                        e.slots.push(slot);
                        e.picker = None;
                        e.reset = false;
                    } else {
                        e.error = Some(occupied());
                    }
                } else {
                    e.error = Some(ui("Widget limit reached", "Достигнут лимит виджетов"));
                }
            }
            Prev | Next if e.picker.is_some() => {
                let i = e.picker.unwrap();
                home.board.edit = Some(e);
                let n = Controls::new(&home.board, w, h).capacity;
                e = home.board.edit.take().unwrap();
                let count = home.board.count();
                let pages = count.div_ceil(n);
                let page = (i / n + if action == Next { 1 } else { pages - 1 }) % pages;
                e.picker = Some(page * n);
            }
            Prev | Next => {
                let next = if action == Next {
                    (home.page + 1).min(4096)
                } else {
                    home.page.saturating_sub(1)
                };
                if let Some(i) = e.selected {
                    let mut moved = e.slots[i].clone();
                    moved.page = next;
                    if home.vacant(l, &e.slots, &moved) {
                        e.slots[i] = moved;
                        e.reset = false;
                    } else {
                        e.error = Some(occupied());
                    }
                }
                if e.error.is_none() {
                    home.page = next;
                }
            }
            Remove => {
                if let Some(i) = e.selected.take() {
                    e.slots.remove(i);
                    e.reset = false;
                }
            }
            Shrink | Grow => {
                if let Some(i) = e.selected {
                    let mut s = e.slots[i].clone();
                    let area = canvas(l);
                    let old = geometry(&s, area, s.page as f32).target;
                    s.scale = (s.scale + if action == Grow { 0.1 } else { -0.1 }).clamp(0.65, 1.65);
                    locate(&mut s, area, old.x, old.y);
                    if home.vacant(l, &e.slots, &s) {
                        e.slots[i] = s;
                        e.reset = false;
                    } else {
                        e.error = Some(occupied());
                    }
                }
            }
            Reset => {
                e.slots = home.default_slots(l);
                e.selected = None;
                e.reset = true;
                home.page = 0;
            }
        }
        if e.picker.is_none() {
            e.initial = false;
        }
        home.position.snap(home.page as f32);
        home.board.edit = Some(e);
        if let Some(save) = close {
            self.close_widget_editor(save);
        }
    }
    pub fn widget_motion(&mut self, p: Cursor) {
        let home = &mut self.home;
        let Some(e) = home.board.edit.as_mut() else {
            return;
        };
        if let Some((origin, index)) = e.picker_drag {
            if (p.x - origin.x).hypot(p.y - origin.y) < 8. {
                return;
            }
            e.picker_drag = None;
            let before = CatalogDrag {
                page: home.page,
                count: e.slots.len(),
                selected: e.selected,
                picker: index,
                initial: e.initial,
                reset: e.reset,
            };
            self.widget_action(Pick(index));
            let home = &mut self.home;
            let e = home.board.edit.as_mut().unwrap();
            if e.picker.is_some() {
                return;
            }
            if let Some(i) = e.selected {
                let s = &e.slots[i];
                e.from_catalog = Some(before);
                let r = geometry(
                    s,
                    canvas(home_layout(home.last_size.0, home.last_size.1)),
                    home.page as f32,
                )
                .target;
                e.drag = Some((
                    ((r.x + r.w / 2.) as f64, (r.y + r.h / 2.) as f64).into(),
                    s.clone(),
                    false,
                ));
                self.widget_motion(p);
            }
            return;
        }
        let (Some((origin, old, resize)), Some(i)) = (&e.drag, e.selected) else {
            return;
        };
        let l = home_layout(home.last_size.0, home.last_size.1);
        let area = canvas(l);
        let rect = geometry(old, area, old.page as f32).target;
        let (dx, dy) = ((p.x - origin.x) as f32, (p.y - origin.y) as f32);
        let s = &mut e.slots[i];
        if *resize {
            let delta = (dx * rect.w + dy * rect.h) / (rect.w * rect.w + rect.h * rect.h);
            s.scale = (old.scale * (1. + delta)).clamp(0.65, 1.65);
            locate(s, area, rect.x, rect.y);
        } else {
            locate(s, area, rect.x + dx, rect.y + dy);
        }
    }
    pub fn widget_button(&mut self, p: Cursor, pressed: bool) {
        let home = &mut self.home;
        let (w, h) = home.last_size;
        let l = home_layout(w, h);
        if !pressed {
            if let Some((_, index)) = home.board.edit.as_mut().and_then(|e| e.picker_drag.take()) {
                self.widget_action(Pick(index));
                return;
            }
            if let Some(mut e) = home.board.edit.take() {
                if let (Some((_, before, _)), Some(i)) = (e.drag.take(), e.selected) {
                    if !home.vacant(l, &e.slots, &e.slots[i]) {
                        e.rollback_drag(before, i, &mut home.page);
                        home.position.snap(home.page as f32);
                        e.error = Some(occupied());
                    } else {
                        e.from_catalog = None;
                        if before != e.slots[i] {
                            e.reset = false;
                        }
                    }
                }
                home.board.edit = Some(e);
            }
            return;
        }
        let controls = Controls::new(&home.board, w, h);
        let local = home.board.placement(controls.panel).unmap(p);
        if let Some((action, _)) = controls.buttons.iter().find(|(_, r)| r.contains(local)) {
            if let Pick(index) = *action {
                home.board.edit.as_mut().unwrap().picker_drag = Some((p, index));
            } else {
                self.widget_action(*action);
            }
            return;
        }
        if controls.panel.contains(local) {
            return;
        }
        let e = home.board.edit.as_mut().unwrap();
        if e.picker.is_some() {
            self.widget_action(Cancel);
            return;
        }
        e.error = None;
        e.selected = None;
        for (i, slot) in e.slots.iter().enumerate().rev() {
            if slot.page != home.page {
                continue;
            }
            let rect = geometry(slot, canvas(l), home.page as f32).target;
            if rect.contains(p) {
                e.selected = Some(i);
                let resize = rect.right() - p.x as f32 <= 40. && rect.bottom() - p.y as f32 <= 40.;
                e.drag = Some((p, slot.clone(), resize));
                break;
            }
        }
    }
    pub fn widget_key(&mut self, sym: Keysym, shift: bool) {
        let home = &mut self.home;
        let (w, h) = home.last_size;
        let controls = Controls::new(&home.board, w, h);
        let count = home.board.count();
        let page = home.page;
        let e = home.board.edit.as_mut().unwrap();
        if e.drag.is_some() || e.picker_drag.is_some() {
            if sym == Keysym::Escape {
                self.cancel_widget_drag();
            }
            return;
        }
        let pick = e.picker;
        let action = match sym {
            Keysym::Escape => Cancel,
            Keysym::Return | Keysym::KP_Enter | Keysym::space => pick.map_or(Done, Pick),
            Keysym::Page_Up => Prev,
            Keysym::Page_Down => Next,
            _ if pick.is_some() => {
                let dx = match sym {
                    Keysym::Left | Keysym::ISO_Left_Tab => -1,
                    Keysym::Tab if shift => -1,
                    Keysym::Tab | Keysym::Right => 1,
                    Keysym::Down => controls.columns as isize,
                    Keysym::Up => -(controls.columns as isize),
                    _ => return,
                };
                e.picker = Some((pick.unwrap() as isize + dx).rem_euclid(count as isize) as usize);
                return;
            }
            Keysym::Insert | Keysym::F2 => Add,
            Keysym::Delete => Remove,
            Keysym::plus | Keysym::equal | Keysym::KP_Add => Grow,
            Keysym::minus | Keysym::KP_Subtract => Shrink,
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                let mut valid = e
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.page == page)
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>();
                if shift {
                    valid.reverse();
                }
                e.selected = valid
                    .iter()
                    .copied()
                    .find(|i| {
                        e.selected
                            .is_none_or(|j| if shift { *i < j } else { *i > j })
                    })
                    .or(valid.first().copied());
                return;
            }
            Keysym::Left | Keysym::Up if shift => Shrink,
            Keysym::Right | Keysym::Down if shift => Grow,
            Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down => {
                if let Some(i) = e.selected {
                    let pos: Cursor = (0., 0.).into();
                    e.drag = Some((pos, e.slots[i].clone(), false));
                    let offset = match sym {
                        Keysym::Left => (-12., 0.),
                        Keysym::Right => (12., 0.),
                        Keysym::Up => (0., -12.),
                        _ => (0., 12.),
                    };
                    self.widget_motion(offset.into());
                    self.widget_button(pos, false);
                }
                return;
            }
            _ => return,
        };
        self.widget_action(action);
    }
}
