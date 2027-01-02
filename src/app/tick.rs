//! Shared animation/clock tick.
use super::clock::LocalTime;
use crate::desktop::State;
use std::time::{Duration, Instant};

/// Drives the parts of the shell that depend on wall-clock time: the top-bar
/// clock and the animation springs. Shared by the nested and the KMS loops.
pub struct Ticker {
    pub(crate) settings: Option<super::settings::Server>,
    palette: crate::theme::system_palette::Palette,
    generation: u64,
    last_clock: Instant,
    last_frame: Instant,
    animating: bool,
}

impl Ticker {
    pub fn new(state: &mut State, wake: super::Wake) -> Self {
        sync_home_context(state);
        state.shell.sync_dock(
            state.display.size.w as f32,
            &crate::input::dock_items(state),
        );
        state.shell.update_time(LocalTime::now());
        let mut palette = crate::theme::system_palette::Palette::default();
        if let Some(theme) = palette.refresh(state.theme_spec) {
            state.theme = theme;
            state.shell.using_system_palette = true;
        }
        let size = state.display.size;
        state
            .shell
            .prepare_style_images(&state.theme, size.w as f32, size.h as f32);
        state.launches.wake = wake.clone();
        state.launches.direct_session = state.session_mode;
        state.services.media = crate::system::media::Media::new(wake.clone());
        Self {
            settings: super::settings::Server::start(wake)
                .map_err(|e| tracing::warn!(%e,"settings service unavailable"))
                .ok(),
            palette,
            generation: 0,
            last_clock: Instant::now(),
            last_frame: Instant::now(),
            animating: false,
        }
    }

