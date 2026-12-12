//! org.freedesktop.Notifications on Materialand's private session bus.
use super::model::Store;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use zbus::{fdo, zvariant::OwnedValue};
pub(super) const PATH: &str = "/org/freedesktop/Notifications";
pub(super) const NAME: &str = "org.freedesktop.Notifications";
pub(super) struct Server(
    pub Arc<Mutex<Store>>,
    pub crate::app::Wake,
    pub tokio::sync::mpsc::WeakSender<()>,
);
impl Server {
    fn changed(&self) {
        self.1.notify();
        if let Some(tx) = self.2.upgrade() {
            let _ = tx.try_send(());
        }
    }
}
#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<&str> {
        vec!["body", "persistence", "actions"]
    }
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let _ = app_icon;
        let notice = super::model::Notice {
            app: app_name,
            summary,
            body,
            resident: hints
                .get("resident")
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or_default(),
            desktop: hints
                .get("desktop-entry")
                .and_then(|v| <&str>::try_from(v).ok())
                .unwrap_or_default()
                .into(),
            ..Default::default()
        }
        .with_actions(actions);
        let id = self
            .0
            .lock()
            .unwrap()
            .publish(replaces_id, notice, expire_timeout);
        self.changed();
        id
    }
    fn close_notification(&self, id: u32) -> fdo::Result<()> {
        if self.0.lock().unwrap().close(id, 3) {
            self.changed();
            Ok(())
        } else {
            Err(fdo::Error::InvalidArgs("Unknown notification".into()))
        }
    }
    #[zbus(signal)]
    async fn action_invoked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn notification_closed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;
    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        (
            "Materialand",
            "Materialand",
            env!("CARGO_PKG_VERSION"),
            "1.2",
        )
    }
}

impl Server {
    pub async fn run(self, mut rx: tokio::sync::mpsc::Receiver<()>) -> zbus::Result<()> {
        use super::model::Signal;
        use std::time::Instant;
        let shared = self.0.clone();
        let wake = self.1.clone();
        let connection = zbus::connection::Builder::session()?
            .serve_at(PATH, self)?
            .name(NAME)?
            .build()
            .await?;
        {
            let mut store = shared.lock().unwrap();
            store.view.available = true;
            store.view.revision += 1;
        }
        wake.notify();
        let emitter = zbus::object_server::SignalEmitter::new(&connection, PATH)?;
        loop {
            let (signals, deadline) = {
                let mut store = shared.lock().unwrap();
                (store.signals(Instant::now()), store.next_deadline())
            };
            if !signals.is_empty() {
                wake.notify();
            }
            for signal in signals {
                let result = match signal {
                    Signal::Closed(id, reason) => {
                        Self::notification_closed(&emitter, id, reason).await
                    }
                    Signal::Action(id, key) => Self::action_invoked(&emitter, id, &key).await,
                };
                if let Err(error) = result {
                    tracing::warn!(%error,"notification signal failed");
                }
            }
            // Only wake for new work, the earliest expiry or compositor shutdown.
            let next = if let Some(at) = deadline {
                match tokio::time::timeout_at(at.into(), rx.recv()).await {
                    Ok(value) => value,
                    Err(_) => continue,
                }
            } else {
                rx.recv().await
            };
            if next.is_none() {
                return Ok(());
            }
        }
    }
}
