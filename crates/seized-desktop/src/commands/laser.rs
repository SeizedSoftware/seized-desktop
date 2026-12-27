//! The laser pointer, on and off. It runs as its own program, so a second
//! start turns it off again.

use desktop_capture::{Capturer, Monitor, Pointer, follow_pointer};
use desktop_core::config::{Config, LaserScreens};
use desktop_ui::laser::{self, Look, Screen, Spot};
use std::{
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use crate::{
    cli::LaserSwitch,
    control::{self, Listener},
    error::Error,
    single::Lock,
};

/// Names its socket and its lock.
const LASER: &str = "seized-desktop-laser";

pub fn run(switch: Option<LaserSwitch>) -> Result<(), Error> {
    let running = Lock::claim(LASER)?.is_none();
    match (switch, running) {
        (Some(LaserSwitch::On), true) | (Some(LaserSwitch::Off), false) => Ok(()),
        (None | Some(LaserSwitch::Off), true) => {
            control::send(LASER);
            Ok(())
        }
        (None | Some(LaserSwitch::On), false) => show(),
    }
}

/// Whether the laser shows now.
pub fn is_on() -> bool {
    matches!(Lock::claim(LASER), Ok(None))
}

/// Turns it on or off from another window, as a program of its own.
pub fn switch(on: bool) -> Result<(), String> {
    if !on {
        control::send(LASER);
        return wait(false);
    }
    if is_on() {
        return Ok(());
    }
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    Command::new(program)
        .args(["laser", "on"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("Could not start the laser pointer: {error}"))?;
    wait(true)
}

fn wait(on: bool) -> Result<(), String> {
    for _ in 0..40 {
        if is_on() == on {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(if on {
        "The laser pointer did not start".into()
    } else {
        "The laser pointer did not stop".into()
    })
}

fn show() -> Result<(), Error> {
    let Some(_lock) = Lock::claim(LASER)? else {
        return Ok(());
    };
    // A second start ends this one; the system takes the surfaces away.
    let _listener = Listener::start(LASER, || std::process::exit(0))?;
    let settings = Config::load()?.laser;
    let monitors = chosen(Capturer::connect()?.monitors(), settings.screens);
    let names: Vec<String> = monitors
        .iter()
        .map(|monitor| monitor.name.clone())
        .collect();
    let pointer = follow_pointer(&names)?;
    let screens = monitors
        .iter()
        .map(|monitor| Screen {
            name: monitor.name.clone(),
            scale: monitor.scale() as f32,
        })
        .collect();
    let look = Look {
        rgb: settings.color.rgb(),
        size: settings.size.clamp(6, 64) as f32,
        trail: settings.trail,
    };
    Ok(laser::show(screens, spots(pointer), look)?)
}

/// The built-in screen counts as the main one; without one, the first.
fn chosen(monitors: Vec<Monitor>, screens: LaserScreens) -> Vec<Monitor> {
    if screens == LaserScreens::All {
        return monitors;
    }
    let built_in = monitors
        .iter()
        .position(|monitor| {
            ["eDP", "LVDS", "DSI"]
                .iter()
                .any(|kind| monitor.name.starts_with(kind))
        })
        .unwrap_or(0);
    monitors.into_iter().skip(built_in).take(1).collect()
}

/// The window knows nothing of the capture crate.
fn spots(pointer: mpsc::Receiver<Pointer>) -> mpsc::Receiver<Spot> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for position in pointer {
            let spot = match position {
                Pointer::At { monitor, x, y } => Spot::At { monitor, x, y },
                Pointer::Left { monitor } => Spot::Left { monitor },
            };
            if sender.send(spot).is_err() {
                return;
            }
        }
    });
    receiver
}

#[cfg(test)]
mod tests {
    use desktop_core::{Rect, Size};

    use super::*;

    fn monitor(name: &str) -> Monitor {
        Monitor {
            name: name.into(),
            area: Rect::new(0, 0, 1, 1),
            resolution: Size::new(1, 1),
        }
    }

    #[test]
    fn the_main_screen_is_the_built_in_one() {
        let names = |list: Vec<Monitor>| {
            list.into_iter()
                .map(|monitor| monitor.name)
                .collect::<Vec<_>>()
        };
        let both = || vec![monitor("HDMI-A-1"), monitor("eDP-1")];
        assert_eq!(names(chosen(both(), LaserScreens::Main)), ["eDP-1"]);
        assert_eq!(
            names(chosen(both(), LaserScreens::All)),
            ["HDMI-A-1", "eDP-1"]
        );
        assert_eq!(
            names(chosen(
                vec![monitor("DP-2"), monitor("DP-3")],
                LaserScreens::Main
            )),
            ["DP-2"]
        );
    }
}
