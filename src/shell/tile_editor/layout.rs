use super::*;

// Brightness lives on its own rail, leaving one slot for fixed Style.
pub(super) const STYLE: usize = 3;
pub(super) const FOOTER: f32 = 96.;

pub(super) fn center(r: RectF) -> (f32, f32) {
    (r.x + r.w * 0.5, r.y + r.h * 0.5)
}

pub(super) struct Grid {
    pub slots: [RectF; 8],
    pub rows: [usize; 8],
    pub hidden: Vec<QuickAction>,
}

impl Grid {
    pub fn new(panel: RectF, tiles: &[QuickAction], compact: &[QuickAction]) -> Self {
        let hidden = QuickAction::ANDROID
            .into_iter()
            .filter(|a| !tiles.contains(a))
            .collect::<Vec<_>>();
        let columns = 2 * quick_columns(panel.w);
        let packed = pack_tiles(tiles, compact, columns);
        let rows = packed.clone().last().unwrap().0 + 1;
        let gap = if rows > 4 { 4. } else { 12. };
        let width = panel.w - 48.;
        let top = panel.y + 96.;
        let available = panel.bottom() - top - FOOTER - if hidden.is_empty() { 0. } else { 142. };
        let pitch = ((available + gap) / rows as f32).min(150.);
        let cell = (width + gap) / columns as f32;
        let mut slots = [panel; 8];
        let mut lines = [usize::MAX; 8];
        for (i, (row, col, span)) in packed.enumerate() {
            let id = tiles.get(i).copied().map_or(STYLE, quick_action_index);
            lines[id] = row;
            let x = panel.x + 24. + cell * col as f32;
            let y = top + pitch * row as f32;
            slots[id] = RectF {
                x: x.round(),
                y: y.round(),
                w: (x + cell * span as f32 - gap).round() - x.round(),
                h: (y + pitch - gap).round() - y.round(),
            };
        }
        let pitch = (width / hidden.len().max(1) as f32).min(150.);
        for (i, a) in hidden.iter().enumerate() {
            slots[quick_action_index(*a)] = RectF {
                x: (panel.x + 24. + i as f32 * pitch).round(),
                y: panel.bottom() - FOOTER - 94.,
                w: pitch.floor(),
                h: 94.,
            };
        }
        Self {
            slots,
            rows: lines,
            hidden,
        }
    }

    pub fn slot(&self, a: QuickAction) -> RectF {
        self.slots[quick_action_index(a)]
    }
}

pub(super) fn button(panel: RectF, hit: Hit) -> RectF {
    let footer = panel.bottom() - 76.;
    let (x, y, w) = match hit {
        Hit::Cancel => (panel.x + 20., panel.y + 20., 56.),
        Hit::Done => (panel.right() - 154., panel.y + 20., 130.),
        Hit::Move(-1) => (panel.right() - 144., footer, 56.),
        Hit::Move(_) => (panel.right() - 80., footer, 56.),
        Hit::Resize(_) => (panel.right() - 330., footer, 166.),
        _ => unreachable!(),
    };
    RectF { x, y, w, h: 56. }
}

pub(super) fn badge(r: RectF, small: bool) -> (f32, f32) {
    let x = if disc(r, small) {
        r.x + r.w * 0.5 + (r.h * 0.35).min(r.w * 0.34).min(48.) - 6.
    } else {
        r.right() - 20.
    };
    (x, r.y + 18.)
}

pub(super) fn disc(r: RectF, small: bool) -> bool {
    small && !(r.h < 68. && r.w > 210.)
}

pub(super) fn handle(r: RectF, small: bool) -> Option<(f32, f32)> {
    if r.h < 88. {
        return None;
    }
    let (x, y) = center(r);
    if small {
        let side = (r.h - 32.).min(r.w - 8.).min(102.);
        Some((x + side / 2. - 12., r.y + 4. + side * 0.61))
    } else {
        Some((r.right() - 21., y + 6.))
    }
}

impl Editor {
    pub(super) fn clip(&self) -> RoundedClip {
        let p = self.progress.value().clamp(0., 1.);
        let lerp = |a: f32, b: f32| a + p * (b - a);
        let from = self.pencil;
        RoundedClip {
            rect: RectF {
                x: lerp(from.x, self.panel.x),
                y: lerp(from.y, self.panel.y),
                w: lerp(from.w, self.panel.w),
                h: lerp(from.h, self.panel.h),
            },
            radius: lerp(from.w * 0.5, sheet_radius()),
        }
    }

    pub(super) fn hit(&self, p: Cursor) -> Hit {
        if !self.panel.contains_rounded(p, sheet_radius()) {
            return Hit::Outside;
        }
        for hit in [Hit::Cancel, Hit::Done] {
            if button(self.panel, hit).contains_rounded(p, 28.) {
                return hit;
            }
        }
        if let Some(a) = self.selected.filter(|a| self.tiles.contains(a)) {
            for hit in [Hit::Move(-1), Hit::Move(1), Hit::Resize(a)] {
                if button(self.panel, hit).contains_rounded(p, 28.)
                    && (hit != Hit::Resize(a) || a.supports_compact())
                {
                    return hit;
                }
            }
        }
        for &a in self.tiles.iter().chain(&self.grid.hidden) {
            let r = self.poses[quick_action_index(a)].rect(self.grid.slot(a));
            if !r.contains(p) {
                continue;
            }
            let (x, y) = badge(r, self.compact.contains(&a));
            if self.tiles.len() > 1
                && self.tiles.contains(&a)
                && (p.x as f32 - x).hypot(p.y as f32 - y) < 22.
            {
                return Hit::Remove(a);
            }
            if self.selected == Some(a)
                && self.tiles.contains(&a)
                && a.supports_compact()
                && handle(r, self.compact.contains(&a)).is_some_and(|(x, y)| {
                    (p.x as f32 - x).abs() < 16. && (p.y as f32 - y).abs() < 23.
                })
            {
                return Hit::Handle(a);
            }
            return Hit::Tile(a);
        }
        Hit::Empty
    }
}
