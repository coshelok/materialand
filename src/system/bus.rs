//! One system-bus connection supplies snapshots and reports changes to the worker.
use super::{bluetooth, network, Event};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU8, Ordering},
    mpsc::Sender,
    Arc,
};
use zbus::{
    blocking::{Connection, MessageIterator},
    message::Type,
    zvariant::OwnedValue,
};

pub(super) type Properties = HashMap<String, OwnedValue>;
pub(super) const WIFI: u8 = 1;
pub(super) const BT: u8 = 2;
pub(super) const APS: u8 = 4;
pub(super) fn properties(
    conn: &Connection,
    service: &str,
    path: &str,
    interface: &str,
) -> zbus::Result<Properties> {
    conn.call_method(
        Some(service),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "GetAll",
        &(interface,),
    )?
    .body()
    .deserialize()
}
pub(super) fn set_bool(
    conn: &Connection,
    service: &str,
    path: &str,
    interface: &str,
    name: &str,
    value: bool,
) -> zbus::Result<()> {
    conn.call_method(
        Some(service),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "Set",
        &(interface, name, zbus::zvariant::Value::from(value)),
    )?;
    Ok(())
}
pub(super) fn start(tx: Sender<Event>, changes: Arc<AtomicU8>) -> zbus::Result<Connection> {
    let conn = Connection::system()?;
    let messages = MessageIterator::from(&conn);
    for service in [network::SERVICE, bluetooth::SERVICE] {
        for rule in [format!("type='signal',sender='{service}'"), format!("type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{service}'")] {
            conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &(rule,))?;
        }
    }
    std::thread::spawn(move || {
        for msg in messages {
            let Ok(msg) = msg else { break };
            if msg.message_type() != Type::Signal {
                continue;
            }
            let header = msg.header();
            let member = header.member().map(|m| m.as_str()).unwrap_or("");
            let path = header.path().map(|p| p.as_str()).unwrap_or("");
            let flags = match member {
                "NameOwnerChanged" => match msg.body().deserialize::<(String, String, String)>() {
                    Ok((name, _, _)) if name == network::SERVICE => WIFI,
                    Ok((name, _, _)) if name == bluetooth::SERVICE => BT,
                    _ => 0,
                },
                "InterfacesAdded" | "InterfacesRemoved" => BT,
                "DeviceAdded" | "DeviceRemoved" => WIFI,
                "AccessPointAdded" | "AccessPointRemoved" => APS,
                "PropertiesChanged" => {
                    let Ok((iface, props, invalid)) = msg
                        .body()
                        .deserialize::<(String, Properties, Vec<String>)>()
                    else {
                        continue;
                    };
                    let relevant = |names: &[&str]| {
                        names.iter().any(|name| {
                            props.contains_key(*name) || invalid.iter().any(|k| k == name)
                        })
                    };
                    if path.starts_with(network::ROOT) {
                        if iface.ends_with(".AccessPoint") {
                            APS
                        } else if relevant(&[
                            "WirelessEnabled",
                            "ActiveConnection",
                            "ActiveAccessPoint",
                            "Id",
                            "Devices",
                        ]) {
                            WIFI
                        } else if relevant(&["AccessPoints"]) {
                            APS
                        } else {
                            0
                        }
                    } else if iface.starts_with("org.bluez.")
                        && relevant(&["Alias", "Name", "Paired", "Connected", "Powered"])
                    {
                        BT
                    } else {
                        0
                    }
                }
                _ => 0,
            };
            if flags != 0
                && changes.fetch_or(flags, Ordering::AcqRel) == 0
                && tx.send(Event::Changed).is_err()
            {
                return;
            }
        }
        let _ = tx.send(Event::Disconnected);
    });
    Ok(conn)
}
