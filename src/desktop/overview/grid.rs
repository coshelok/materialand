//! Large-screen Recents. Fill a row before starting the next one, keeping
//! two or four apps equally useful instead of reserving unused columns.
use super::{card_motion::row_spring, *};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cells {
    pub columns: usize,
    pub rows: usize,
}

impl Cells {
    /// Keep a partial final page aligned to the trailing edge. A seventh
    /// task in a 3 × 2 layout moves the viewport by one column, leaving
    /// four earlier tasks within reach.
    pub fn last_page(n: usize) -> f32 {
        let d = &config::design().overview;
        let capacity = d.grid_columns * d.grid_rows;
        let tail = n % capacity;
        let used = (n / capacity) as f32 + tail.min(d.grid_columns) as f32 / d.grid_columns as f32;
        (used - 1.).max(0.)
    }

    pub fn for_tasks(n: usize) -> Self {
        let d = &config::design().overview;
        let columns = n
            .div_ceil(d.grid_rows)
            .max(2.min(n))
            .clamp(1, d.grid_columns);
        Self {
            columns,
            rows: n.div_ceil(columns).clamp(1, d.grid_rows),
        }
    }

    pub fn cell(self, slot: usize) -> (f32, f32) {
        let page = slot / (self.columns * self.rows);
        (
            (page * self.columns + slot % self.columns) as f32,
            (slot / self.columns % self.rows) as f32,
        )
    }
}

/// Interpolate the dimensions as well as each cell's position. Removing
/// the last card of a row should not instantly enlarge all surviving apps.
pub(super) struct Dimensions {
    columns: Spring,
    rows: Spring,
}

impl Default for Dimensions {
    fn default() -> Self {
        Self {
            columns: row_spring(1.),
            rows: row_spring(1.),
        }
    }
}

impl Dimensions {
    pub fn retune(&mut self, spring: Spring) {
        self.columns.retune(spring);
        self.rows.retune(spring);
    }

    pub fn retarget(&mut self, cells: Cells, snap: bool) {
        self.columns.set_target(cells.columns as f32);
        self.rows.set_target(cells.rows as f32);
        if snap {
            self.columns.finish();
            self.rows.finish();
        }
    }

    pub fn tick(&mut self, dt: f32, snap: bool) -> bool {
        if snap {
            self.columns.finish();
            self.rows.finish();
        }
        self.columns.step(dt) | self.rows.step(dt)
    }

    pub fn layout(&self, w: f32, h: f32) -> Option<TaskGrid> {
        TaskGrid::new(
            w,
            h,
            self.columns.value().max(1.),
            self.rows.value().max(1.),
        )
    }

    pub fn columns(&self) -> usize {
        self.columns.target() as usize
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TaskGrid {
    first: RectF,
    gap: f32,
    columns: f32,
}

impl TaskGrid {
    pub(crate) fn new(w: f32, h: f32, columns: f32, rows: f32) -> Option<Self> {
        let d = &config::design().overview;
        if !shell::android_mode() || w < d.grid_threshold {
            return None;
        }
        let layout = Carousel::new(w, h);
        let top = shell::top_inset() + 84.;
        let space = layout.actions.y - top;
        let gap = d.gap.min(w * 0.04);
        let margin = d.margin.min(w * 0.12);
        // Decide whether to use the grid once for the output, independently
        // of a spring overshoot or the changing number of open apps.
        if space + gap < d.grid_rows as f32 * (136. + gap)
            || w - 2. * margin + gap < d.grid_columns as f32 * (175. + gap)
        {
            return None;
        }
        let height = ((space + gap) / rows - gap).min(d.card_height);
        let width = ((w - 2. * margin + gap) / columns - gap)
            .min(height * 2.05)
            .min(d.card_width);
        let height = height.min(width * d.card_height / d.card_width);
        let first = RectF {
            x: ((w + gap - columns * (width + gap)) / 2.).round(),
            y: (top + (space + gap - rows * (height + gap)) / 2.).round(),
            w: width.round().max(1.),
            h: height.round().max(1.),
        };
        Some(Self {
            first,
            gap,
            columns,
        })
    }

    pub fn pitch(self) -> f32 {
        self.columns * (self.first.w + self.gap)
    }

    pub fn size(self) -> (f32, f32) {
        (self.first.w, self.first.h)
    }

    pub fn card(self, cell: (f32, f32), page: f32, offset: f32) -> RectF {
        RectF {
            x: self.first.x + cell.0 * (self.first.w + self.gap) - page * self.pitch(),
            y: self.first.y + cell.1 * (self.first.h + self.gap) + offset,
            ..self.first
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_task_grid_balances_rows_preserves_margins_and_pages() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        assert_eq!(Cells::last_page(6), 0.);
        assert!((Cells::last_page(7) - 1. / 3.).abs() < 0.001);
        assert_eq!(Cells::last_page(9), 1.);
        assert_eq!(Cells::last_page(12), 1.);
        let mut dims = Dimensions::default();
        for (n, columns, rows) in [
            (1, 1, 1),
            (2, 2, 1),
            (3, 2, 2),
            (4, 2, 2),
            (5, 3, 2),
            (7, 3, 2),
        ] {
            let cells = Cells::for_tasks(n);
            assert_eq!(cells, Cells { columns, rows });
            dims.retarget(cells, true);
            let grid = dims.layout(w, h).unwrap();
            let controls = Carousel::new(w, h).for_grid();
            let first = grid.card(cells.cell(0), 0., 0.);
            let mut last = None;
            for i in 0..n {
                let r = grid.card(cells.cell(i), (i / (columns * rows)) as f32, 0.);
                assert!(r.x >= 0. && r.right() <= w && r.y >= controls.identity.bottom());
                assert!(r.bottom() <= controls.actions.y + 1.);
                assert_eq!((r.w, r.h), (first.w, first.h));
                assert!(Carousel::badge(r).is_some());
                if i == rows * columns {
                    assert_eq!(r, first);
                } else if let Some(prev) = last {
                    let prev: RectF = prev;
                    assert!(r.x > prev.right() || r.y > prev.bottom());
                }
                last = Some(r);
            }
        }
        assert!(dims.layout(650., 900.).is_none());
        assert!(dims.layout(1920., 430.).is_none());
    }

    #[test]
    fn android_grid_reflow_keeps_the_first_frame_and_can_reverse() {
        if !config::android_test() {
            return;
        }
        let mut dims = Dimensions::default();
        let size = |d: &Dimensions| d.layout(1920., 1080.).unwrap().size();
        dims.retarget(Cells::for_tasks(3), true);
        let old = size(&dims);
        dims.retarget(Cells::for_tasks(2), false);
        assert_eq!(size(&dims), old);
        assert!(dims.tick(0.055, false));
        let moving = size(&dims);
        assert!(moving.0 > old.0 && moving.1 > old.1);
        dims.retarget(Cells::for_tasks(3), false);
        assert_eq!(size(&dims), moving);
        dims.tick(0., true);
        assert_eq!(size(&dims), old);
    }
}
