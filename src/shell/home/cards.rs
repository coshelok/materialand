//! Independent, pressable Home layers. A timer tick never invalidates the app grid.
use super::{dial, layout::HomeLayout, player, *};
use crate::shell::placement::CardPlacement;

const PLAYER_WIDTH: f32 = 360.;
const HEIGHT: f32 = 200.;
const GAP: f32 = 20.;

/// Reserve a stable row without a clock only when a configured widget fits.
/// Do not move shortcuts as playback starts or stops.
pub(super) fn standalone_height(d: &config::Design, width: f32, available: f32) -> f32 {
    if available >= HEIGHT + GAP
        && ((d.android.show_timer && width >= dial::WIDTH)
            || (d.android.show_player && width >= PLAYER_WIDTH))
    {
        HEIGHT + GAP
    } else {
        0.
    }
}

#[derive(Default)]
struct Cards {
    timer: Option<RectF>,
    player: Option<RectF>,
}
impl Cards {
    fn new(l: HomeLayout) -> Self {
        let d = config::design();
        if d.navigation.mode != "android" || l.glance.h < HEIGHT {
            return Self::default();
        }
        let clock = d.home.show_clock || d.home.show_date;
        let reserved = if clock { 632. } else { 0. };
        let space = (l.glance.w - reserved).max(0.);
        // Only change reading order if both cards fit. In a single slot
        // the timer stays reachable even when there is no MPRIS player.
        let timer = d.android.show_timer && dial::WIDTH <= space;
        let player = d.android.show_player
            && PLAYER_WIDTH <= space - if timer { dial::WIDTH + GAP } else { 0. };
        let width = if timer { dial::WIDTH } else { 0. }
            + if player { PLAYER_WIDTH } else { 0. }
            + if timer && player { GAP } else { 0. };
        let mut x = if !clock {
            l.glance.x + (l.glance.w - width) / 2.
        } else if d.home.clock_side == "right" {
            l.glance.x
        } else {
            l.glance.right() - width
        };
        let mut take = |enabled: bool, w: f32| {
            enabled.then(|| {
                let r = RectF {
                    x,
                    y: (l.glance.y + (l.glance.h - HEIGHT) / 2.).round(),
                    w,
                    h: HEIGHT,
                };
                x += w + GAP;
                r
            })
        };
        if d.home.timer_first {
            Self {
                timer: take(timer, dial::WIDTH),
                player: take(player, PLAYER_WIDTH),
            }
        } else {
            Self {
                player: take(player, PLAYER_WIDTH),
                timer: take(timer, dial::WIDTH),
            }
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
            && self.home.board.slots().map_or_else(
                || self.first_page_cards(home_layout(w, h)).player.is_some(),
                |slots| {
                    slots
                        .iter()
                        .any(|s| s.id == "player" && s.page == self.home.page)
                },
            )
    }

    pub(crate) fn home_timer_visible(&self, w: f32, h: f32) -> bool {
        self.home_active
            && !self.launcher_open
            && !self.quick_settings_open
            && self.home.board.slots().map_or_else(
                || self.first_page_cards(home_layout(w, h)).timer.is_some(),
                |slots| {
                    slots
                        .iter()
                        .any(|s| s.id == "focus" && s.page == self.home.page)
                },
            )
    }

    fn first_page_cards(&self, l: HomeLayout) -> Cards {
        let mut cards = Cards::new(l);
        let x = self.first_page_offset(l);
        for slot in [&mut cards.timer, &mut cards.player] {
            if let Some(r) = slot {
                r.x += x;
                if r.right() <= 0. {
                    *slot = None;
                }
            }
        }
        cards
    }

    fn widget_placement(&self, r: RectF, key: PressKey) -> CardPlacement {
        let entry = if key == PressKey::Player {
            self.home.music_entry.value()
        } else {
            1.
        };
        let scale = self.press_scale(key) * (0.86 + 0.14 * entry);
        let (w, h) = ((r.w * scale).round().max(1.), (r.h * scale).round().max(1.));
        CardPlacement {
            source: RectF { x: 0., y: 0., ..r },
            target: RectF {
                x: r.x + (r.w - w) / 2.,
                y: r.y + (r.h - h) / 2. + 20. * (1. - entry),
                w,
                h,
            },
        }
    }

    pub(super) fn widget_hit(&self, l: HomeLayout, p: Point<f64, Logical>) -> Option<HomeHit> {
        if self.manual_widgets() {
            return self.board_hit(l, p);
        }
        if self.home.remove_target || !layout::page_view(l.glance).contains(p) {
            return None;
        }
        let cards = self.first_page_cards(l);
        if let Some(r) = cards.timer {
            let frame = self.widget_placement(r, PressKey::Timer);
            if frame.target.contains(p) {
                return dial::hit(&self.home.timer, frame.unmap(p)).map(HomeHit::Focus);
            }
        }
        if self.home.music_entry.value() < 0.85 {
            return None;
        }
        let frame = self.widget_placement(cards.player?, PressKey::Player);
        player::hit(self.player.as_ref()?, frame.unmap(p))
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
        let cards = self.first_page_cards(l);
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
            let placement = self.widget_placement(r, PressKey::Timer);
            append(frame, &mut self.home.timer_cache, key, placement, 1., |s| {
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
            let placement = self.widget_placement(r, PressKey::Player);
            append(
                frame,
                &mut self.home.music_cache,
                key,
                placement,
                entry.clamp(0., 1.),
                |s| player::paint(s, fonts, t, p, pressed),
            );
        }
        self.append_glance(frame, fonts, t, l);
    }
}

fn append(
    frame: &mut OverlayFrame,
    cache: &mut LayerCache,
    key: u64,
    placement: CardPlacement,
    alpha: f32,
    paint: impl FnOnce(&mut Surface),
) {
    let r = placement.source;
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
    let target = placement.target;
    let loc = (f64::from(target.x), f64::from(target.y)).into();
    frame.pieces.push((
        LayerFrame {
            buffer: cache.as_ref().unwrap().buffer.clone(),
            source: Some(r),
            rounded: None,
            loc,
            size: Some((target.w as i32, target.h as i32).into()),
        },
        alpha,
    ));
}
