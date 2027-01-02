//! The network, through NetworkManager.

use std::collections::{HashMap, HashSet};

use desktop_core::desk::{AccessPoint, Network};
use zbus::{
    blocking::Proxy,
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
};

use crate::bus::{proxy, system};

const NAME: &str = "org.freedesktop.NetworkManager";
const PATH: &str = "/org/freedesktop/NetworkManager";
const SETTINGS: &str = "/org/freedesktop/NetworkManager/Settings";
const WIFI: u32 = 2;
/// There is no active connection, or no access point.
const NOTHING: &str = "/";

fn object<'a>(path: &'a str, interface: &'a str) -> Option<Proxy<'a>> {
    proxy(system()?, NAME, path, interface)
}

pub fn now() -> Network {
    let read = || {
        let manager = object(PATH, NAME)?;
        let kind: String = manager.get_property("PrimaryConnectionType").ok()?;
        Some(match kind.as_str() {
            "" => Network::Offline,
            "802-11-wireless" => {
                let point = current(&wireless()?)?;
                Network::Wireless {
                    name: point.name,
                    strength: point.strength,
                }
            }
            _ => Network::Wired,
        })
    };
    read().unwrap_or_default()
}

/// The wireless card, by its path. `None` without one.
fn wireless() -> Option<String> {
    let devices: Vec<OwnedObjectPath> = object(PATH, NAME)?.call("GetDevices", &()).ok()?;
    let is_wireless = |path: &OwnedObjectPath| {
        let device = object(path.as_str(), "org.freedesktop.NetworkManager.Device");
        device.is_some_and(|device| device.get_property("DeviceType").ok() == Some(WIFI))
    };
    let found = devices.into_iter().find(is_wireless);
    found.map(|path| path.as_str().to_owned())
}

fn card(path: &str) -> Option<Proxy<'_>> {
    object(path, "org.freedesktop.NetworkManager.Device.Wireless")
}

fn current(device: &str) -> Option<AccessPoint> {
    let path: OwnedObjectPath = card(device)?.get_property("ActiveAccessPoint").ok()?;
    (path.as_str() != NOTHING).then(|| point(path.as_str()))?
}

fn point(path: &str) -> Option<AccessPoint> {
    let point = object(path, "org.freedesktop.NetworkManager.AccessPoint")?;
    let name: Vec<u8> = point.get_property("Ssid").ok()?;
    let flags = |which| point.get_property::<u32>(which).unwrap_or_default();
    Some(AccessPoint {
        name: String::from_utf8_lossy(&name).into_owned(),
        strength: point.get_property("Strength").unwrap_or_default(),
        is_open: flags("WpaFlags") == 0 && flags("RsnFlags") == 0 && flags("Flags") & 1 == 0,
        is_connected: false,
        is_known: false,
    })
}

/// Whether the wireless card is on. `None` without one.
pub fn is_wireless_on() -> Option<bool> {
    wireless()?;
    object(PATH, NAME)?.get_property("WirelessEnabled").ok()
}

pub fn turn_wireless(on: bool) -> Result<(), String> {
    let manager = object(PATH, NAME).ok_or("NetworkManager is not running")?;
    manager
        .set_property("WirelessEnabled", on)
        .map_err(|error| error.to_string())
}

/// The networks in reach, the one in use first and then by strength.
pub fn in_reach() -> Vec<AccessPoint> {
    let read = || {
        let device = wireless()?;
        let current = current(&device).map(|one| one.name);
        let known: HashSet<String> = known().into_iter().map(|(name, _)| name).collect();
        let paths: Vec<OwnedObjectPath> = card(&device)?.call("GetAllAccessPoints", &()).ok()?;
        let points = paths.iter().filter_map(|path| point(path.as_str()));
        let points = points.map(|one| AccessPoint {
            is_connected: current.as_ref() == Some(&one.name),
            is_known: known.contains(&one.name),
            ..one
        });
        Some(sorted(points.collect()))
    };
    read().unwrap_or_default()
}