    /// Advance the clock and shell animations.
    /// Returns `true` while something is still animating, i.e. the caller
    /// should keep scheduling frames.
    pub fn tick(&mut self, state: &mut State, interval: Duration) -> bool {
        state.expire_activation_tokens();
        let catalog_changed = super::catalog::poll(state);
        state
            .shell
            .clamp_home_page(state.display.size.w as f32, state.display.size.h as f32);
        let items = crate::input::dock_items(state);
        state.sync_overview();
        let search_changed = state.sync_search_windows(&items);
        use crate::{shell::QuickAction, system::Details};
        state.services.set_details(
            match (state.shell.quick_settings_open, state.shell.connection_page) {
                (true, Some(QuickAction::Wifi)) => Details::Wifi,
                (true, Some(QuickAction::Bluetooth)) => Details::Bluetooth,
                _ => Details::Closed,
            },
        );
        let mut dirty = state.services.poll();
        if dirty {
            state.shell.set_system_status(state.services.status.clone());
        }
        let sound_open = state.shell.quick_settings_open
            && (state.shell.connection_page == Some(QuickAction::Sound)
                || (crate::shell::android_mode()
                    && state.shell.connection_page.is_none()
                    && !state.shell.appearance_page));
        if state
            .services
            .audio
            .poll(sound_open, &mut state.shell.sound)
        {
            state.shell.invalidate_sound_page();
            dirty = true;
        }
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let media_visible = state.shell.home_player_visible(w, h)
            || state.shell.quick_settings_open
                && (crate::shell::shade_split(state.display.size.w as f32)
                    || state.shell.notifications_open
                    || (crate::shell::smart_dock()
                        && state.shell.connection_page.is_none()
                        && !state.shell.appearance_page));
        if state
            .services
            .media
            .poll(media_visible, &mut state.shell.player)
        {
            state.shell.invalidate_media();
            dirty = true;
        }
        dirty |= state.tick_focus(Instant::now());
        dirty |= state.poll_notifications();
        dirty |= catalog_changed || search_changed;
        dirty |= crate::input::update_decoration_hover(state);
        dirty |= state.poll_appearance();
        dirty |= sync_home_context(state);
        dirty |= state.shell.sync_dock(state.display.size.w as f32, &items);
        state
            .shell
            .clamp_launcher_scroll(state.display.size.w as f32, state.display.size.h as f32);
        dirty |= state
            .shell
            .clamp_shade_scroll(state.display.size.w as f32, state.display.size.h as f32);

        // Update the clock once per second, but only mark the frame dirty when
        // the displayed minute actually changes: an idle compositor must not
        // repaint once per second just to redraw the same "HH:MM".
        let generation =
            crate::config::DESIGN_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
        if self.last_clock.elapsed().as_secs() >= 1 || generation != self.generation {
            self.generation = generation;
            let imported = self.palette.refresh(state.theme_spec);
            dirty |= state.shell.using_system_palette != imported.is_some();
            state.shell.using_system_palette = imported.is_some();
            if let Some(theme) = imported {
                if theme != state.theme {
                    state.theme = theme;
                    dirty = true;
                }
            }
            self.last_clock = Instant::now();
            dirty |= state.shell.update_time(LocalTime::now());
        }

        // Advance shell animations; keep redrawing while any is in flight.
        // The step is clamped: ticks can span nearly a second when the
        // compositor has been idle, and such a leap would complete animations
        // that just started in a single frame.
        let now = Instant::now();
        let dt = animation_step(now - self.last_frame, interval, self.animating);
        self.last_frame = now;
        dirty |= state.shell.update_wallpaper(
            state.theme,
            state.display.size.w as u32,
            state.display.size.h as u32,
            &state.launches.wake,
        );
        if state.shell.quick_settings_open && state.shell.appearance_page
            || state.shell.home_menu_open()
        {
            dirty |= state.shell.prepare_style_images(&state.theme, w, h);
        }
        self.animating = crate::input::tick_touchpad_scroll(state, dt)
            | state.shell.advance_shade_colors(state.theme.is_dark, dt)
            | state.shell.tick(dt)
            | state.tick_overview(dt)
            | state.tick_split(dt)
            | crate::input::tick_shortcut_drag(state, dt);
        state.shell.follow_departure_destinations(
            state.display.size.w as f32,
            state.display.size.h as f32,
            &items,
        );
        if self.animating {
            dirty = true;
        }
        let hover = if !state.shell.launcher_open
            && state.shell.app_menu.is_none()
            && (!state.has_fullscreen_window() || state.overview.open)
        {
            state.shell.dock_hit(
                state.display.size.w as f32,
                state.display.size.h as f32,
                items.len(),
                state.cursor,
            )
        } else {
            None
        };
        dirty |= state.shell.set_hover_dock(hover);
        dirty |= state.shell.hover_result_at(
            state.display.size.w as f32,
            state.display.size.h as f32,
            state.cursor,
        );
        dirty
    }
}

impl State {
    /// Spend a fraction of the time left after submission preparing tiles.
    /// Never queue a new frame or compete with a short presentation deadline.
    pub(crate) fn prepare_during_wait(&mut self, remaining: Duration) -> bool {
        if remaining < Duration::from_millis(3) {
            return false;
        }
        let size = self.display.size;
        if !self.shell.quick_settings_open {
            self.shell
                .prepare_style_images(&self.theme, size.w as f32, size.h as f32);
        }
        self.shell.prepare_app_grid(
            &mut self.fonts,
            &self.theme,
            size.w as f32,
            size.h as f32,
            (remaining / 4).min(Duration::from_micros(1100)),
        )
    }

    pub(crate) fn idle_delay(&mut self) -> Duration {
        if self.prepare_during_wait(Duration::from_secs(1)) {
            Duration::from_millis(4)
        } else {
            Duration::from_secs(1)
        }
    }

    pub(crate) fn focus_action(&mut self, action: crate::shell::FocusAction) {
        let now = Instant::now();
        if self.tick_focus(now)
            && self.shell.home.timer.finished()
            && action == crate::shell::FocusAction::Toggle
        {
            // A late pause at the deadline must not start a second session.
            return;
        }
        self.shell.home.timer.apply(action, now);
    }

