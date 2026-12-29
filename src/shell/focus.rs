//! A session timer. Only the displayed seconds are rounded.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusAction {
    Toggle,
    Reset,
    Preset(u32),
}

#[derive(Debug)]
pub struct FocusTimer {
    minutes: u32,
    remaining: Duration,
    deadline: Option<Instant>,
}

impl Default for FocusTimer {
    fn default() -> Self {
        Self::ready(25)
    }
}

impl FocusTimer {
    pub const PRESETS: [u32; 3] = [15, 25, 45];

    fn ready(minutes: u32) -> Self {
        Self {
            minutes,
            remaining: Duration::from_secs(u64::from(minutes) * 60),
            deadline: None,
        }
    }

    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    pub fn remaining(&self) -> u32 {
        self.remaining.as_secs() as u32 + u32::from(self.remaining.subsec_nanos() != 0)
    }

    pub fn running(&self) -> bool {
        self.deadline.is_some()
    }

    pub fn engaged(&self) -> bool {
        self.running()
            || (!self.finished()
                && self.remaining < Duration::from_secs(u64::from(self.minutes) * 60))
    }

    pub fn finished(&self) -> bool {
        self.remaining.is_zero()
    }

    /// Returns true exactly once when a running timer expires.
    pub fn tick(&mut self, now: Instant) -> bool {
        let Some(deadline) = self.deadline else {
            return false;
        };
        self.remaining = self.remaining.min(deadline.saturating_duration_since(now));
        if self.finished() {
            self.deadline = None;
            return true;
        }
        false
    }

    /// Tick first with the same timestamp if the caller needs completion events.
    pub fn apply(&mut self, action: FocusAction, now: Instant) {
        match action {
            FocusAction::Toggle if self.running() => {
                self.tick(now);
                self.deadline = None;
            }
            FocusAction::Toggle => {
                if self.finished() {
                    *self = Self::ready(self.minutes);
                }
                self.deadline = Some(now + self.remaining);
            }
            FocusAction::Reset => *self = Self::ready(self.minutes),
            FocusAction::Preset(minutes) => {
                if Self::PRESETS.contains(&minutes) {
                    *self = Self::ready(minutes);
                }
            }
        }
    }
}

impl super::Shell {
    pub(crate) fn focus_notice(&self) -> crate::notifications::Notice {
        use super::ui;
        crate::notifications::Notice {
            app: "MateriaLand".into(),
            summary: ui("Focus session complete", "Время фокуса истекло").into(),
            body: format!(
                "{} {}",
                self.home.timer.minutes(),
                ui("minutes. Time for a break.", "минут. Пора отдохнуть.")
            ),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FocusAction::*, *};

    #[test]
    fn focus_pause_preserves_a_partial_second_and_completion_fires_once() {
        let mut timer = FocusTimer::default();
        let start = Instant::now();
        assert_eq!(timer.remaining(), 1500);
        assert!(!timer.running() && !timer.finished());
        timer.apply(Toggle, start);
        timer.apply(Toggle, start + Duration::from_millis(1_499_750));
        let resume = start + Duration::from_secs(3600);
        assert!(!timer.tick(resume));
        assert_eq!(timer.remaining(), 1);
        timer.apply(Toggle, resume);
        assert!(!timer.tick(resume + Duration::from_millis(249)));
        assert!(timer.tick(resume + Duration::from_millis(250)));
        assert_eq!(timer.remaining(), 0);
        assert!(timer.finished() && !timer.running());
        assert!(!timer.tick(resume + Duration::from_secs(1)));
    }

    #[test]
    fn focus_presets_reset_the_timer_and_restart_keeps_the_duration() {
        let mut timer = FocusTimer::default();
        let start = Instant::now();
        timer.apply(Preset(15), start);
        timer.apply(Toggle, start);
        timer.apply(Preset(45), start);
        assert!(!timer.running());
        timer.apply(Toggle, start);
        timer.apply(Preset(0), start);
        assert!(timer.running());
        let late = start + Duration::from_secs(3000);
        assert!(timer.tick(late));
        timer.apply(Toggle, late);
        assert!(timer.running());
        assert_eq!((timer.minutes(), timer.remaining()), (45, 2700));
        timer.apply(Reset, late + Duration::from_secs(4));
        assert_eq!(timer.remaining(), 2700);
        assert!(!timer.running() && !timer.finished());
    }
}
