//! Launcher geometry.
use super::*;
pub fn launcher_card(win_w: f32, win_h: f32) -> RectF {
    let design = crate::config::design();
    if android_mode() && design.launcher.fullscreen {
        // A bottom sheet leaves a strip of the wallpaper visible. Use
        // spare space after whole rows so the last label clears navigation.
        let d = &design.launcher;
        let width = if win_w >= 1080. {
            win_w.min(d.width.max(d.min_width))
        } else {
            win_w
        };
        let spare = win_h
            - top_inset()
            - d.search_inset_y
            - d.search_height
            - d.grid_header_height
            - d.bottom_padding;
        let pitch = d.tile_size + d.grid_gap;
        let rows = ((spare + d.grid_gap) / pitch).floor().max(1.);
        let gap = (spare + d.grid_gap - rows * pitch).clamp(0., 76.);
        let y = top_inset() + gap;
        return RectF {
            x: ((win_w - width) * 0.5).round(),
            y,
            w: width.max(1.),
            h: (win_h - y).max(1.),
        };
    }
    if tablet_mode() && design.launcher.fullscreen {
        return RectF {
            x: sheet_inset(win_w),
            y: top_inset() + sheet_inset(win_w),
            w: (win_w - 2.0 * sheet_inset(win_w)).max(1.0),
            h: (win_h - top_inset() - 2.0 * sheet_inset(win_w)).max(1.0),
        };
    }
    if smart_dock() {
        let gap = 8.0f32.min(win_w / 8.0).min(win_h / 8.0);
        let bottom = (win_h - bottom_inset() - gap).max(1.0);
        let h = design
            .launcher
            .max_height
            .min(620.0)
            .min((bottom - gap).max(1.0));
        return RectF {
            x: gap,
            y: bottom - h,
            w: (win_w - 2.0 * gap).clamp(1.0, 640.0),
            h,
        };
    }
    let available_w = (win_w - 2.0 * design.launcher.margin_x).max(1.0);
    let top = if tablet_mode() { top_inset() } else { 0.0 };
    // The Android dock has already left the screen. Only the navigation
    // controls occupy the bottom of the floating drawer's work area.
    let bottom = if android_mode() {
        if button_navigation() {
            56.
        } else {
            28.
        }
    } else if tablet_mode() {
        bottom_inset()
    } else {
        0.0
    };
    let area_h = (win_h - top - bottom).max(1.0);
    let d = &design.launcher;
    let margin = if android_mode() {
        let minimum = d.search_inset_y + d.search_height + d.grid_header_height + d.tile_size + 12.;
        d.margin_y.min(((area_h - minimum) / 2.).max(0.))
    } else {
        d.margin_y
    };
    let available_h = (area_h - 2.0 * margin).max(1.0);
    let w = design
        .launcher
        .width
        .min(available_w)
        .max(design.launcher.min_width.min(available_w));
    let h = design
        .launcher
        .max_height
        .min(available_h)
        .max(design.launcher.min_height.min(available_h));
    RectF {
        x: (win_w - w) / 2.0,
        y: (top + (area_h - h) / 2.0 + design.launcher.offset_y)
            .clamp(top, top + (area_h - h).max(0.0)),
        w,
        h,
    }
}

fn drawer_contains(w: f32, h: f32, pos: Point<f64, Logical>) -> bool {
    let mut bounds = launcher_card(w, h);
    if android_mode() && config::design().launcher.fullscreen {
        // Only the two top corners are rounded. The other end runs offscreen.
        bounds.h += sheet_radius();
    }
    bounds.contains_rounded(pos, sheet_radius())
}

pub fn search_rect(win_w: f32, win_h: f32) -> RectF {
    let design = crate::config::design();
    let card = launcher_card(win_w, win_h);
    let available =
        (card.w.min(design.launcher.width) - 2.0 * design.launcher.search_inset_x).max(1.0);
    let width = if android_mode() && card.w >= 540. {
        (card.w - 180.).min(864.)
    } else if tablet_mode() && design.launcher.fullscreen {
        available.min(960.0)
    } else {
        available
    };
    RectF {
        x: card.x + (card.w - width) / 2.0,
        y: card.y + design.launcher.search_inset_y,
        w: width,
        h: design.launcher.search_height,
    }
}

// Smart Dock's compact sheet can use the space up to the field edges.
// On the default 640 px sheet this fits four complete columns.
fn grid_padding(d: &config::Design) -> f32 {
    if smart_dock() {
        d.launcher.grid_padding.min(d.launcher.search_inset_x)
    } else {
        d.launcher.grid_padding
    }
}

