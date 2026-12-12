//! NetworkManager reports radio and connection state; AP properties are read on demand.
use super::{bus, command::run, Radio, WifiNetwork};
use std::{io, time::Duration};
use zbus::{blocking::Connection, zvariant::OwnedObjectPath};
pub(super) const SERVICE: &str = "org.freedesktop.NetworkManager";
pub(super) const ROOT: &str = "/org/freedesktop/NetworkManager";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";

pub(super) fn status(conn: &Connection, details: bool) -> zbus::Result<(Radio, Vec<WifiNetwork>)> {
    let root = bus::properties(conn, SERVICE, ROOT, SERVICE)?;
    let enabled = root
        .get("WirelessEnabled")
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false);
    let paths: Vec<OwnedObjectPath> = conn
        .call_method(Some(SERVICE), ROOT, Some(SERVICE), "GetDevices", &())?
        .body()
        .deserialize()?;
    let mut available = false;
    let mut label = None;
    let mut networks = Vec::new();
    for path in paths {
        let Ok(device) = bus::properties(conn, SERVICE, &path, DEVICE) else {
            continue;
        };
        if device.get("DeviceType").and_then(|v| u32::try_from(v).ok()) != Some(2) {
            continue;
        }
        available = true;
        if !enabled {
            continue;
        }
        if let Some(active) = device
            .get("ActiveConnection")
            .and_then(|v| <&zbus::zvariant::ObjectPath>::try_from(v).ok())
            .filter(|p| p.as_str() != "/")
        {
            if let Ok(props) = bus::properties(
                conn,
                SERVICE,
                active,
                "org.freedesktop.NetworkManager.Connection.Active",
            ) {
                if let Some(name) = props.get("Id").and_then(|v| <&str>::try_from(v).ok()) {
                    label = Some(name.to_owned());
                }
            }
        }
        if !details {
            continue;
        }
        let Ok(mut wireless) = bus::properties(conn, SERVICE, &path, WIRELESS) else {
            continue;
        };
        let aps = wireless
            .remove("AccessPoints")
            .and_then(|v| Vec::<OwnedObjectPath>::try_from(v).ok())
            .unwrap_or_default();
        let active = wireless
            .get("ActiveAccessPoint")
            .and_then(|v| <&zbus::zvariant::ObjectPath>::try_from(v).ok());
        for ap in aps {
            let Ok(mut props) = bus::properties(
                conn,
                SERVICE,
                &ap,
                "org.freedesktop.NetworkManager.AccessPoint",
            ) else {
                continue;
            };
            let Some(ssid) = props
                .remove("Ssid")
                .and_then(|v| Vec::<u8>::try_from(v).ok())
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let flags = |key| {
                props
                    .get(key)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(0)
            };
            networks.push(WifiNetwork {
                ssid: String::from_utf8_lossy(&ssid).into_owned(),
                signal: props
                    .get("Strength")
                    .and_then(|v| u8::try_from(v).ok())
                    .unwrap_or(0),
                secure: flags("Flags") & 1 != 0 || flags("WpaFlags") != 0 || flags("RsnFlags") != 0,
                active: active.is_some_and(|p| p.as_str() == ap.as_str()),
            });
        }
    }
    rank_networks(&mut networks);
    let radio = if available {
        Radio {
            available,
            enabled,
            label: label.unwrap_or_else(|| if enabled { "Not connected" } else { "Off" }.into()),
            busy: false,
        }
    } else {
        Radio::default()
    };
    Ok((radio, networks))
}
pub(super) fn set(conn: &Connection, enabled: bool) -> zbus::Result<()> {
    bus::set_bool(conn, SERVICE, ROOT, SERVICE, "WirelessEnabled", enabled)
}
pub(super) fn connect(ssid: &str) -> io::Result<()> {
    run(
        "nmcli",
        &["--wait", "8", "device", "wifi", "connect", ssid],
        Duration::from_secs(10),
    )
    .map(|_| ())
}

fn rank_networks(networks: &mut Vec<WifiNetwork>) {
    networks.sort_by_key(|n| (!n.active, std::cmp::Reverse(n.signal)));
    let mut seen = std::collections::HashSet::new();
    networks.retain(|n| seen.insert(n.ssid.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn active_ap_wins_and_duplicate_ssids_keep_the_best_signal() {
        let ap = |ssid: &str, signal, active| WifiNetwork {
            ssid: ssid.into(),
            signal,
            active,
            secure: true,
        };
        let mut aps = vec![
            ap("Home:wifi", 98, false),
            ap("Other", 20, false),
            ap("Other", 70, false),
            ap("Home:wifi", 38, true),
        ];
        rank_networks(&mut aps);
        assert_eq!(aps, [ap("Home:wifi", 38, true), ap("Other", 70, false)]);
    }
}
