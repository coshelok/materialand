//! Full-output workspace geometry with every cell available for shortcuts.
use super::workspace::Cell;
use super::*;

/// Margins constrain resting cells. During a swipe the moving page travels
/// through those margins, all the way to the physical edge of the display.
pub(super) fn page_view(area: RectF) -> RectF {
    if android_mode() {
        RectF {
            x: 0.,
            w: area.w + 2. * area.x,
            ..area
        }
    } else {
        area
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeHit {
    App(usize),
    Previous,
    Next,
    Search,
    Calendar,
    Focus(FocusAction),
    Player(crate::system::media::Command, u64),
}
impl HomeHit {
    pub(crate) fn widget_key(self) -> Option<PressKey> {
        match self {
            Self::Search if android_mode() => Some(PressKey::Search),
            Self::Focus(_) => Some(PressKey::Timer),
            Self::Player(..) => Some(PressKey::Player),
            _ => None,
        }
    }
}
#[derive(Clone, Copy)]
pub struct HomeLayout {
    pub area: RectF,
    pub grid: RectF,
    pub columns: usize,
    pub rows: usize,
    pub per_page: usize,
    pub previous: RectF,
    pub next: RectF,
    pub search: RectF,
    pub glance: RectF,
}
pub fn home_layout(w: f32, h: f32) -> HomeLayout {
    let d = config::design();
    let margin = d
        .home
        .margin_x
        .min(w / 8.0)
        .max((w - d.home.max_width) / 2.0);
    let top = top_inset() + d.home.top_gap;
    let shelf = tablet_home_shelf(w, h);
    let bottom = (if shelf {
        h - d.dock.margin
    } else {
        h - bottom_inset() - d.home.bottom_gap
    })
    .max(top + 1.0);
    let area = RectF {
        x: margin,
        y: top,
        w: (w - 2.0 * margin).max(1.0),
        h: (bottom - top).max(1.0),
    };
    let footer = if !d.home.show_search {
        d.home.nav_height + 12.
    } else if shelf && android_mode() {
        d.dock.height + d.home.nav_height + 22.
    } else if smart_dock() {
        d.home.nav_height + 2.0 * d.home.page_dot_gap
    } else {
        d.home.footer_height
    }
    .min(area.h / 3.0);
    let glance_height: f32 = if android_mode() {
        if h < 510. {
            0.
        } else if !(d.home.show_clock || d.home.show_date) {
            super::cards::standalone_height(&d, area.w, area.h - footer - d.launcher.tile_size)
        } else {
            (area.h * 0.29)
                .min(268.)
                .min((area.h - footer - 128.).max(0.))
        }
    } else if (tablet_mode() || smart_dock())
        && h >= 540.0
        && (d.home.show_clock || d.home.show_date)
    {
        if w >= 900.0 && h >= 650.0 {
            // Leave three usable shortcut rows below the widget region at Full HD.
            (area.h * 0.30).min(288.0)
        } else {
            76.0
        }
    } else {
        0.0
    };
    let glance = RectF {
        w: area.w,
        h: (glance_height - 20.0).max(0.0),
        ..area
    };
    let grid = RectF {
        y: area.y + glance_height,
        h: (area.h - footer - glance_height).max(1.0),
        ..area
    };
    let columns = ((grid.w / d.home.cell_width.max(d.launcher.tile_size)).floor() as usize)
        .clamp(1, d.home.max_columns);
    let rows = ((grid.h / d.home.cell_height.max(d.launcher.tile_size)).floor() as usize)
        .clamp(1, d.home.max_rows);
    let search_height = if !d.home.show_search {
        0.
    } else if android_mode() {
        d.home
            .search_height
            .min((footer - d.home.nav_height).max(0.))
    } else {
        d.home.search_height.min(footer)
    };
    let row_height = if shelf && android_mode() {
        d.dock.height
    } else {
        search_height
    };
    let nav_y = grid.bottom() + (footer - row_height - d.home.nav_height).max(0.0) / 2.0;
    let search = if !d.home.show_search {
        RectF {
            x: 0.,
            y: 0.,
            w: 0.,
            h: 0.,
        }
    } else if shelf {
        let (left, width, _) = home_shelf_metrics(w);
        RectF {
            x: left,
            y: h - d.dock.margin - (d.dock.height + d.home.search_height) / 2.0,
            w: width,
            h: d.home.search_height,
        }
    } else {
        RectF {
            x: (w - area.w.min(d.home.search_width)) / 2.0,
            y: area.bottom() - search_height,
            w: area.w.min(d.home.search_width),
            h: search_height,
        }
    };
    HomeLayout {
        area,
        glance,
        grid,
        columns,
        rows,
        per_page: columns * rows,
        previous: RectF {
            x: w / 2.0 - d.home.nav_offset,
            y: nav_y,
            w: d.home.nav_width,
            h: d.home.nav_height,
        },
        next: RectF {
            x: w / 2.0 + d.home.nav_offset - d.home.nav_width,
            y: nav_y,
            w: d.home.nav_width,
            h: d.home.nav_height,
        },
        search,
    }
}
impl HomeLayout {
    pub fn remove_button(self) -> Option<RectF> {
        if self.area.h < 100. {
            return None;
        }
        let width = self.area.w.min(254.);
        Some(RectF {
            x: self.area.x + (self.area.w - width) / 2.,
            y: self.area.y + 6.,
            w: width,
            h: 56.,
        })
    }
    pub(super) fn clock_visible(self) -> bool {
        config::design().home.show_clock
            && (self.glance.h > 200.0
                || (android_mode() && self.glance.h >= 42.)
                || (smart_dock() && self.glance.h >= 110.0))
    }

    pub(super) fn clock_offset(self) -> f32 {
        if android_mode() && config::design().home.clock_side == "right" {
            (self.glance.w - 600.).max(0.)
        } else {
            0.
        }
    }

    pub(super) fn clock_geometry(self) -> (f32, f32, f32) {
        if android_mode() {
            let r = (self.glance.h * 0.43).min(110.).min(self.area.w * 0.25);
            return (self.clock_offset() + r + 10., self.glance.h / 2., r);
        }
        (
            self.area.w * 0.76,
            self.glance.h / 2.0,
            (self.glance.h * 0.43).min(168.0),
        )
    }
    pub(super) fn face_radius(radius: f32, angle: f32) -> f32 {
        radius * (0.965 + 0.035 * (12.0 * angle).cos())
    }
    fn calendar_hit(self, point: Point<f64, Logical>, date_width: f32) -> bool {
        if self.glance.h <= 0.0 {
            return false;
        }
        let x = point.x as f32 - self.area.x;
        let y = point.y as f32 - self.area.y;
        if android_mode() {
            if config::design().android.clock == "analog" && self.clock_visible() {
                let (cx, cy, r) = self.clock_geometry();
                return (x - cx).hypot(y - cy) <= r
                    || ((cx + r + 8. ..cx + r + 32. + date_width).contains(&x)
                        && (y - cy).abs() <= 25.);
            }
            return date_width > 0.
                && (0. ..date_width + 24.).contains(&(x - self.clock_offset()))
                && (0. ..self.glance.h).contains(&y);
        }
        if config::design().home.show_date
            && (12.0..12.0 + date_width).contains(&x)
            && (28.0..60.0).contains(&y)
        {
            return true;
        }
        let (cx, cy, r) = self.clock_geometry();
        let (dx, dy) = (x - cx, y - cy);
        self.clock_visible() && dx.hypot(dy) <= Self::face_radius(r, dy.atan2(dx))
    }

    pub(crate) fn page_pitch(self, gap: f32) -> f32 {
        page_view(self.area).w + gap
    }
    pub(super) fn tile(&self, cell: Cell, position: f32, offset: f32) -> RectF {
        let d = config::design();
        let cw = self.grid.w / self.columns as f32;
        let ch = self.grid.h / self.rows as f32;
        RectF {
            x: self.grid.x
                + cell.column as f32 * cw
                + (cw - d.launcher.tile_size) / 2.0
                + (cell.page as f32 - position) * self.page_pitch(d.home.page_gap),
            y: self.grid.y + cell.row as f32 * ch + (ch - d.launcher.tile_size) / 2.0 + offset,
            w: d.launcher.tile_size,
            h: d.launcher.tile_size,
        }
    }
}
impl Shell {
    pub(super) fn first_page_offset(&self, l: HomeLayout) -> f32 {
        if android_mode() {
            -self.home_page_position() * l.page_pitch(config::design().home.page_gap)
        } else {
            0.
        }
    }
    pub fn home_pages(&self, w: f32, h: f32) -> usize {
        self.home
            .cells(home_layout(w, h))
            .values()
            .map(|c| c.page + 1)
            .chain(
                self.home
                    .board
                    .slots()
                    .unwrap_or_default()
                    .iter()
                    .map(|s| s.page + 1),
            )
            .max()
            .unwrap_or(1)
    }
    pub fn home_tile_rect(&self, w: f32, h: f32, index: usize) -> RectF {
        let layout = home_layout(w, h);
        let cells = self.home.cells(layout);
        self.home_tile_in(layout, &cells, index)
    }
    pub(super) fn home_tile_in(
        &self,
        layout: HomeLayout,
        cells: &HashMap<String, Cell>,
        index: usize,
    ) -> RectF {
        let id = self
            .home
            .apps
            .get(index)
            .map(AppEntry::identity)
            .unwrap_or_default();
        let cell = cells
            .get(&id)
            .copied()
            .unwrap_or_else(|| layout.cell_at_slot(index));
        let mut rect = layout.tile(cell, self.home.position.value(), self.home_offset());
        if let Some((x, y)) = self.home.icon_motion.get(&id) {
            rect.x += x.value();
            rect.y += y.value();
        }
        rect
    }
    /// Paint back to front and hit-test in reverse. The pointer overlay
    /// already owns the dragged icon, so neither pass includes its old cell.
    pub(super) fn home_icon_order(&self) -> impl DoubleEndedIterator<Item = usize> {
        let find = |id: &String| self.home.apps.iter().position(|app| app.identity() == *id);
        let hidden = self.dragged_identity.as_ref().and_then(find);
        let front = self
            .home
            .released
            .as_ref()
            .and_then(find)
            .filter(|i| Some(*i) != hidden);
        (0..self.home.apps.len())
            .filter(move |i| Some(*i) != hidden && Some(*i) != front)
            .chain(front)
    }
    pub fn home_hit(&self, w: f32, h: f32, point: Point<f64, Logical>) -> Option<HomeHit> {
        if tablet_mode() && !self.home_active {
            return None;
        }
        let layout = home_layout(w, h);
        if let Some(hit) = self.widget_hit(layout, point) {
            return Some(hit);
        }
        if !self.manual_widgets()
            && !self.home.remove_target
            && layout.calendar_hit(
                (point.x - f64::from(self.first_page_offset(layout)), point.y).into(),
                self.home.date_width,
            )
        {
            return Some(HomeHit::Calendar);
        }
        if !smart_dock()
            && layout.search.h > 0.
            && self
                .home_search_rect(w, h)
                .contains_rounded(point, layout.search.h / 2.)
        {
            return Some(HomeHit::Search);
        }
        if page_view(layout.grid).contains(point) {
            let cells = self.home.cells(layout);
            return self
                .home_icon_order()
                .rev()
                .find(|i| {
                    let mut tile = self.home_tile_in(layout, &cells, *i);
                    let d = config::design();
                    if android_mode()
                        && d.home.show_labels
                        && point.y as f32 >= tile.y + d.apps.label_y
                    {
                        let width = self.home.caption_width();
                        tile.x -= (width - tile.w) / 2.;
                        tile.w = width;
                    }
                    tile.contains(point)
                })
                .map(HomeHit::App);
        }
        if self.home_pages(w, h) > 1 || self.dragged_identity.is_some() {
            if layout.previous.contains(point) {
                return Some(HomeHit::Previous);
            }
            if layout.next.contains(point) {
                return Some(HomeHit::Next);
            }
        }
        None
    }
}
