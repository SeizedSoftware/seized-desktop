//! "Seized Desktop" on the login screen: a COSMIC session in which our shell
//! is there from the start.
//!
//! COSMIC's own session program still starts and looks after its compositor,
//! its settings and its background, so nothing of that is ours to keep up. The
//! session called COSMIC stays as it was, and is the way back.

use std::{
    ffi::OsString,
    fs,
    os::unix::ffi::OsStringExt,
    process::{Child, Command},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    autostart,
    error::Error,
    helper, meters,
    shell::watch::{self, WATCH_COMMAND},
};

pub const SESSION_COMMAND: &str = "session";

/// How COSMIC starts, as its own entry on the login screen does it.
const COSMIC: &str = "start-cosmic";
/// Part of every COSMIC session, and started once the desktop is there.
const EARLY: &str = "cosmic-bg";
/// The desktop is there within this time. Without it there is no shell, and
/// COSMIC's panel comes back.
const PATIENCE: Duration = Duration::from_secs(60);

type Variables = Vec<(OsString, OsString)>;

/// Runs the whole session, until the user logs out.
pub fn run() -> Result<(), Error> {
    // Before COSMIC starts, so its panel does not show itself first.
    watch::panel(false)?;
    let result = session();
    watch::panel(true)?;
    result
}

fn session() -> Result<(), Error> {
    let mut cosmic = Command::new(COSMIC).spawn().map_err(Error::Session)?;
    let has_ended = Arc::new(AtomicBool::new(false));
    let shell = thread::spawn({
        let (id, has_ended) = (cosmic.id(), Arc::clone(&has_ended));
        move || start_shell(id, &has_ended)
    });
    let ended = cosmic.wait().map_err(Error::Session);
    has_ended.store(true, Ordering::SeqCst);
    if let Ok(Some(mut shell)) = shell.join() {
        // It notices that the desktop is gone.
        shell.wait().map_err(Error::Shell)?;
    }
    ended.map(drop)
}

/// Starts the shell as if COSMIC did it, as only what COSMIC starts knows
/// where the desktop is.
fn start_shell(session: u32, has_ended: &AtomicBool) -> Option<Child> {
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until && !has_ended.load(Ordering::SeqCst) {
        if let Some(variables) = desktop_of(session) {
            let mut shell = helper::command(&[WATCH_COMMAND]).ok()?;
            shell.env_clear().envs(variables);
            match shell.spawn() {
                Ok(shell) => return Some(shell),
                Err(error) => {
                    eprintln!("seized-desktop: could not start the shell: {error}");
                    break;
                }
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    // The user gets a bar, whatever went wrong.
    if let Err(error) = watch::panel(true) {
        eprintln!("seized-desktop: {error}");
    }
    None
}

/// The environment of a program in the COSMIC session that `session` started.
fn desktop_of(session: u32) -> Option<Variables> {
    let session = i32::try_from(session).ok()?;
    let early = meters::started_below(session, EARLY)?;
    let all = fs::read(format!("/proc/{early}/environ")).ok()?;
    let variables = parse(&all);
    let knows_it = variables.iter().any(|(name, _)| name == "WAYLAND_DISPLAY");
    knows_it.then_some(variables)
}

fn parse(environment: &[u8]) -> Variables {
    let entries = environment.split(|byte| *byte == 0);
    let pairs = entries.filter_map(|entry| {
        let at = entry.iter().position(|byte| *byte == b'=')?;
        let part = |bytes: &[u8]| OsString::from_vec(bytes.to_vec());
        Some((part(&entry[..at]), part(&entry[at + 1..])))
    });
    // A connection that was opened for that program alone.
    pairs.filter(|(name, _)| name != "WAYLAND_SOCKET").collect()
}

/// What the login screen needs to offer it.
pub fn entry() -> Result<String, Error> {
    let program = std::env::current_exe().map_err(Error::OwnPath)?;
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Seized Desktop\n\
         Comment=COSMIC with the bar, the home and the tools of Seized Desktop\n\
         Exec={} {SESSION_COMMAND}\nDesktopNames=COSMIC\n",
        autostart::quoted(&program)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_gets_everything_but_a_connection_of_another() {
        let all = parse(b"WAYLAND_DISPLAY=wayland-1\0WAYLAND_SOCKET=12\0ODD=a=b\0\0");
        let pair = |name: &str, value: &str| (OsString::from(name), OsString::from(value));
        assert_eq!(
            all,
            [pair("WAYLAND_DISPLAY", "wayland-1"), pair("ODD", "a=b")]
        );
    }
}
