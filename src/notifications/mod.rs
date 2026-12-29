//! Session-local desktop notifications; the compositor never blocks on D-Bus.
mod model;
mod service;
pub use model::Notice;
pub use model::Snapshot;
use model::Store;
use std::{
    sync::{Arc, Mutex},
    thread,
};
#[derive(Default)]
pub struct Notifications {
    local: Vec<Notice>,
    store: Arc<Mutex<Store>>,
    revision: Option<u64>,
    changed: Option<tokio::sync::mpsc::Sender<()>>,
}
impl Notifications {
    pub fn start(wake: crate::app::Wake) -> Self {
        let store = Arc::new(Mutex::new(Store::default()));
        let shared = store.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        let server = service::Server(shared.clone(), wake.clone(), tx.downgrade());
        thread::spawn(move || {
            // Keep driving the D-Bus socket even when no other session client is active.
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(zbus::Error::from)
                .and_then(|rt| rt.block_on(server.run(rx)));
            if let Err(error) = result {
                tracing::warn!(%error, "notification service unavailable");
                let mut s = shared.lock().unwrap();
                s.view.available = false;
                s.view.error = Some("Notification service unavailable".into());
                s.view.revision += 1;
                drop(s);
                wake.notify();
            }
        });
        Self {
            local: Vec::new(),
            store,
            revision: None,
            changed: Some(tx),
        }
    }
    fn flush(&self) {
        if let Some(tx) = &self.changed {
            let _ = tx.try_send(());
        }
    }
    /// A busy worker must not lose local events such as timer completion.
    pub fn enqueue_local(&mut self, notice: Notice) {
        self.local.push(notice);
    }
    pub fn poll(&mut self) -> Option<Snapshot> {
        self.poll_with(std::iter::empty())
    }
    /// Only drain local notices once the lock is ours. A busy D-Bus service
    /// leaves them queued for the next tick, even if its own startup fails.
    pub fn poll_with(&mut self, incoming: impl Iterator<Item = Notice>) -> Option<Snapshot> {
        let mut store = self.store.try_lock().ok()?;
        let previous = store.view.revision;
        for mut notice in self.local.drain(..).chain(incoming) {
            notice.local = true;
            store.publish(0, notice, 0);
        }
        if store.view.revision != previous {
            self.flush(); // Eviction may have queued NotificationClosed.
        }
        if self.revision == Some(store.view.revision) {
            return None;
        }
        self.revision = Some(store.view.revision);
        Some(store.snapshot())
    }
    pub fn toggle_quiet(&mut self) {
        let mut store = self.store.lock().unwrap();
        store.view.quiet = !store.view.quiet;
        store.view.revision += 1;
    }
    pub fn toggle_group(&mut self, id: u32) {
        self.store.lock().unwrap().toggle_group(id);
    }
    pub fn more(&mut self, id: u32) {
        let mut store = self.store.lock().unwrap();
        if let Some(n) = store.view.items.iter_mut().find(|n| n.id == id) {
            n.action_offset = if n.action_offset + 2 < n.actions.len() {
                n.action_offset + 2
            } else {
                0
            };
            store.view.revision += 1;
        }
    }
    pub fn invoke(&mut self, id: u32, generation: u64, index: Option<usize>) -> bool {
        let invoked = self.store.lock().unwrap().invoke(id, generation, index);
        if invoked {
            self.flush();
        }
        invoked
    }
    /// A client may replace a notification between the last frame and
    /// release. Check the generation while holding the same lock as close.
    pub fn dismiss(&mut self, id: Option<u32>, seen: &Snapshot) {
        let mut store = self.store.lock().unwrap();
        if let Some(id) = id {
            let Some(expected) = seen.items.iter().find(|n| n.id == id) else {
                return;
            };
            if !store
                .view
                .items
                .iter()
                .any(|n| n.id == id && n.generation == expected.generation)
            {
                return;
            }
        } else if seen.revision != store.view.revision {
            return;
        }

        let ids = id
            .map(|id| vec![id])
            .unwrap_or_else(|| store.view.items.iter().map(|n| n.id).collect());
        for id in ids {
            store.close(id, 2);
        }
        drop(store);
        self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };
    #[test]
    fn local_launch_errors_survive_a_busy_or_offline_notification_service() {
        let mut service = Notifications::default();
        let store = service.store.clone();
        let busy = store.lock().unwrap();
        let mut notices = std::iter::once(Notice {
            summary: "Launch failed".into(),
            ..Default::default()
        });
        assert!(service.poll_with(&mut notices).is_none());
        drop(busy);
        let snapshot = service.poll_with(notices).unwrap();
        assert!(!snapshot.available);
        let id = snapshot.items[0].id;
        assert_eq!(snapshot.items[0].summary, "Launch failed");
        {
            let mut store = store.lock().unwrap();
            assert!(!store.close(id, 3));
            assert_ne!(store.publish(id, Notice::default(), 0), id);
        }
        service.dismiss(Some(id), &snapshot);
        assert_eq!(service.poll().unwrap().items.len(), 1);
        assert!(store.lock().unwrap().signals(Instant::now()).is_empty());
    }
    #[test]
    fn dismiss_and_clear_never_remove_unseen_replacements() {
        let mut service = Notifications::default();
        let send = |id, text: &str| {
            service
                .store
                .lock()
                .unwrap()
                .notify(id, "Mail".into(), text.into(), String::new(), 0)
        };
        let id = send(0, "Old");
        let seen = service.poll().unwrap();
        let update = service.store.lock().unwrap().notify(
            id,
            "Mail".into(),
            "Replacement".into(),
            String::new(),
            0,
        );
        assert_eq!(id, update);
        service.dismiss(Some(id), &seen);
        service.dismiss(None, &seen);
        let next = service.poll().unwrap();
        assert_eq!(next.items[0].summary, "Replacement");
        service.dismiss(Some(id), &next);
        assert!(service.poll().unwrap().items.is_empty());
    }
    #[test]
    fn quiet_mode_keeps_incoming_items_and_clear_includes_hidden_messages() {
        let mut service = Notifications::default();
        service.toggle_quiet();
        for _ in 0..3 {
            service
                .store
                .lock()
                .unwrap()
                .notify(0, "Mail".into(), "New".into(), String::new(), 0);
        }
        let incoming = service.poll().unwrap();
        assert!(incoming.quiet);
        assert_eq!(incoming.items.len(), 3);
        service.toggle_group(3);
        assert_eq!(service.poll().unwrap().items.len(), 1);
        service.toggle_quiet();
        let view = service.poll().unwrap();
        assert!(!view.quiet);
        service.dismiss(None, &view);
        assert!(service.poll().unwrap().items.is_empty());
    }
    #[test]
    #[ignore = "requires a private session D-Bus and Unix socket sendmsg permissions"]
    fn real_session_bus_delivers_replaces_and_withdraws_notifications() {
        let _bus = crate::app::session_bus::SessionBus::start().expect("private D-Bus");
        let mut notifications = Notifications::start(Default::default());
        let until = Instant::now() + Duration::from_secs(5);
        while !notifications.poll().is_some_and(|view| view.available) {
            assert!(Instant::now() < until, "notification service must register");
            thread::sleep(Duration::from_millis(10));
        }
        let connection = zbus::blocking::Connection::session().unwrap();
        type NotifyArgs = (
            String,
            u32,
            String,
            String,
            String,
            Vec<String>,
            std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
            i32,
        );
        let send = |method, args: &NotifyArgs| {
            connection
                .call_method(
                    Some(service::NAME),
                    service::PATH,
                    Some(service::NAME),
                    method,
                    args,
                )
                .unwrap()
                .body()
                .deserialize::<u32>()
                .unwrap()
        };
        let args = |replace, title: &str| {
            (
                "Test app".into(),
                replace,
                "".into(),
                title.into(),
                "Message".into(),
                vec![],
                std::collections::HashMap::new(),
                0,
            )
        };
        let id = send("Notify", &args(0, "First"));
        assert_eq!(send("Notify", &args(id, "Replaced")), id);
        let snapshot = notifications.poll().unwrap();
        assert_eq!(snapshot.items.len(), 1);
        assert_eq!(snapshot.items[0].summary, "Replaced");
        connection
            .call_method(
                Some(service::NAME),
                service::PATH,
                Some(service::NAME),
                "CloseNotification",
                &(id,),
            )
            .unwrap();
        assert!(notifications.poll().unwrap().items.is_empty());
        let proxy =
            zbus::blocking::Proxy::new(&connection, service::NAME, service::PATH, service::NAME)
                .unwrap();
        let capabilities: Vec<String> = proxy.call("GetCapabilities", &()).unwrap();
        assert!(capabilities.iter().any(|c| c == "actions"));
        let mut action_args = args(0, "Action");
        action_args.5 = vec!["reply".into(), "Reply now".into()];
        let action_id = send("Notify", &action_args);
        let notice = notifications.poll().unwrap().items.remove(0);
        let mut stream = proxy.receive_signal("ActionInvoked").unwrap();
        thread::scope(|scope| {
            let (tx, rx) = mpsc::channel();
            scope.spawn(move || {
                if let Some(message) = stream.next() {
                    tx.send(message.body().deserialize::<(u32, String)>().unwrap())
                        .unwrap();
                }
            });
            assert!(notifications.invoke(action_id, notice.generation, Some(0)));
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(3)).unwrap(),
                (action_id, "reply".to_owned())
            );
        });
        assert!(notifications.poll().unwrap().items.is_empty());
    }
}
