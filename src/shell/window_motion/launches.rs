//! Match each pending launch to its own application, including slow startups.
use super::*;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
#[derive(Default)]
pub(in crate::shell) struct LaunchOrigins(VecDeque<Pending>);
struct Pending {
    id: u64,
    app: AppEntry,
    origin: RectF,
    time: Instant,
    background: bool,
}
impl LaunchOrigins {
    pub(super) fn remember(&mut self, id: u64, app: AppEntry, origin: RectF) {
        self.0.retain(|p| {
            p.time.elapsed() < Duration::from_secs(20)
                && !(p.background && p.app.identity() == app.identity())
        });
        if self.0.len() >= 32 {
            self.0.pop_front();
        }
        self.0.push_back(Pending {
            id,
            app,
            origin,
            time: Instant::now(),
            background: false,
        });
    }
    pub(super) fn forget(&mut self, id: u64) {
        self.0.retain(|p| p.id != id);
    }
    pub(super) fn background(&mut self, id: u64) {
        if let Some(p) = self.0.iter_mut().find(|p| p.id == id) {
            p.background = true;
        }
    }

    /// Only an unambiguous desktop ID can affect focus. The looser matching
    /// of names and commands remains useful for animation origins alone.
    pub(super) fn take_background(&mut self, app_id: &str) -> bool {
        self.0
            .retain(|p| p.time.elapsed() < Duration::from_secs(20));
        let Some(i) = self.0.iter().position(|p| p.app.matches_desktop_id(app_id)) else {
            return false;
        };
        if !self.0[i].background {
            return false;
        }
        self.0.remove(i);
        true
    }
    pub(super) fn take(&mut self, app_id: &str) -> Option<(u64, RectF)> {
        self.0
            .retain(|p| p.time.elapsed() < Duration::from_secs(20));
        let i = self.0.iter().position(|p| p.app.matches_app_id(app_id))?;
        self.0.remove(i).map(|p| (p.id, p.origin))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn app(name: &str) -> AppEntry {
        AppEntry {
            name: name.into(),
            exec: name.into(),
            icon: String::new(),
            terminal: false,
            actions: Default::default(),
            search_terms: Default::default(),
            desktop_id: None,
            desktop_file: Some(format!("/apps/{name}.desktop").into()),
        }
    }
    fn rect(x: f32) -> RectF {
        RectF {
            x,
            y: 100.0,
            w: 56.0,
            h: 56.0,
        }
    }
    #[test]
    fn out_of_order_startups_get_their_own_icon_and_origins_are_used_once() {
        let mut origins = LaunchOrigins::default();
        origins.remember(1, app("firefox"), rect(30.0));
        origins.remember(2, app("code"), rect(300.0));
        assert!(origins.take("").is_none());
        assert!(origins.take("unrelated").is_none());
        assert_eq!(origins.take("code"), Some((2, rect(300.0))));
        assert_eq!(origins.take("firefox"), Some((1, rect(30.0))));
        assert!(origins.take("code").is_none());
    }
    #[test]
    fn cancelled_launch_only_backgrounds_one_exact_match_or_yields_to_a_relaunch() {
        let mut origins = LaunchOrigins::default();
        let mut entry = app("org.example.Writer");
        entry.exec = "editor".into();
        origins.remember(1, entry.clone(), rect(12.));
        origins.background(1);
        assert!(!origins.take_background("editor"));
        assert!(!origins.take_background(""));
        assert!(origins.take_background("org.example.Writer"));
        assert!(!origins.take_background("org.example.Writer"));
        assert_eq!(origins.take("org.example.Writer"), None);

        origins.remember(2, entry.clone(), rect(30.));
        origins.background(2);
        origins.remember(3, entry, rect(150.));
        assert!(!origins.take_background("org.example.Writer"));
        assert_eq!(origins.take("org.example.Writer"), Some((3, rect(150.))));
    }

    #[test]
    fn failed_or_expired_launches_cannot_animate_unrelated_later_windows() {
        let mut origins = LaunchOrigins::default();
        origins.remember(1, app("firefox"), rect(30.0));
        origins.remember(2, app("firefox"), rect(200.0));
        origins.forget(1);
        assert_eq!(origins.take("firefox"), Some((2, rect(200.0))));
        origins.remember(3, app("firefox"), rect(30.0));
        origins.0.front_mut().unwrap().time = Instant::now() - Duration::from_secs(21);
        assert!(origins.take("firefox").is_none());
    }
}