/// One line for each name: a network often has several access points.
fn sorted(mut points: Vec<AccessPoint>) -> Vec<AccessPoint> {
    points.retain(|one| !one.name.is_empty());
    points.sort_by_key(|one| (!one.is_connected, u8::MAX - one.strength));
    let mut seen = HashSet::new();
    points.retain(|one| seen.insert(one.name.clone()));
    points
}

/// Asks the card to look around. The result shows in the next list.
pub fn scan() {
    let device = wireless();
    if let Some(card) = device.as_deref().and_then(card) {
        // Refused when it just looked, which is as good.
        let _ = card.call_method("RequestScan", &(HashMap::<&str, Value<'_>>::new(),));
    }
}

/// The networks the computer has been on, with their settings' paths.
fn known() -> Vec<(String, OwnedObjectPath)> {
    type Settings = HashMap<String, HashMap<String, OwnedValue>>;
    let read = || {
        let settings = object(SETTINGS, "org.freedesktop.NetworkManager.Settings")?;
        let all: Vec<OwnedObjectPath> = settings.call("ListConnections", &()).ok()?;
        let named = all.into_iter().filter_map(|path| {
            let interface = "org.freedesktop.NetworkManager.Settings.Connection";
            let about: Settings = object(path.as_str(), interface)?
                .call("GetSettings", &())
                .ok()?;
            let name = about.get("802-11-wireless")?.get("ssid")?;
            let name = Vec::<u8>::try_from(name.try_clone().ok()?).ok()?;
            Some((String::from_utf8_lossy(&name).into_owned(), path))
        });
        Some(named.collect())
    };
    read().unwrap_or_default()
}

/// Joins a network. One the computer does not know needs its password, unless
/// it is open.
pub fn join(name: &str, password: Option<&str>) -> Result<(), String> {
    let gone = || format!("{name} is no longer in reach");
    let device = wireless().ok_or("There is no wireless card")?;
    let manager = object(PATH, NAME).ok_or("NetworkManager is not running")?;
    let paths: Vec<OwnedObjectPath> = card(&device)
        .ok_or_else(gone)?
        .call("GetAllAccessPoints", &())
        .map_err(|error| error.to_string())?;
    let found = paths
        .iter()
        .filter_map(|path| Some((path, point(path.as_str())?)))
        .filter(|(_, one)| one.name == name)
        .max_by_key(|(_, one)| one.strength);
    let (path, _) = found.ok_or_else(gone)?;
    let device = ObjectPath::try_from(device.as_str()).map_err(|error| error.to_string())?;
    let known = known().into_iter().find(|(other, _)| other == name);
    let result = match (known, password) {
        (Some((_, connection)), None) => {
            manager.call_method("ActivateConnection", &(&connection, &device, path))
        }
        (_, password) => {
            let mut about: HashMap<&str, HashMap<&str, Value<'_>>> = HashMap::new();
            if let Some(password) = password {
                let security = HashMap::from([
                    ("key-mgmt", Value::from("wpa-psk")),
                    ("psk", Value::from(password)),
                ]);
                about.insert("802-11-wireless-security", security);
            }
            manager.call_method("AddAndActivateConnection", &(about, &device, path))
        }
    };
    result.map(drop).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_network_shows_once_and_the_one_in_use_first() {
        let point = |name: &str, strength, is_connected| AccessPoint {
            name: name.into(),
            strength,
            is_open: false,
            is_connected,
            is_known: false,
        };
        let sorted = sorted(vec![
            point("cafe", 90, false),
            point("home", 40, true),
            point("home", 60, true),
            point("", 99, false),
            point("cafe", 20, false),
        ]);
        let short: Vec<_> = sorted
            .iter()
            .map(|one| (one.name.as_str(), one.strength))
            .collect();
        assert_eq!(short, [("home", 60), ("cafe", 90)]);
    }
}
