//! A private draft for the Android controls column. Nothing in this layer
//! dispatches QuickAction or sends commands to hardware services.
use super::*;
use smithay::input::keyboard::Keysym;

mod layout;
mod paint;
use layout::{center, Grid};

type Cursor = Point<f64, Logical>;
type Texture = Option<(u64, MemoryRenderBuffer)>;

pub(crate) fn edit_tiles_button(panel: RectF, split: bool) -> Option<RectF> {
    // Narrow or very short columns keep the scrolling editor in Settings.
    let min_height = if quick_columns(panel.w) == 1 {
        690.
    } else {
        600.
    };
    (android_mode() && panel.w >= 540. && panel.h >= min_height)
        .then(|| shade_header_button(panel, if split { 2 } else { 3 }))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Tile(QuickAction),
    Remove(QuickAction),
    Handle(QuickAction),
    Resize(QuickAction),
    Move(i32),
    Cancel,
    Outside,
    Done,
    Empty,
}

struct Touch {
    hit: Hit,
    start: Cursor,
    origin: Cursor,
    // Hit the original slots while siblings move out of the way. Indexing
    // by their animated bounds makes mixed-width rows swap back and forth.
    slots: Vec<RectF>,
    dragging: bool,
    was_small: bool,
}

struct Pose {
    x: Spring,
    y: Spring,
    scale: Spring,
    texture: Texture,
    outgoing: Option<(MemoryRenderBuffer, RectF)>,
    fade: Spring,
}

impl Pose {
    fn rect(&self, slot: RectF) -> RectF {
        let w = (slot.w * self.scale.value()).round();
        let h = (slot.h * self.scale.value()).round();
        RectF {
            x: (self.x.value() - w / 2.).round(),
            y: (self.y.value() - h / 2.).round(),
            w,
            h,
        }
    }
}

pub(super) struct Editor {
    panel: RectF,
    pencil: RectF,
    pub(super) progress: Spring,
    tiles: Vec<QuickAction>,
    compact: Vec<QuickAction>,
    selected: Option<QuickAction>,
    hover: Hit,
    touch: Option<Touch>,
    grid: Grid,
    poses: [Pose; 8],
    background: Texture,
    header: Texture,
    heading: Texture,
    toolbar: Texture,
}

impl Shell {
    pub(crate) fn editing_tiles(&self) -> bool {
        self.tile_editor.is_some()
    }

    pub(crate) fn cancel_tile_editor(&mut self) {
        self.tile_editor = None;
    }

    pub(crate) fn open_tile_editor(&mut self, w: f32, h: f32) {
        let panel = quick_settings_rect(w, h);
        let Some(pencil) = edit_tiles_button(panel, shade_split(w)) else {
            return;
        };
        let d = config::design();
        let tiles = d.android.tiles.clone();
        let compact = d.android.compact_tiles.clone();
        let grid = Grid::new(panel, &tiles, &compact);
        let mut progress = style_motion::reveal_spring();
        progress.set_target(1.);
        let spring = |v| Spring::spatial(v).scaled(d.motion.shade_speed);
        let poses = std::array::from_fn(|i| {
            let (x, y) = center(grid.slots[i]);
            Pose {
                x: spring(x),
                y: spring(y),
                scale: Spring::responsive(1.),
                texture: None,
                outgoing: None,
                fade: Spring::effects(1.).scaled(d.motion.shade_speed * 0.7),
            }
        });
        self.hover_tile = None;
        self.focus_tile = None;
        self.style_motion.finish();
        self.tile_editor = Some(Box::new(Editor {
            panel,
            pencil,
            progress,
            tiles,
            compact,
            selected: None,
            hover: Hit::Empty,
            touch: None,
            grid,
            poses,
            background: None,
            header: None,
            heading: None,
            toolbar: None,
        }));
        self.tick_tile_editor(0.);
    }

