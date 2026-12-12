//! BlueZ owns adapter power, pairing, connection state and device names.
use super::{bus, BluetoothDevice, Radio};
use zbus::{blocking::Connection, fdo::ManagedObjects};
pub(super) const SERVICE: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
fn managed(conn: &Connection) -> zbus::Result<ManagedObjects> {
    conn.call_method(
        Some(SERVICE),
        "/",
        Some("org.freedesktop.DBus.ObjectManager"),
        "GetManagedObjects",
        &(),
    )?
    .body()
    .deserialize()
}
fn decode(objects: ManagedObjects, details: bool) -> (Radio, Vec<BluetoothDevice>) {
    let mut radio = Radio::default();
    let mut devices = Vec::new();
    let mut count = 0;
    for (path, interfaces) in objects {
        if let Some(props) = interfaces.get(ADAPTER) {
            radio.available = true;
            radio.enabled |= props
                .get("Powered")
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or(false);
        }
        if let Some(props) = interfaces.get(DEVICE) {
            let flag = |name| {
                props
                    .get(name)
                    .and_then(|v| bool::try_from(v).ok())
                    .unwrap_or(false)
            };
            if !flag("Paired") {
                continue;
            }
            let connected = flag("Connected");
            count += usize::from(connected);
            if details {
                let name = props
                    .get("Alias")
                    .or_else(|| props.get("Name"))
                    .and_then(|v| <&str>::try_from(v).ok())
                    .unwrap_or("Bluetooth device");
                devices.push(BluetoothDevice {
                    path: path.to_string(),
                    name: name.into(),
                    connected,
                });
            }
        }
    }
    if radio.available {
        radio.label = if !radio.enabled {
            "Off".into()
        } else if count > 0 {
            format!("{count} connected")
        } else {
            "On".into()
        };
    }
    devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| a.name.cmp(&b.name))
    });
    (radio, devices)
}
pub(super) fn status(
    conn: &Connection,
    details: bool,
) -> zbus::Result<(Radio, Vec<BluetoothDevice>)> {
    Ok(decode(managed(conn)?, details))
}
pub(super) fn set(conn: &Connection, enabled: bool) -> zbus::Result<()> {
    let mut found = false;
    for (path, interfaces) in managed(conn)? {
        if interfaces.contains_key(ADAPTER) {
            bus::set_bool(conn, SERVICE, &path, ADAPTER, "Powered", enabled)?;
            found = true;
        }
    }
    if found {
        Ok(())
    } else {
        Err(zbus::Error::Failure("No Bluetooth adapter".into()))
    }
}
pub(super) fn connect(conn: &Connection, path: &str, on: bool) -> zbus::Result<()> {
    conn.call_method(
        Some(SERVICE),
        path,
        Some(DEVICE),
        if on { "Connect" } else { "Disconnect" },
        &(),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    #[test]
    fn paired_devices_are_only_listed_in_the_panel_and_arbitrary_adapters_work() {
        let mut objects = ManagedObjects::new();
        objects.insert(
            "/org/bluez/hci3".try_into().unwrap(),
            HashMap::from([(
                ADAPTER.try_into().unwrap(),
                HashMap::from([("Powered".into(), true.into())]),
            )]),
        );
        for (path, paired) in [
            ("/org/bluez/hci3/dev_AA", true),
            ("/org/bluez/hci3/dev_BB", false),
        ] {
            let props = HashMap::from([
                ("Connected".into(), true.into()),
                ("Paired".into(), paired.into()),
                (
                    "Alias".into(),
                    zbus::zvariant::Str::from("Headphones").into(),
                ),
            ]);
            objects.insert(
                path.try_into().unwrap(),
                HashMap::from([(DEVICE.try_into().unwrap(), props)]),
            );
        }
        let (radio, hidden) = decode(objects.clone(), false);
        assert_eq!(radio.label, "1 connected");
        assert!(hidden.is_empty());
        let (detail, devices) = decode(objects, true);
        assert_eq!(radio, detail);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].name, "Headphones");
        assert_eq!(devices[0].path, "/org/bluez/hci3/dev_AA");
    }
}
