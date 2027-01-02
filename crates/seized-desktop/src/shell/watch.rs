//! Keeps the shell running, and keeps COSMIC's own panel away while it does.
//!
//! Without a bar a desktop is hard to use. So COSMIC's panel only goes once
//! ours is on the screen, and it comes back when ours stops, however it does.

use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Stdio},
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

use desktop_core::ShellConfig;
use desktop_shell::cosmic::{Cosmic, PANELS};
use rustix::process::{Pid, Signal, kill_process};
use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    iterator::Signals,
};

use super::SHELL;
use crate::{
    autostart,
    commands::desktop,
    control::{self, Listener},
    error::Error,
    helper, meters,
    single::Lock,
};

/// The two hidden commands: this one, and the shell that it looks after.
pub const WATCH_COMMAND: &str = "watch-shell";
pub const SERVE_COMMAND: &str = "serve-shell";
/// Also hidden.
pub const PANEL_COMMAND: &str = "give-panel-back";

/// Names the socket and the lock of the one that watches.
const WATCH: &str = "seized-desktop-shell-watch";
/// The shell says this on its output when its bar is on the screen.
const UP: &str = "up";
/// A shell that ends sooner than this did not work.
const SOON: Duration = Duration::from_secs(20);
/// How many times in a row it may end that soon.
const TRIES: u32 = 2;
/// The time a stopped shell gets to end by itself.
const GRACE: Duration = Duration::from_secs(2);

enum Event {
    /// The bar is on the screen.
    Up,
    /// The shell ended, by itself.
    Ended,
    Stop,
}

pub fn is_running() -> bool {
    matches!(Lock::claim(WATCH), Ok(None))
}

/// Starts it in the background, and waits until the bar is there. The bar of
/// another copy makes way for it.
pub fn start() -> Result<(), Error> {
    if is_running() {
        if !helper::is_of_another(&[WATCH_COMMAND]).map_err(Error::Shell)? {
            return Ok(());
        }
        stop()?;
    }
    helper::start(&[WATCH_COMMAND]).map_err(Error::Shell)?;
    for _ in 0..200 {
        thread::sleep(Duration::from_millis(50));
        if control::send(SHELL, "") {
            return Ok(());
        }
    }
    Err(Error::Said("the shell did not start".into()))
}

/// Ends it, and waits until COSMIC's panel is back.
pub fn stop() -> Result<(), Error> {
    if !control::send(WATCH, "stop") {
        // One that was killed may have left the panel away.
        return panel(true);
    }
    for _ in 0..100 {
        if !is_running() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(Error::HelperStays)
}

/// Watches until it is told to stop, or until the shell fails again and again.
pub fn run() -> Result<(), Error> {
    let Some(_lock) = Lock::claim(WATCH)? else {
        return Ok(());
    };
    let (tell, events) = mpsc::channel();
    let _listener = Listener::start(WATCH, {
        let tell = tell.clone();
        move |_, _| {
            let _ = tell.send(Event::Stop);
        }
    })?;
    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP]).map_err(Error::Shell)?;
    thread::spawn({
        let tell = tell.clone();
        move || {
            for _ in signals.forever() {
                let _ = tell.send(Event::Stop);
            }
        }
    });
    let result = keep(&tell, &events);
    // Whatever happened, the user keeps a bar.
    panel(true)?;
    result
}

fn keep(tell: &Sender<Event>, events: &mpsc::Receiver<Event>) -> Result<(), Error> {
    let mut failed = 0;
    loop {
        let started = Instant::now();
        let mut shell = serve(tell)?;
        loop {
            match events.recv() {
                Ok(Event::Up) => panel(false)?,
                Ok(Event::Ended) => break,
                Ok(Event::Stop) | Err(_) => {
                    end(&mut shell, events);
                    return Ok(());
                }
            }
        }
        let status = shell.wait().map_err(Error::Shell)?;
        if status.success() {
            // The desktop ended, and the shell with it.
            return Ok(());
        }
        failed = if started.elapsed() < SOON {
            failed + 1
        } else {
            0
        };
        if failed >= TRIES {
            return Err(Error::Said(
                "the shell stopped twice, so COSMIC's panel is back".into(),
            ));
        }
    }
}

/// Starts the shell. Its input stays open for as long as this lives, which is
/// how it knows.
fn serve(tell: &Sender<Event>) -> Result<Child, Error> {
    let mut shell = helper::command(&[SERVE_COMMAND])
        .map_err(Error::Shell)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(Error::Shell)?;
    if let Some(output) = shell.stdout.take() {
        let tell = tell.clone();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if line == UP {
                    let _ = tell.send(Event::Up);
                }
            }
            let _ = tell.send(Event::Ended);
        });
    }
    Ok(shell)
}

fn end(shell: &mut Child, events: &mpsc::Receiver<Event>) {
    if let Some(id) = i32::try_from(shell.id()).ok().and_then(Pid::from_raw) {
        let _ = kill_process(id, Signal::TERM);
    }
    let until = Instant::now() + GRACE;
    loop {
        match events.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Event::Ended) => break,
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                let _ = shell.kill();
                break;
            }
        }
    }
    let _ = shell.wait();
}

/// For the login after a computer that lost its power while ours had the place
/// of COSMIC's panel.
pub fn give_panel_back() -> Result<(), Error> {
    if is_running() {
        return Ok(());
    }
    panel(true)
}

/// Shows COSMIC's own panel and dock as the user had them, or neither. On
/// another desktop it does nothing.
pub fn panel(shown: bool) -> Result<(), Error> {
    let Some(cosmic) = Cosmic::open().filter(Cosmic::is_here) else {
        return Ok(());
    };
    if shown {
        let was_away = cosmic.is_changed(PANELS);
        cosmic.put_back(PANELS).map_err(Error::Cosmic)?;
        if was_away {
            notices_back();
        }
        autostart::PANEL.disable().map_err(Error::Autostart)?;
    } else {
        autostart::PANEL
            .enable(PANEL_COMMAND)
            .map_err(Error::Autostart)?;
        cosmic.set(PANELS, "[]").map_err(Error::Cosmic)?;
    }
    // Last, as the launcher belongs to whichever bar is there now. A bar with
    // the wrong launcher is better than none, so this does not fail the rest.
    let config = ShellConfig::load().unwrap_or_default();
    if let Err(problem) = desktop::follow_shortcuts(&config) {
        eprintln!("seized-desktop: {problem}");
    }
    Ok(())
}

/// COSMIC's own notices do not come back by themselves after ours took their
/// place on the bus. Its session starts that program again when it ends, and
/// then they do.
fn notices_back() {
    for id in meters::children("cosmic-session", "cosmic-notifications") {
        // It ended by itself when this fails.
        let _ = kill_process(id, Signal::TERM);
    }
}

/// The shell that [`run`] looks after. When nobody does any more, it puts
/// COSMIC's panel back and ends.
pub fn serve_watched() -> Result<(), Error> {
    thread::spawn(|| {
        let mut nothing = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut nothing);
        if let Err(error) = panel(true) {
            eprintln!("seized-desktop: {error}");
        }
        std::process::exit(0);
    });
    super::serve(|| {
        let mut output = std::io::stdout();
        // Nobody listens when this fails, and then the shell ends soon.
        let _ = writeln!(output, "{UP}").and_then(|()| output.flush());
    })
}
