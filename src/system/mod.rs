//! System service work is isolated from rendering and never reports optimistic state.
pub mod audio;
mod battery;
mod bluetooth;
mod bus;
mod command;
pub mod media;
mod network;
mod worker;
use std::sync::mpsc::{self, Receiver, Sender};
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Radio {
    pub available: bool,
    pub enabled: bool,
    pub label: String,
    pub busy: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub path: String,
    pub name: String,
    pub connected: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub active: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub battery: Option<Battery>,
    pub wifi: Radio,
    pub bluetooth: Radio,
    pub networks: Vec<WifiNetwork>,
    pub devices: Vec<BluetoothDevice>,
    pub error: Option<String>,
}
#[derive(Clone, Debug)]
pub enum Action {
    Wifi(bool),
    Bluetooth(bool),
    Connect(String),
    BluetoothDevice(String, bool),
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Details {
    #[default]
    Closed,
    Wifi,
    Bluetooth,
}
enum Event {
    Action(u64, Action),
    Details(Details),
    Changed,
    Disconnected,
    Stop,
}
struct Requests(Sender<Event>);
impl Drop for Requests {
    fn drop(&mut self) {
        let _ = self.0.send(Event::Stop);
    }
}
#[derive(Default)]
pub struct Services {
    pub status: Status,
    pub audio: audio::Audio,
    pub media: media::Media,
    tx: Option<Requests>,
    details: Details,
    rx: Option<Receiver<(u64, Status)>>,
    sequence: u64,
    pending: Option<(u64, bool)>,
}
impl Services {
    pub fn start(wake: crate::app::Wake) -> Self {
        let (tx, requests) = mpsc::channel();
        let (updates, rx) = mpsc::channel();
        let signals = tx.clone();
        let audio = audio::Audio::new(wake.clone());
        std::thread::spawn(move || worker::run(signals, requests, updates, wake));
        Self {
            audio,
            tx: Some(Requests(tx)),
            rx: Some(rx),
            ..Default::default()
        }
    }
    pub fn set_details(&mut self, details: Details) {
        if self.details != details {
            self.details = details;
            if let Some(tx) = &self.tx {
                let _ = tx.0.send(Event::Details(details));
            }
        }
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = &self.rx {
            while let Ok((completed, mut status)) = rx.try_recv() {
                if self
                    .pending
                    .is_some_and(|(sequence, _)| completed >= sequence)
                {
                    self.pending = None;
                }
                if let Some((_, bluetooth)) = self.pending {
                    status.wifi.busy = !bluetooth;
                    status.bluetooth.busy = bluetooth;
                    status.error = None;
                }
                changed |= self.status != status;
                self.status = status;
            }
        }
        changed
    }
    pub fn request(&mut self, action: Action) {
        if self.pending.is_some() {
            return;
        }
        let sequence = self.sequence.wrapping_add(1);
        let bluetooth = matches!(action, Action::Bluetooth(_) | Action::BluetoothDevice(_, _));
        if self
            .tx
            .as_ref()
            .is_some_and(|tx| tx.0.send(Event::Action(sequence, action)).is_ok())
        {
            self.sequence = sequence;
            self.pending = Some((sequence, bluetooth));
            self.status.wifi.busy = !bluetooth;
            self.status.bluetooth.busy = bluetooth;
            self.status.error = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_poll_cannot_acknowledge_a_radio_request_and_failure_restores_actual_state() {
        let (commands, requests) = mpsc::channel();
        let (updates, results) = mpsc::sync_channel(1);
        let mut services = Services {
            tx: Some(Requests(commands)),
            rx: Some(results),
            ..Default::default()
        };
        services.status.wifi = Radio {
            available: true,
            enabled: false,
            label: "Off".into(),
            busy: false,
        };
        services.request(Action::Wifi(true));
        let Event::Action(sequence, _) = requests.try_recv().unwrap() else {
            panic!("expected action")
        };
        assert!(services.status.wifi.busy);
        assert!(!services.status.wifi.enabled);
        updates.send((0, Status::default())).unwrap();
        services.poll();
        assert!(services.status.wifi.busy);
        let mut failed = Status {
            error: Some("Permission denied".into()),
            ..Default::default()
        };
        failed.wifi.available = true;
        updates.send((sequence, failed)).unwrap();
        services.poll();
        assert!(!services.status.wifi.busy);
        assert!(!services.status.wifi.enabled);
        assert_eq!(services.status.error.as_deref(), Some("Permission denied"));
    }
}