pub fn launcher_columns(card_w: f32) -> usize {
    let design = crate::config::design();
    let usable =
        card_w.min(design.launcher.width) - 2.0 * grid_padding(&design) + design.launcher.grid_gap;
    ((usable / (design.launcher.tile_size + design.launcher.grid_gap)).floor() as usize)
        .max(1)
        .min(design.launcher.max_columns)
}

pub fn launcher_grid_origin(win_w: f32, win_h: f32) -> (f32, f32, f32) {
    let d = config::design();
    let card = launcher_card(win_w, win_h);
    let cols = launcher_columns(card.w);
    let pitch = if tablet_mode() && d.launcher.fullscreen {
        (card.w.min(d.launcher.width) - 2.0 * d.launcher.grid_padding).max(1.0) / cols as f32
    } else {
        d.launcher.tile_size + d.launcher.grid_gap
    };
    let width = cols as f32 * pitch;
    (
        card.x + (card.w - width) / 2.0 + (pitch - d.launcher.tile_size) / 2.0,
        search_rect(win_w, win_h).bottom() + d.launcher.grid_header_height,
        pitch,
    )
}
pub fn launcher_tile_pos(origin: (f32, f32, f32), slot: usize, cols: usize) -> (f32, f32) {
    let d = config::design();
    (
        origin.0 + (slot % cols) as f32 * origin.2,
        origin.1 + (slot / cols) as f32 * (d.launcher.tile_size + d.launcher.grid_gap),
    )
}

/// Only results scroll. Search and scope controls stay fixed.
pub fn launcher_viewport(w: f32, h: f32) -> RectF {
    let design = crate::config::design();
    let card = launcher_card(w, h);
    let (_, y, _) = launcher_grid_origin(w, h);
    let bottom_padding = if android_mode() && !design.launcher.fullscreen {
        // Fullscreen padding includes system navigation, already reserved
        // outside a compact drawer. Keep at least one tile visible when possible.
        design
            .launcher
            .bottom_padding
            .min((card.bottom() - y - design.launcher.tile_size).max(0.))
    } else {
        design.launcher.bottom_padding
    };
    RectF {
        x: card.x + (card.w - card.w.min(design.launcher.width)) / 2.0 + grid_padding(&design),
        y,
        w: (card.w.min(design.launcher.width) - 2.0 * grid_padding(&design)).max(1.0),
        h: (card.bottom() - bottom_padding - y).max(1.0),
    }
}
/// One model for painting, clipping, launching, paging and picking.
#[derive(Clone, Copy)]
pub struct ResultLayout {
    pub viewport: RectF,
    pub columns: usize,
    origin: (f32, f32, f32),
    pub grid: bool,
    pub pitch: f32,
    size: (f32, f32),
    pub(in crate::shell) row_radii: (f32, f32),
}

impl ResultLayout {
    fn new(w: f32, h: f32, grid: bool) -> Self {
        let d = &config::design().launcher;
        let mut viewport = launcher_viewport(w, h);
        let mut origin = launcher_grid_origin(w, h);
        let (columns, pitch, size) = if grid {
            (
                launcher_columns(launcher_card(w, h).w),
                d.tile_size + d.grid_gap,
                (d.tile_size, d.tile_size),
            )
        } else {
            let field = search_rect(w, h);
            viewport.w = field.w.min(960.);
            viewport.x = field.x + (field.w - viewport.w) * 0.5;
            origin.0 = viewport.x;
            (1, 72., (viewport.w, 68.))
        };
        Self {
            viewport,
            columns,
            origin,
            grid,
            pitch,
            size,
            row_radii: (20., 20.),
        }
    }

    /// Keep ranking intact. Only contiguous destinations of the same kind
    /// form a connected list. Clipping and scrolling never split a group.
    pub(in crate::shell) fn for_result(mut self, items: &[SearchItem], slot: usize) -> Self {
        if !self.grid && android_mode() {
            let kind = std::mem::discriminant(&items[slot]);
            let corner = |neighbor: Option<&SearchItem>| {
                if neighbor.is_some_and(|item| std::mem::discriminant(item) == kind) {
                    6.
                } else {
                    material::CARD_RADIUS
                }
            };
            self.row_radii = (
                corner(slot.checked_sub(1).map(|i| &items[i])),
                corner(items.get(slot + 1)),
            );
        }
        self
    }