    pub(super) fn tick_tile_editor(&mut self, dt: f32) -> bool {
        let Some(e) = self.tile_editor.as_mut() else {
            return false;
        };
        let mut active = false;
        for s in std::iter::once(&mut e.progress).chain(
            e.poses
                .iter_mut()
                .flat_map(|p| [&mut p.x, &mut p.y, &mut p.scale, &mut p.fade]),
        ) {
            if self.reduce_motion {
                s.finish();
            } else {
                active |= s.step(dt);
            }
        }
        for pose in &mut e.poses {
            if pose.fade.value() >= 0.999 {
                pose.outgoing = None;
            }
        }
        if e.progress.target() == 0. && e.progress.value() < 0.01 {
            self.tile_editor = None;
            return true;
        }
        active
    }

    pub(crate) fn tile_editor_motion(&mut self, cursor: Cursor) {
        if let Some(e) = &mut self.tile_editor {
            e.motion(cursor);
            if self.reduce_motion {
                self.tick_tile_editor(0.);
            }
        }
    }

    pub(crate) fn tile_editor_button(
        &mut self,
        cursor: Cursor,
        down: bool,
    ) -> Option<config::AppearanceEdits> {
        let e = self.tile_editor.as_mut()?;
        if e.progress.target() == 0. {
            return None;
        }
        let hit = e.hit(cursor);
        if down {
            let clip = e.clip();
            if !matches!(hit, Hit::Outside) && !clip.rect.contains_rounded(cursor, clip.radius) {
                return None;
            }
            let mut origin = cursor;
            let mut slots = Vec::new();
            if let Hit::Tile(a) = hit {
                let pose = &mut e.poses[quick_action_index(a)];
                pose.scale.set_target(0.94);
                origin = (f64::from(pose.x.value()), f64::from(pose.y.value())).into();
                slots = e.tiles.iter().map(|&tile| e.grid.slot(tile)).collect();
            }
            e.touch = Some(Touch {
                hit,
                start: cursor,
                origin,
                slots,
                dragging: false,
                was_small: matches!(hit, Hit::Handle(a) if e.compact.contains(&a)),
            });
            return None;
        }
        let press = e.touch.take()?;
        e.layout(None);
        let result = if !press.dragging && (press.hit == hit || press.start == cursor) {
            e.activate(press.hit)
        } else {
            None
        };
        self.tick_tile_editor(0.);
        result
    }

    pub(crate) fn tile_editor_key(
        &mut self,
        sym: Keysym,
        shift: bool,
        ctrl: bool,
    ) -> Option<config::AppearanceEdits> {
        let e = self.tile_editor.as_mut()?;
        if e.progress.target() == 0. {
            return None;
        }
        let hit = match sym {
            Keysym::Escape | Keysym::XF86_Back => Hit::Cancel,
            _ if e.touch.is_some() => return None,
            Keysym::Return | Keysym::KP_Enter if ctrl => Hit::Done,
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                Hit::Tile(e.selected.unwrap_or(e.tiles[0]))
            }
            Keysym::Delete | Keysym::BackSpace => Hit::Remove(e.selected?),
            Keysym::Left | Keysym::Up if ctrl => Hit::Move(-1),
            Keysym::Right | Keysym::Down if ctrl => Hit::Move(1),
            _ => {
                let actions = || e.tiles.iter().chain(&e.grid.hidden).copied();
                let current = actions().position(|a| Some(a) == e.selected);
                let at = |i| actions().nth(i).unwrap();
                let i = shade_focus(sym, shift, current, QuickAction::ANDROID.len(), |i| {
                    e.grid.slot(at(i))
                })?;
                e.selected = Some(at(i));
                e.hover = Hit::Empty;
                return None;
            }
        };
        let result = e.activate(hit);
        self.tick_tile_editor(0.);
        result
    }
}