    pub(crate) fn tick_focus(&mut self, now: Instant) -> bool {
        let timer = &mut self.shell.home.timer;
        if !timer.running() {
            return false;
        }
        let before = timer.remaining();
        if timer.tick(now) {
            // A held pause must not turn into "start again" on release.
            if let Some(crate::shell::HomeHit::Focus(_)) = self.shell.home.pressed {
                self.shell.home.pressed = None;
                self.shell.press_end(crate::shell::PressKey::Timer);
            }
            let notice = self.shell.focus_notice();
            self.shell.show_banner(&notice, true);
            self.notifications.enqueue_local(notice);
            return true;
        }
        let after = timer.remaining();
        if before == after {
            return false;
        }
        let (w, h) = (self.display.size.w as f32, self.display.size.h as f32);
        self.shell.home_timer_visible(w, h)
            || (self.shell.focus_chip(w).is_some()
                && self
                    .shell
                    .statusbar_visible(self.has_fullscreen_window(), self.overview.visible())
                && (after < 60 || after.div_ceil(60) != before.div_ceil(60)))
    }

    pub(crate) fn poll_notifications(&mut self) -> bool {
        let failures = self.launches.errors().map(|(id, notice)| {
            self.shell.forget_failed_launch(id);
            self.shell.show_banner(&notice, false);
            notice
        });
        let snapshot = self.notifications.poll_with(failures);
        let changed = snapshot.is_some();
        if let Some(snapshot) = snapshot {
            self.shell.set_notifications(snapshot);
        }
        self.shell.expire_banner(Instant::now()) || changed
    }
}

fn sync_home_context(state: &mut State) -> bool {
    let home = state.windows.space.elements().next().is_none();
    if state.shell.editing_widgets()
        && (!home || state.overview.open || !crate::shell::android_mode())
    {
        state.shell.close_widget_editor(false);
    }
    state.shell.sync_home_context(
        state.display.size.w as f32,
        state.display.size.h as f32,
        home,
        // Move the dock alongside the returning workspace. The input
        // router still consumes hits through the last Recents frame.
        if home && crate::shell::android_mode() {
            state.overview.open
        } else {
            state.overview.visible()
        },
    )
}

/// Preserve real frame time during motion, but never consume a new animation
/// with the idle second that preceded the first frame.
fn animation_step(elapsed: Duration, interval: Duration, was_animating: bool) -> f32 {
    // Slow rendering is still elapsed animation time. Only an actual idle
    // period gets bounded by one refresh interval; dropped frames must not
    // stretch the configured animation duration on high-refresh displays.
    let elapsed = if was_animating {
        elapsed
    } else {
        elapsed.min(interval)
    };
    elapsed.as_secs_f32()
}

pub fn frame_interval(refresh_millihz: Option<i32>) -> Duration {
    let refresh = refresh_millihz.filter(|rate| *rate > 0).unwrap_or(60_000) as u64;
    Duration::from_nanos((1_000_000_000_000 / refresh).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation_clock_supports_high_and_fractional_refresh_without_a_sixty_hz_cap() {
        for rate in [
            30_000, 59_940, 60_000, 120_000, 144_000, 165_000, 240_000, 360_000,
        ] {
            let interval = frame_interval(Some(rate));
            assert_eq!(interval.as_nanos(), 1_000_000_000_000 / rate as u128);
            assert!(
                (animation_step(interval, interval, true) - 1000.0 / rate as f32).abs() < 0.000001
            );
            assert_eq!(
                animation_step(Duration::from_secs(1), interval, false),
                interval.as_secs_f32()
            );
        }
        let interval = frame_interval(Some(144_000));
        assert_eq!(
            animation_step(interval * 2, interval, true),
            (interval * 2).as_secs_f32()
        );
        assert_eq!(
            animation_step(Duration::from_millis(30), interval, true),
            0.03
        );
        assert_eq!(animation_step(Duration::from_secs(1), interval, true), 1.0);
        assert_eq!(frame_interval(None), frame_interval(Some(0)));
        assert_eq!(frame_interval(None), frame_interval(Some(-1)));
    }
}
