use super::{battery, bluetooth, bus, network, Action, Details, Event, Status};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

pub(super) fn run(
    signals: Sender<Event>,
    requests: Receiver<Event>,
    updates: Sender<(u64, Status)>,
    wake: crate::app::Wake,
) {
    let changes = Arc::new(AtomicU8::new(0));
    let mut conn = None;
    let mut details = Details::Closed;
    let mut status = Status::default();
    let mut published = None;
    let mut sequence = 0;
    let mut refresh = 0;
    let mut maintenance = Instant::now();
    loop {
        if Instant::now() >= maintenance {
            maintenance = Instant::now() + Duration::from_secs(30);
            status.battery = battery::read(Path::new("/sys/class/power_supply"));
            if conn.is_none() {
                conn = bus::start(signals.clone(), changes.clone()).ok();
                refresh |= bus::WIFI | bus::BT;
            }
        }
        if refresh & bus::WIFI != 0 || (refresh & bus::APS != 0 && details == Details::Wifi) {
            (status.wifi, status.networks) = conn
                .as_ref()
                .and_then(|c| network::status(c, details == Details::Wifi).ok())
                .unwrap_or_default();
        }
        if refresh & bus::BT != 0 {
            (status.bluetooth, status.devices) = conn
                .as_ref()
                .and_then(|c| bluetooth::status(c, details == Details::Bluetooth).ok())
                .unwrap_or_default();
        }
        refresh = 0;
        if !published
            .as_ref()
            .is_some_and(|(seq, prior)| *seq == sequence && prior == &status)
        {
            if updates.send((sequence, status.clone())).is_err() {
                break;
            }
            published = Some((sequence, status.clone()));
            wake.notify();
        }
        match requests.recv_timeout(maintenance.saturating_duration_since(Instant::now())) {
            Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => (),
            Ok(Event::Disconnected) => {
                conn = None;
                refresh = bus::WIFI | bus::BT;
            }
            Ok(Event::Changed) => refresh = changes.swap(0, Ordering::AcqRel),
            Ok(Event::Details(next)) => {
                details = next;
                if details == Details::Wifi {
                    refresh |= bus::WIFI;
                } else {
                    status.networks.clear();
                }
                if details == Details::Bluetooth {
                    refresh |= bus::BT;
                } else {
                    status.devices.clear();
                }
            }
            Ok(Event::Action(seq, action)) => {
                sequence = seq;
                refresh = if matches!(action, Action::Bluetooth(_) | Action::BluetoothDevice(_, _))
                {
                    bus::BT
                } else {
                    bus::WIFI
                };
                status.error = conn
                    .as_ref()
                    .ok_or_else(|| "System bus unavailable".to_owned())
                    .and_then(|conn| match action {
                        Action::Wifi(on) => network::set(conn, on).map_err(|e| e.to_string()),
                        Action::Bluetooth(on) => {
                            bluetooth::set(conn, on).map_err(|e| e.to_string())
                        }
                        Action::Connect(ssid) => network::connect(&ssid).map_err(|e| e.to_string()),
                        Action::BluetoothDevice(path, on) => {
                            bluetooth::connect(conn, &path, on).map_err(|e| e.to_string())
                        }
                    })
                    .err();
            }
        }
    }
    if let Some(conn) = conn {
        let _ = conn.close();
    }
}
