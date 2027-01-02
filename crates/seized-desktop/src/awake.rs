//! Keeps the screen on for a while, with a program in the background that ends
//! by itself.

use std::{
    fs,
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::{
    bus,
    control::{self, Listener},
    error::Error,
    helper,
    single::{Lock, runtime_folder},
};

pub const HELPER_COMMAND: &str = "stay-awake";

/// Names its socket and its lock.
const HELPER: &str = "seized-desktop-awake";

/// How long it will still be. `None` when the screen may go off.
pub fn left() -> Option<Duration> {
    let until = fs::read_to_string(file()).ok()?;
    let until = UNIX_EPOCH + Duration::from_secs(until.trim().parse().ok()?);
    let left = until.duration_since(SystemTime::now()).ok()?;
    // After a crash, the file is still there but nobody has the lock.
    matches!(Lock::claim(HELPER), Ok(None)).then_some(left)
}

/// Replaces what was set before.
pub fn start(time: Duration) -> Result<(), Error> {
    stop()?;
    helper::start(&[HELPER_COMMAND, &time.as_secs().to_string()]).map_err(Error::Awake)?;
    // Until the desktop has agreed.
    for _ in 0..60 {
        thread::sleep(Duration::from_millis(50));
        if left().is_some() {
            return Ok(());
        }
    }
    Err(Error::NotAwake)
}

pub fn stop() -> Result<(), Error> {
    if !control::send(HELPER, "stop") {
        return Ok(());
    }
    for _ in 0..60 {
        if Lock::claim(HELPER)?.is_some() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(Error::HelperStays)
}

/// The helper itself.
pub fn stay(seconds: u64) -> Result<(), Error> {
    let Some(_lock) = Lock::claim(HELPER)? else {
        return Ok(());
    };
    let time = Duration::from_secs(seconds);
    let _screen = bus::keep_screen_on("Kept on by the user").map_err(Error::Awake)?;
    let (stop, stopped) = mpsc::channel();
    let _listener = Listener::start(HELPER, move |_, _| {
        let _ = stop.send(());
    })?;
    let until = SystemTime::now() + time;
    let until = until.duration_since(UNIX_EPOCH).unwrap_or_default();
    fs::write(file(), until.as_secs().to_string()).map_err(Error::Awake)?;
    let _ = stopped.recv_timeout(time);
    fs::remove_file(file()).map_err(Error::Awake)
}

fn file() -> PathBuf {
    runtime_folder().join("seized-desktop-awake")
}
