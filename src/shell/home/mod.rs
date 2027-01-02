//! Home screen shortcuts, paged layout and independent persistent choices.
use super::*;
mod board;
mod cards;
mod dial;
mod layout;
mod model;
mod pager;
mod paint;
mod player;
mod widgets;
mod workspace;
pub use layout::{home_layout, HomeHit};

pub struct Home {
    pub timer: FocusTimer,
    board: board::Board,
    drop_cache: LayerCache,
    page_dot: LayerCache,
    pager: pager::Pager,
    glance: LayerCache,
    search: LayerCache,
    timer_cache: LayerCache,
    music_cache: LayerCache,
    music_entry: Spring,
    workspace: config::Workspace,
    date_width: f32,
    last_size: (f32, f32),
    pub apps: Vec<AppEntry>,
    page: usize,
    position: Spring,
    reveal: Spring,
    cache: LayerCache,
    pub drop_hint: Option<usize>,
    pub remove_target: bool,
    icon_motion: HashMap<String, (Spring, Spring)>,
    released: Option<String>,
    pub pressed: Option<HomeHit>,
}
impl Home {
    // A small percentage of a Full HD page can exceed the width of an icon.
    fn page_spring() -> Spring {
        let motion = &config::design().motion;
        Spring::at(
            0.,
            motion.spatial_stiffness,
            motion.spatial_damping.max(0.9),
        )
    }
    pub(super) fn caption_width(&self) -> f32 {
        let l = home_layout(self.last_size.0, self.last_size.1);
        let side = config::design().launcher.tile_size;
        // Longer localized names may use the gap between columns, never a neighbour’s cell.
        (l.grid.w / l.columns as f32 - 12.)
            .min(184.)
            .max(side)
            .floor()
    }
    pub(super) fn last_height(&self) -> f32 {
        self.last_size.1
    }
    pub(super) fn new() -> Self {
        Self {
            timer: FocusTimer::default(),
            board: board::Board::default(),
            drop_cache: LayerCache::default(),
            page_dot: LayerCache::default(),
            pager: Default::default(),
            glance: LayerCache::default(),
            search: LayerCache::default(),
            timer_cache: LayerCache::default(),
            music_cache: LayerCache::default(),
            music_entry: Spring::spatial(1.).scaled(config::design().motion.widget_speed),
            workspace: config::Workspace::default(),
            date_width: 0.0,
            last_size: (1920.0, 1080.0),
            apps: vec![],
            page: 0,
            position: Self::page_spring(),
            reveal: Spring::spatial(1.0).scaled(config::design().motion.widget_speed),
            cache: LayerCache::default(),
            drop_hint: None,
            remove_target: false,
            icon_motion: HashMap::new(),
            released: None,
            pressed: None,
        }
    }
    pub(super) fn tick(&mut self, dt: f32) -> bool {
        let mut active = self.pager.visibility.step(dt)
            | self.board.tick(dt)
            | self.position.step(dt)
            | self.reveal.step(dt)
            | self.music_entry.step(dt);
        for (x, y) in self.icon_motion.values_mut() {
            active |= x.step(dt) | y.step(dt);
        }
        self.icon_motion
            .retain(|_, (x, y)| !x.settled() || !y.settled());
        if self.icon_motion.is_empty() {
            self.released = None;
        }
        active
    }
    pub(super) fn retune(&mut self, spatial: Spring, speed: f32) {
        self.music_entry.retune(spatial.scaled(speed));
        self.reveal.retune(spatial.scaled(speed));
        self.position.retune(Self::page_spring());
        self.pager.visibility.retune(Spring::effects(0.));
        for (x, y) in self.icon_motion.values_mut() {
            x.retune(spatial);
            y.retune(spatial);
        }
    }
    pub(super) fn snap(&mut self) {
        self.board.finish();
        self.pager.visibility.finish();
        self.position.finish();
        self.music_entry.finish();
        self.reveal.finish();
        self.icon_motion.clear();
        self.released = None;
    }
}
