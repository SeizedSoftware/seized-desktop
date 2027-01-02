//! The shell, on and off.

use crate::{autostart, cli::ShellSwitch, error::Error, shell::watch};

pub fn run(switch: Option<ShellSwitch>) -> Result<(), Error> {
    match switch {
        None => watch::start(),
        Some(ShellSwitch::On) => turn_on(),
        Some(ShellSwitch::Off) => turn_off(),
    }
}

/// Now, and each time the user logs in.
pub fn turn_on() -> Result<(), Error> {
    watch::start()?;
    autostart::SHELL
        .enable(watch::WATCH_COMMAND)
        .map_err(Error::Autostart)
}

pub fn turn_off() -> Result<(), Error> {
    autostart::SHELL.disable().map_err(Error::Autostart)?;
    watch::stop()
}