    pub(in crate::shell) fn row_path(self) -> Path {
        let (w, h) = self.size;
        let (a, b) = self.row_radii;
        if a == b {
            return round_rect_path(0., 0., w, h, a);
        }
        let (a, b) = (a.min(w.min(h) * 0.5), b.min(w.min(h) * 0.5));
        let (ta, tb) = (a * 0.447_715_2, b * 0.447_715_2);
        let mut path = PathBuilder::new();
        path.move_to(a, 0.);
        path.line_to(w - a, 0.);
        path.cubic_to(w - ta, 0., w, ta, w, a);
        path.line_to(w, h - b);
        path.cubic_to(w, h - tb, w - tb, h, w - b, h);
        path.line_to(b, h);
        path.cubic_to(tb, h, 0., h - tb, 0., h - b);
        path.line_to(0., a);
        path.cubic_to(0., ta, ta, 0., a, 0.);
        path.close();
        path.finish().unwrap()
    }

    pub fn rect(self, slot: usize, scroll: f32) -> RectF {
        let (x, y) = if self.grid {
            launcher_tile_pos(self.origin, slot, self.columns)
        } else {
            (self.origin.0, self.origin.1 + slot as f32 * self.pitch)
        };
        RectF {
            x,
            y: y - scroll,
            w: self.size.0,
            h: self.size.1,
        }
    }

    pub fn icon(self, rect: RectF) -> RectF {
        if self.grid {
            return app_icon_rect(rect);
        }
        RectF {
            x: rect.x + 14.,
            y: rect.y + 12.,
            w: 44.,
            h: 44.,
        }
    }

    pub fn scroll_max(self, count: usize) -> f32 {
        if count == 0 {
            return 0.;
        }
        ((count.div_ceil(self.columns) - 1) as f32 * self.pitch + self.size.1 - self.viewport.h)
            .max(0.)
    }

    pub fn first_visible(self, scroll: f32, count: usize) -> usize {
        let row = (scroll / self.pitch).round() as usize;
        (row * self.columns).min(count.saturating_sub(1))
    }

    pub fn visible(self, scroll: f32, count: usize) -> std::ops::Range<usize> {
        let start = (scroll / self.pitch).floor() as usize * self.columns;
        let end = ((scroll + self.viewport.h) / self.pitch).ceil() as usize * self.columns;
        start.min(count)..end.min(count)
    }

    pub(in crate::shell) fn row_reveal(self, tile: RectF, progress: f32) -> f32 {
        let row = ((tile.y - self.viewport.y) / self.viewport.h.max(1.)).clamp(0., 1.);
        let start = 0.09 + 0.54 * row;
        crate::motion::smooth_opacity((progress - start) / (0.82 + 0.18 * row - start))
    }

    // The revealed part shrinks towards its bottom centre, including
    // partially visible rows during a simultaneous scroll and drawer pull.
    pub(in crate::shell) fn row_shrink(self, reveal: f32) -> f32 {
        (1. - reveal) * if self.grid { 0.24 } else { 0.05 }
    }

    fn hit(
        self,
        w: f32,
        h: f32,
        count: usize,
        scroll: f32,
        pos: Point<f64, Logical>,
    ) -> LauncherHit {
        if !drawer_contains(w, h, pos) {
            return LauncherHit::Scrim;
        }
        let field = search_rect(w, h);
        if field.contains_rounded(pos, if android_mode() { field.h / 2. } else { 0. }) {
            return LauncherHit::Input;
        }
        if self.viewport.contains(pos) {
            for i in self.visible(scroll, count) {
                if self.rect(i, scroll).contains(pos) {
                    return LauncherHit::Tile(i);
                }
            }
        }
        LauncherHit::Inside
    }
}

impl Shell {
    pub fn grid_visible(&self) -> bool {
        self.scope() == Scope::Apps && self.launcher_query.trim().is_empty()
    }

    pub fn result_layout(&self, w: f32, h: f32) -> ResultLayout {
        ResultLayout::new(w, h, self.grid_visible())
    }

    pub fn clear_rect(&self, w: f32, h: f32) -> Option<RectF> {
        let field = search_rect(w, h);
        if self.launcher_query.is_empty() || field.w < 112. {
            return None;
        }
        let size = field.h.min(48.);
        Some(RectF {
            x: field.right() - size - 8.,
            y: field.y + (field.h - size) / 2.,
            w: size,
            h: size,
        })
    }

