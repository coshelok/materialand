//! Notification state is shared briefly; socket I/O stays on the service thread.
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Signal {
    Closed(u32, u32),
    Action(u32, String),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(String, String)>,
    pub default_action: bool,
    pub resident: bool,
    pub group_size: usize,
    pub collapsed: bool,
    pub generation: u64,
    pub action_offset: usize,
    pub desktop: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub available: bool,
    pub quiet: bool,
    pub items: Vec<Notice>,
    pub error: Option<String>,
    pub revision: u64,
}
#[derive(Default)]
pub(super) struct Store {
    pub view: Snapshot,
    next: u32,
    deadlines: Vec<(u32, Instant)>,
    signals: Vec<Signal>,
    folded: HashSet<String>,
}
impl Notice {
    fn group(&self) -> &str {
        if self.desktop.is_empty() {
            &self.app
        } else {
            &self.desktop
        }
    }
    pub(super) fn with_actions(mut self, actions: Vec<String>) -> Self {
        let mut pairs = actions.into_iter();
        while let (Some(key), Some(label)) = (pairs.next(), pairs.next()) {
            if key == "default" {
                self.default_action = true;
            } else if !key.is_empty()
                && key.len() <= 1024
                && !label.trim().is_empty()
                && self.actions.len() < 16
            {
                self.actions.push((
                    key,
                    label
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(128)
                        .collect(),
                ));
            }
        }
        self
    }
}
impl Store {
    /// The store keeps chronological order for expiry and eviction. Only the
    /// presented snapshot groups by app, with the most recent group last.
    pub fn snapshot(&self) -> Snapshot {
        let mut view = Snapshot {
            items: Vec::with_capacity(self.view.items.len()),
            revision: self.view.revision,
            quiet: self.view.quiet,
            available: self.view.available,
            error: self.view.error.clone(),
        };
        let mut groups = Vec::<Vec<&Notice>>::new();
        let mut index = HashMap::new();
        for notice in self.view.items.iter().rev() {
            let i = *index.entry(notice.group()).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[i].push(notice);
        }
        for group in groups.into_iter().rev() {
            let mut first = group[0].clone();
            first.group_size = group.len();
            first.collapsed = self.folded.contains(first.group());
            if !first.collapsed {
                view.items
                    .extend(group[1..].iter().rev().map(|n| (*n).clone()));
            }
            view.items.push(first);
        }
        view
    }

    pub fn toggle_group(&mut self, id: u32) {
        if let Some(item) = self.view.items.iter().find(|n| n.id == id) {
            if !self.folded.remove(item.group()) {
                self.folded.insert(item.group().into());
            }
            self.view.revision += 1;
        }
    }

    pub fn invoke(&mut self, id: u32, generation: u64, index: Option<usize>) -> bool {
        let Some(n) = self
            .view
            .items
            .iter()
            .find(|n| n.id == id && n.generation == generation)
        else {
            return false;
        };
        let key = match index {
            None if n.default_action => "default".to_owned(),
            Some(i) if i < n.actions.len() => n.actions[i].0.clone(),
            _ => return false,
        };
        self.signals.push(Signal::Action(id, key));
        if !n.resident {
            self.close(id, 2);
        }
        true
    }

    #[cfg(test)]
    pub fn notify(
        &mut self,
        replace: u32,
        app: String,
        summary: String,
        body: String,
        timeout: i32,
    ) -> u32 {
        self.publish(
            replace,
            Notice {
                app,
                summary,
                body,
                ..Default::default()
            },
            timeout,
        )
    }