impl Editor {
    fn layout(&mut self, changed: Option<QuickAction>) {
        let grid = Grid::new(self.panel, &self.tiles, &self.compact);
        let held = self.touch.as_ref().and_then(|touch| match touch.hit {
            Hit::Tile(a) if touch.dragging => Some(quick_action_index(a)),
            _ => None,
        });
        for (i, pose) in self.poses.iter_mut().enumerate() {
            let (x, y) = center(grid.slots[i]);
            // Crossing to a different row would send the tile diagonally
            // across neighbouring labels. Hand off at the two row ends
            // and keep the press owner's position under the pointer.
            let wrapping = self.grid.rows[i] != grid.rows[i]
                && (self.grid.slots[i].x - grid.slots[i].x).abs() > 32.;
            if held != Some(i) && (changed.map(quick_action_index) == Some(i) || wrapping) {
                let old = pose.rect(self.grid.slots[i]);
                pose.outgoing = pose.texture.take().map(|(_, buffer)| (buffer, old));
                let shift = if wrapping {
                    (x - pose.x.value()).signum() * 22.
                } else {
                    0.
                };
                pose.x.snap(x + shift);
                pose.y.snap(y);
                pose.scale.snap(0.82);
                pose.fade.snap(0.);
                pose.fade.set_target(1.);
            }
            pose.x.set_target(x);
            pose.y.set_target(y);
            pose.scale.set_target(1.);
        }
        self.grid = grid;
    }

    fn move_to(&mut self, tile: QuickAction, index: usize) {
        if let Some(old) = self.tiles.iter().position(|&a| a == tile) {
            if old != index && index < self.tiles.len() {
                self.tiles.remove(old);
                self.tiles.insert(index, tile);
                self.layout(None);
            }
        }
    }

    fn motion(&mut self, cursor: Cursor) {
        self.hover = self.hit(cursor);
        let Some(touch) = &mut self.touch else { return };
        let delta = cursor - touch.start;
        if let Hit::Handle(a) = touch.hit {
            let distance = if touch.was_small { delta.x } else { -delta.x };
            touch.dragging |= delta.x.hypot(delta.y) >= 7.;
            let changed = self.compact.contains(&a) != touch.was_small;
            if !changed && distance > 36. || changed && distance < 14. {
                self.activate(Hit::Resize(a));
            }
            return;
        }
        let Hit::Tile(a) = touch.hit else { return };
        if !self.tiles.contains(&a) || !touch.dragging && delta.x.hypot(delta.y) < 7. {
            return;
        }
        touch.dragging = true;
        self.hover = Hit::Empty;
        let at = touch.origin + delta;
        let dest = touch.slots.iter().position(|slot| slot.contains(cursor));
        self.selected = Some(a);
        if let Some(index) = dest {
            self.move_to(a, index);
        }
        let pose = &mut self.poses[quick_action_index(a)];
        pose.x.snap(at.x as f32);
        pose.y.snap(at.y as f32);
        pose.scale.set_target(1.055);
    }

    fn activate(&mut self, hit: Hit) -> Option<config::AppearanceEdits> {
        match hit {
            Hit::Done | Hit::Cancel | Hit::Outside => {
                self.progress.set_target(0.);
                self.touch = None;
                let current = &config::design().android;
                if hit == Hit::Done
                    && (self.tiles != current.tiles || self.compact != current.compact_tiles)
                {
                    return Some(config::AppearanceEdits {
                        tiles: (self.tiles != current.tiles).then(|| self.tiles.clone()),
                        compact_tiles: (self.compact != current.compact_tiles)
                            .then(|| self.compact.clone()),
                        ..Default::default()
                    });
                }
            }
            Hit::Remove(a) if self.tiles.len() > 1 && self.tiles.contains(&a) => {
                self.tiles.retain(|&t| t != a);
                self.selected = None;
                self.layout(Some(a));
            }
            Hit::Tile(a) if !self.tiles.contains(&a) => {
                self.tiles.push(a);
                self.selected = Some(a);
                self.layout(Some(a));
            }
            Hit::Resize(a) | Hit::Handle(a) | Hit::Tile(a)
                if self.selected == Some(a) && a.supports_compact() =>
            {
                if self.compact.contains(&a) {
                    self.compact.retain(|&t| t != a);
                } else {
                    self.compact.push(a);
                }
                self.layout(Some(a));
            }
            Hit::Tile(a) => self.selected = Some(a),
            Hit::Move(step) => {
                let a = self.selected?;
                let index = self.tiles.iter().position(|&tile| tile == a)?;
                self.move_to(a, (index as i32 + step).max(0) as usize);
            }
            Hit::Empty => self.selected = None,
            _ => {}
        }
        None
    }
}
