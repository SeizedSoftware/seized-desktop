//! The battery, the brightness of the screen, and ending the session.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use desktop_core::desk::{Battery, Leave};
use zbus::blocking::Connection;

use crate::bus::{proxy, system};

const LOGIN: &str = "org.freedesktop.login1";
const BATTERIES: &str = "/sys/class/power_supply";
const SCREENS: &str = "/sys/class/backlight";

/// `None` on a computer without one.
pub fn battery() -> Option<Battery> {
    battery_in(Path::new(BATTERIES))
}

/// Takes all batteries together, as some laptops have two.
fn battery_in(folder: &Path) -> Option<Battery> {
    let mut all = Filling::default();
    let mut shares = Vec::new();
    let mut is_charging = false;
    for device in fs::read_dir(folder).ok()?.flatten().map(|one| one.path()) {
        let text = |name| fs::read_to_string(device.join(name)).ok();
        let is = |name, wanted| text(name).is_some_and(|text| text.trim() == wanted);
        // That of a mouse is not the computer's.
        if !is("type", "Battery") || is("scope", "Device") {
            continue;
        }
        is_charging |= is("status", "Charging");
        let number = |name| text(name)?.trim().parse::<f64>().ok();
        shares.extend(number("capacity"));
        let pair = |one, other| number(one).or_else(|| number(other));
        all.now += pair("energy_now", "charge_now").unwrap_or_default();
        all.full += pair("energy_full", "charge_full").unwrap_or_default();
        // Negative on some while it empties.
        all.rate += pair("power_now", "current_now").unwrap_or_default().abs();
    }
    if shares.is_empty() && all.full <= 0.0 {
        return None;
    }
    let level = if all.full > 0.0 {
        all.now / all.full
    } else {
        shares.iter().sum::<f64>() / shares.len().max(1) as f64 / 100.0
    };
    Some(Battery {
        level: level.clamp(0.0, 1.0) as f32,
        is_charging,
        left: all.left(is_charging),
    })
}

#[derive(Default)]
struct Filling {
    now: f64,
    full: f64,
    /// Each hour.
    rate: f64,
}

impl Filling {
    fn left(&self, is_charging: bool) -> Option<Duration> {
        /// A longer time comes from a battery that is hardly used.
        const LONGEST: f64 = 48.0;
        let amount = if is_charging {
            self.full - self.now
        } else {
            self.now
        };
        let hours = amount / self.rate;
        let is_sensible = self.rate > 0.0 && hours > 0.0 && hours < LONGEST;
        is_sensible.then(|| Duration::from_secs_f64(hours * 3600.0))
    }
}

/// From 0 to 1. `None` for a screen that cannot be dimmed from here.
pub fn brightness() -> Option<f32> {
    let (_, now, most) = screen()?;
    Some((f64::from(now) / f64::from(most)) as f32)
}

/// Its name, its brightness and the most it can have.
fn screen() -> Option<(String, u32, u32)> {
    let folder: PathBuf = fs::read_dir(SCREENS).ok()?.flatten().next()?.path();
    let number = |name| -> Option<u32> {
        let text = fs::read_to_string(folder.join(name)).ok()?;
        text.trim().parse().ok()
    };
    let name = folder.file_name()?.to_str()?.to_owned();
    Some((
        name,
        number("brightness")?,
        number("max_brightness")?.max(1),
    ))
}

pub fn set_brightness(level: f32) {
    let set = || {
        let (name, _, most) = screen()?;
        // Completely dark cannot be undone by looking for the slider.
        let level = (f64::from(level.clamp(0.02, 1.0)) * f64::from(most)).round() as u32;
        let session = session()?;
        session
            .call_method("SetBrightness", &("backlight", name.as_str(), level.max(1)))
            .ok()
    };
    // The slider goes back to what it was when this is refused.
    let _ = set();
}

fn session() -> Option<zbus::blocking::Proxy<'static>> {
    let path = "/org/freedesktop/login1/session/auto";
    proxy(system()?, LOGIN, path, "org.freedesktop.login1.Session")
}

/// Ends or pauses the session.
pub fn leave(how: Leave) -> Result<(), String> {
    let manager = || {
        let path = "/org/freedesktop/login1";
        proxy(system()?, LOGIN, path, "org.freedesktop.login1.Manager")
    };
    let missing = || "The system does not answer".to_owned();
    let result = match how {
        Leave::Lock => session().ok_or_else(missing)?.call_method("Lock", &()),
        Leave::LogOut => {
            if ask_cosmic_to_log_out() {
                return Ok(());
            }
            session().ok_or_else(missing)?.call_method("Terminate", &())
        }
        Leave::Suspend | Leave::Restart | Leave::PowerOff => {
            let name = match how {
                Leave::Suspend => "Suspend",
                Leave::Restart => "Reboot",
                _ => "PowerOff",
            };
            // `true` lets it ask for a password when others are logged in.
            manager().ok_or_else(missing)?.call_method(name, &(true,))
        }
    };
    result.map(drop).map_err(|error| error.to_string())
}

/// Closes what COSMIC started first, when this is a COSMIC session.
fn ask_cosmic_to_log_out() -> bool {
    let name = "com.system76.CosmicSession";
    let path = "/com/system76/CosmicSession";
    let ask = || {
        let bus = Connection::session().ok()?;
        proxy(&bus, name, path, name)?.call_method("Exit", &()).ok()
    };
    ask().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_batteries_count_as_one() {
        let folder = std::env::temp_dir().join(format!("desktop-power-{}", std::process::id()));
        let write = |device: &str, files: &[(&str, &str)]| {
            fs::create_dir_all(folder.join(device)).unwrap();
            for (name, content) in files {
                fs::write(folder.join(device).join(name), format!("{content}\n")).unwrap();
            }
        };
        fs::create_dir_all(&folder).unwrap();
        write("AC", &[("type", "Mains")]);
        write(
            "mouse",
            &[("type", "Battery"), ("scope", "Device"), ("capacity", "3")],
        );
        assert_eq!(battery_in(&folder), None);
        let battery = |now: &'static str, rate: &'static str| {
            [
                ("type", "Battery"),
                ("status", "Discharging"),
                ("capacity", "50"),
                ("energy_now", now),
                ("energy_full", "100"),
                ("power_now", rate),
            ]
        };
        write("BAT0", &battery("50", "-25"));
        write("BAT1", &battery("100", "0"));
        let both = battery_in(&folder).unwrap();
        assert_eq!(both.level, 0.75);
        assert_eq!(both.left, Some(Duration::from_secs(6 * 3600)));
        write("BAT0", &[("status", "Charging")]);
        let both = battery_in(&folder).unwrap();
        assert_eq!(both.left, Some(Duration::from_secs(2 * 3600)));
        assert!(both.is_charging);
        fs::remove_dir_all(folder).unwrap();
    }
}
