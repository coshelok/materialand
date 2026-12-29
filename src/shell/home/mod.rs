//! Home screen shortcuts, paged layout and independent persistent choices.
use super::*;
mod cards;
mod dial;
mod layout;
mod model;
mod paint;
mod player;
mod widgets;
mod workspace;
pub use layout::{home_layout, HomeHit};

pub struct Home {
    pub timer: FocusTimer,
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
    pub pressed: Option<HomeHit>,
}
impl Home {
    pub(super) fn last_height(&self) -> f32 {
        self.last_size.1
    }
    pub(super) fn new() -> Self {
        Self {
            timer: FocusTimer::default(),
            timer_cache: LayerCache::default(),
            music_cache: LayerCache::default(),
            music_entry: Spring::spatial(1.),
            workspace: config::Workspace::default(),
            date_width: 0.0,
            last_size: (1920.0, 1080.0),
            apps: vec![],
            page: 0,
            position: Spring::spatial(0.0),
            reveal: Spring::spatial(1.0),
            cache: LayerCache::default(),
            drop_hint: None,
            remove_target: false,
            icon_motion: HashMap::new(),
            pressed: None,
        }
    }
    pub(super) fn tick(&mut self, dt: f32) -> bool {
        let mut active = self.position.step(dt) | self.reveal.step(dt) | self.music_entry.step(dt);
        for (x, y) in self.icon_motion.values_mut() {
            active |= x.step(dt) | y.step(dt);
        }
        self.icon_motion
            .retain(|_, (x, y)| !x.settled() || !y.settled());
        active
    }
    pub(super) fn snap(&mut self) {
        self.position.finish();
        self.music_entry.finish();
        self.reveal.finish();
        self.icon_motion.clear();
    }
}