    pub fn publish(&mut self, replace: u32, mut notice: Notice, timeout: i32) -> u32 {
        let existing = self.view.items.iter().any(|n| n.id == replace);
        let id = if existing {
            replace
        } else {
            loop {
                self.next = self.next.wrapping_add(1).max(1);
                if !self.view.items.iter().any(|n| n.id == self.next) {
                    break self.next;
                }
            }
        };
        let text = |s: String, max| {
            s.chars()
                .filter(|c| !c.is_control() || *c == '\n')
                .take(max)
                .collect()
        };
        notice.id = id;
        notice.app = text(notice.app, 256);
        notice.desktop = text(notice.desktop, 256);
        notice.summary = text(notice.summary, 512);
        notice.body = text(notice.body, 4096);
        notice.generation = self.view.revision.wrapping_add(1);
        if let Some(old) = self.view.items.iter().position(|n| n.id == id) {
            self.view.items.remove(old);
        } else {
            while self.view.items.len() >= crate::config::design().notifications.history_limit {
                let oldest = self.view.items[0].id;
                self.close(oldest, 4);
            }
        }
        self.view.items.push(notice);
        self.folded
            .retain(|group| self.view.items.iter().any(|n| n.group() == group));
        self.deadlines.retain(|(key, _)| *key != id);
        let timeout = if timeout < 0 {
            crate::config::design().notifications.default_seconds as i32 * 1000
        } else {
            timeout
        };
        if timeout > 0 {
            self.deadlines
                .push((id, Instant::now() + Duration::from_millis(timeout as u64)));
        }
        self.view.revision = self.view.revision.wrapping_add(1);
        id
    }
    pub fn close(&mut self, id: u32, reason: u32) -> bool {
        let Some(index) = self.view.items.iter().position(|n| n.id == id) else {
            return false;
        };
        let removed = self.view.items.remove(index);
        if !self.view.items.iter().any(|n| n.group() == removed.group()) {
            self.folded.remove(removed.group());
        }
        self.deadlines.retain(|(key, _)| *key != id);
        self.signals.push(Signal::Closed(id, reason));
        self.view.revision = self.view.revision.wrapping_add(1);
        true
    }
    pub fn next_deadline(&self) -> Option<Instant> {
        self.deadlines.iter().map(|(_, at)| *at).min()
    }
    pub fn signals(&mut self, now: Instant) -> Vec<Signal> {
        let expired: Vec<_> = self
            .deadlines
            .iter()
            .filter(|(_, deadline)| *deadline <= now)
            .map(|(id, _)| *id)
            .collect();
        for id in expired {
            self.close(id, 1);
        }
        std::mem::take(&mut self.signals)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replace_expiry_and_dismiss_keep_unique_ids_and_correct_close_reasons() {
        let mut store = Store::default();
        let id = store.notify(0, "App".into(), "First".into(), "Body".into(), 0);
        assert_ne!(id, 0);
        assert_eq!(
            store.notify(id, "App".into(), "Replaced".into(), "".into(), 5),
            id
        );
        assert_eq!(store.view.items.len(), 1);
        assert_eq!(store.view.items[0].summary, "Replaced");
        assert_eq!(
            store.signals(Instant::now() + Duration::from_secs(1)),
            [Signal::Closed(id, 1)]
        );
        let next = store.notify(0, "App".into(), "Persistent".into(), "".into(), 0);
        assert_ne!(id, next);
        assert!(store.close(next, 2));
        assert!(!store.close(next, 2));
        assert_eq!(store.signals(Instant::now()), [Signal::Closed(next, 2)]);
    }
    #[test]
    fn notifications_stay_bounded_and_default_to_persistence() {
        let mut store = Store::default();
        for _ in 0..70 {
            store.notify(0, "App".into(), "New".into(), "".into(), -1);
        }
        assert_eq!(store.view.items.len(), 64);
        assert_eq!(
            store
                .signals(Instant::now() + Duration::from_secs(86400))
                .len(),
            6
        );
        assert_eq!(store.view.items.len(), 64);
    }
}

#[cfg(test)]
mod action_tests {
    use super::*;
    #[test]
    fn replacement_invalidates_old_actions_and_resident_notices_stay() {
        let mut s = Store::default();
        let n = Notice {
            resident: true,
            app: "Mail".into(),
            ..Default::default()
        }
        .with_actions(vec![
            "default".into(),
            "Open".into(),
            "done".into(),
            "Mark as read".into(),
            "unpaired".into(),
        ]);
        assert_eq!(n.actions.len(), 1);
        let id = s.publish(0, n.clone(), 0);
        let generation = s.view.revision;
        assert!(s.invoke(id, generation, None));
        assert_eq!(s.view.items.len(), 1);
        s.publish(
            id,
            Notice {
                resident: false,
                ..n
            },
            0,
        );
        assert!(!s.invoke(id, generation, Some(0)));
        assert!(s.invoke(id, s.view.revision, Some(0)));
        assert_eq!(
            s.signals(Instant::now()),
            [
                Signal::Action(id, "default".into()),
                Signal::Action(id, "done".into()),
                Signal::Closed(id, 2)
            ]
        );
        assert!(s.view.items.is_empty());
    }
    #[test]
    fn grouping_preserves_history_and_orders_the_newest_app_first() {
        let mut s = Store::default();
        for app in ["Mail", "Chat", "Mail"] {
            s.notify(0, app.into(), String::new(), String::new(), 0);
        }
        let v = s.snapshot();
        assert_eq!(v.items.iter().map(|n| n.id).collect::<Vec<_>>(), [2, 1, 3]);
        assert_eq!(v.items[2].group_size, 2);
        s.toggle_group(3);
        assert_eq!(s.snapshot().items.len(), 2);
        assert_eq!(s.view.items.len(), 3);
        s.close(3, 2);
        assert_eq!(s.snapshot().items[0].id, 1);
    }
}
