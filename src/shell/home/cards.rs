//! Independent, pressable Home layers. A timer tick never invalidates the app grid.
use super::{dial, layout::HomeLayout, player, *};

#[derive(Default)]
struct Cards {
    timer: Option<RectF>,
    player: Option<RectF>,
}
impl Cards {
    fn new(l: HomeLayout) -> Self {
        let d = config::design();
        if d.navigation.mode != "android" || l.glance.h < 200. {
            return Self::default();
        }
        // Never displace a shortcut or overlap the analog clock and its long date.
        let mut right = l.glance.right();
        let mut take = |enabled: bool, width: f32| {
            if !enabled || right - width < l.glance.x + 632. {
                return None;
            }
            let rect = RectF {
                x: right - width,
                y: (l.glance.y + (l.glance.h - 200.) / 2.).round(),
                w: width,
                h: 200.,
            };
            right = rect.x - 20.;
            Some(rect)
        };
        Self {
            timer: take(d.android.show_timer, dial::WIDTH),
            player: take(d.android.show_player, 360.),
        }
    }
}

impl Home {
    pub(in crate::shell) fn player_changed(&mut self, present: bool, instant: bool) {
        if !present {
            self.music_cache.clear();
        } else if self.music_cache.as_ref().is_none() {
            self.music_entry.snap(if instant { 1. } else { 0. });
            self.music_entry.set_target(1.);
        }
    }
}

impl Shell {
    pub(crate) fn home_player_visible(&self, w: f32, h: f32) -> bool {
        self.home_active
            && !self.launcher_open
            && !self.quick_settings_open
            && Cards::new(home_layout(w, h)).player.is_some()
    }

    pub(crate) fn home_timer_visible(&self, w: f32, h: f32) -> bool {
        self.home_active
            && !self.launcher_open
            && !self.quick_settings_open
            && Cards::new(home_layout(w, h)).timer.is_some()
    }

    pub(super) fn widget_hit(&self, l: HomeLayout, p: Point<f64, Logical>) -> Option<HomeHit> {
        if self.home.remove_target || !l.glance.contains(p) {
            return None;
        }
        let cards = Cards::new(l);
        let local = |r: RectF| (p.x - f64::from(r.x), p.y - f64::from(r.y)).into();
        if let Some(r) = cards.timer.filter(|r| r.contains(p)) {
            return dial::hit(&self.home.timer, local(r)).map(HomeHit::Focus);
        }
        if self.home.music_entry.value() < 0.85 {
            return None;
        }
        let r = cards.player.filter(|r| r.contains(p))?;
        player::hit(self.player.as_ref()?, local(r))
            .map(|cmd| HomeHit::Player(cmd, self.media_revision))
    }

    pub(super) fn append_widgets(
        &mut self,
        frame: &mut OverlayFrame,
        l: HomeLayout,
        fonts: &mut Fonts,
        t: &Theme,
    ) {
        if self.home.remove_target {
            return;
        }
        let cards = Cards::new(l);
        if let Some(r) = cards.timer {
            let pressed = match self.home.pressed {
                Some(HomeHit::Focus(a)) => Some(a),
                _ => None,
            };
            let timer = &self.home.timer;
            let key = KeyHash::new()
                .u64(t.cache_key())
                .u32(timer.remaining())
                .u32(timer.minutes())
                .bool(timer.running())
                .bool(timer.engaged())
                .u32(match pressed {
                    None => 0,
                    Some(FocusAction::Toggle) => 1,
                    Some(FocusAction::Reset) => 2,
                    Some(FocusAction::Preset(n)) => n,
                })
                .finish();
            let scale = self.press_scale(PressKey::Timer);
            append(frame, &mut self.home.timer_cache, key, r, scale, 1., |s| {
                dial::paint(s, fonts, t, timer, pressed)
            });
        }
        if let (Some(r), Some(p)) = (cards.player, &self.player) {
            let pressed = match self.home.pressed {
                Some(HomeHit::Player(cmd, rev)) if rev == self.media_revision => Some(cmd),
                _ => None,
            };
            let key = KeyHash::new()
                .u64(t.cache_key())
                .u64(self.media_revision)
                .u32(pressed.map_or(0, |cmd| cmd as u32 + 1))
                .finish();
            let entry = self.home.music_entry.value();
            let scale = self.press_scale(PressKey::Player) * (0.86 + 0.14 * entry);
            let r = RectF {
                y: r.y + 20. * (1. - entry),
                ..r
            };
            append(
                frame,
                &mut self.home.music_cache,
                key,
                r,
                scale,
                entry.clamp(0., 1.),
                |s| player::paint(s, fonts, t, p, pressed),
            );
        }
    }
}

fn append(
    frame: &mut OverlayFrame,
    cache: &mut LayerCache,
    key: u64,
    r: RectF,
    scale: f32,
    alpha: f32,
    paint: impl FnOnce(&mut Surface),
) {
    if !cache.select(key) {
        let mut surface = Surface::new(r.w as u32, r.h as u32);
        paint(&mut surface);
        let buffer = surface.to_memory_buffer();
        cache.store(CachedLayer {
            key,
            surface,
            buffer,
        });
    }
    let (w, h) = ((r.w * scale).round(), (r.h * scale).round());
    let loc = (
        f64::from(r.x + (r.w - w) / 2.),
        f64::from(r.y + (r.h - h) / 2.),
    )
        .into();
    frame.pieces.push((
        LayerFrame {
            buffer: cache.as_ref().unwrap().buffer.clone(),
            source: Some(RectF { x: 0., y: 0., ..r }),
            rounded: None,
            loc,
            size: Some((w as i32, h as i32).into()),
        },
        alpha,
    ));
}