    pub fn scope_rects(&self, w: f32, h: f32) -> impl Iterator<Item = (Scope, RectF)> {
        let field = search_rect(w, h);
        let d = &config::design().launcher;
        let scopes = self.scopes();
        let n = scopes.len() as f32;
        let span = if android_mode() {
            field.w.min(650.)
        } else {
            field.w.min(600.)
        };
        let gap = if android_mode() || span < 420. {
            4.
        } else {
            8.
        };
        let width = ((span - (n - 1.) * gap) / n).max(1.);
        let height = if android_mode() {
            (d.grid_header_height - 8.).clamp(0., 46.)
        } else {
            (d.grid_header_height - 8.).clamp(0., 40.)
        };
        let left = field.x + (field.w - span) / 2.;
        let y = field.bottom() + (d.grid_header_height - height) / 2.;
        scopes
            .iter()
            .copied()
            .enumerate()
            .map(move |(i, scope)| {
                (
                    scope,
                    RectF {
                        x: left + i as f32 * (width + gap),
                        y,
                        w: width,
                        h: height,
                    },
                )
            })
            .filter(|(_, r)| r.h >= 24.)
    }

    pub fn launcher_hit(&self, w: f32, h: f32, pos: Point<f64, Logical>) -> LauncherHit {
        if android_mode() {
            if !drawer_contains(w, h, pos) {
                return LauncherHit::Scrim;
            }
            if let Some((hit, _)) =
                android::drawer_buttons(w, h).find(|(_, r)| r.contains_rounded(pos, r.h / 2.))
            {
                return hit;
            }
            if self.alphabet_rect(w, h).is_some_and(|r| r.contains(pos)) {
                if self.launcher_open
                    && config::design().launcher.fullscreen
                    && Self::alphabet_opacity(self.launcher_progress()) < 0.15
                {
                    return LauncherHit::Inside;
                }
                return LauncherHit::Alphabet;
            }
        }
        if self.clear_rect(w, h).is_some_and(|rect| {
            rect.contains_rounded(pos, if android_mode() { rect.h / 2. } else { 0. })
        }) {
            return LauncherHit::Clear;
        }
        for (index, (scope, r)) in self.scope_rects(w, h).enumerate() {
            if !r.contains(pos) {
                continue;
            }
            // Keep the nominal target throughout a press, but leave the
            // cut-away space at each end of the connected group inert.
            let outer = r.w >= r.h
                && if (pos.x as f32) < r.x + r.w / 2. {
                    index == 0
                } else {
                    index + 1 == self.scopes().len()
                };
            let radius = if self.scope() == scope || outer {
                r.h / 2.
            } else {
                8.
            };
            if !android_mode() || r.contains_rounded(pos, radius) {
                return LauncherHit::Scope(scope);
            }
        }
        let layout = self.result_layout(w, h);
        let hit = layout.hit(
            w,
            h,
            self.search_results().len(),
            self.launcher_scroll(),
            pos,
        );
        if let LauncherHit::Tile(slot) = hit {
            let tile = layout.rect(slot, self.launcher_scroll());
            if android_mode() && !layout.grid {
                let (top, bottom) = layout.for_result(&self.search_results(), slot).row_radii;
                if !tile.contains_rounded(
                    pos,
                    if (pos.y as f32) < tile.y + tile.h / 2. {
                        top
                    } else {
                        bottom
                    },
                ) {
                    return LauncherHit::Inside;
                }
            }
            if android_mode() && self.launcher_open && self.launcher_progress() < 1. {
                let reveal = layout.row_reveal(tile, self.launcher_progress());
                let shrink = layout.row_shrink(reveal);
                let x = tile.x.max(layout.viewport.x);
                let y = tile.y.max(layout.viewport.y);
                let width = tile.right().min(layout.viewport.right()) - x;
                let height = tile.bottom().min(layout.viewport.bottom()) - y;
                let visible = RectF {
                    x: x + width * shrink / 2.,
                    y: y + height * shrink,
                    w: width * (1. - shrink),
                    h: height * (1. - shrink),
                };
                if reveal < 0.15 || !visible.contains(pos) {
                    return LauncherHit::Inside;
                }
            }
        }
        hit
    }
}

#[cfg(test)]
pub fn launcher_scroll_max(w: f32, h: f32, count: usize) -> f32 {
    ResultLayout::new(w, h, true).scroll_max(count)
}
#[cfg(test)]
pub fn launcher_hit(
    w: f32,
    h: f32,
    count: usize,
    scroll: f32,
    pos: Point<f64, Logical>,
) -> LauncherHit {
    ResultLayout::new(w, h, true).hit(w, h, count, scroll, pos)
}

/// The same medallion bounds used to draw tiles and start window entrances.
pub fn app_icon_rect(tile: RectF) -> RectF {
    let app = &crate::config::design().apps;
    let size = 2.0 * app.medallion_radius;
    RectF {
        x: tile.x + (tile.w - size) / 2.0,
        y: tile.y + app.icon_center_y - app.medallion_radius,
        w: size,
        h: size,
    }
}
