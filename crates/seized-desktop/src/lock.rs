//! Locks the screen.
//!
//! The desktop keeps the screen locked until the lock screen says that the
//! password was right. A lock screen that crashes leaves the user with an
//! empty screen and no way in, so this starts another one for as long as it
//! takes.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

use desktop_core::{Frame, Size, desk::Leave};
use desktop_shell::{
    cosmic::Cosmic,
    login::{self, User},
    power,
};
use desktop_ui::{
    lock::{self, News},
    window,
};
use jiff::Zoned;

use crate::{
    error::Error,
    helper,
    shell::news::read_clock,
    single::{Lock, runtime_folder},
};

pub const LOCK_COMMAND: &str = "lock";
/// The hidden command of the lock screen itself.
pub const SCREEN_COMMAND: &str = "lock-screen";

const LOCK: &str = "seized-desktop-lock";
/// The lock screen says this on its output when it is on the screen.
const UP: &str = "up";
/// It is on the screen within this time, or something is wrong.
const PATIENCE: Duration = Duration::from_secs(5);
/// Between a lock screen that ended and the next one.
const PAUSE: Duration = Duration::from_millis(300);

/// Locks the screen and waits until the user is back. When ours cannot, the
/// lock screen of the desktop does it.
pub fn run() -> Result<(), Error> {
    let Some(_lock) = Lock::claim(LOCK)? else {
        return Ok(());
    };
    if login::service().is_none() || login::user().is_none() {
        return leave_to_desktop();
    }
    let mut was_up = false;
    loop {
        let (mut screen, words) = start()?;
        let is_up = words.recv_timeout(PATIENCE).is_ok();
        was_up |= is_up;
        if !is_up {
            // It may have ended already.
            let _ = screen.kill();
        }
        let status = screen.wait().map_err(Error::LockScreen)?;
        if status.success() {
            return Ok(());
        }
        if !is_desktop_there() {
            return Ok(());
        }
        // Another lock screen has it, or this desktop has no such thing.
        if !was_up {
            return leave_to_desktop();
        }
        thread::sleep(PAUSE);
    }
}

/// Whether there is still something to lock. It is gone after the user is
/// logged out from elsewhere.
fn is_desktop_there() -> bool {
    std::env::var_os("WAYLAND_DISPLAY")
        // An absolute path stays one.
        .map(|name| runtime_folder().join(name))
        .is_some_and(|path| UnixStream::connect(path).is_ok())
}

fn leave_to_desktop() -> Result<(), Error> {
    power::leave(Leave::Lock).map_err(Error::Said)
}

/// Starts the lock screen. What comes back hears when it is there.
fn start() -> Result<(Child, Receiver<()>), Error> {
    let mut screen = helper::command(&[SCREEN_COMMAND])
        .map_err(Error::LockScreen)?
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(Error::LockScreen)?;
    let (tell, words) = mpsc::channel();
    if let Some(output) = screen.stdout.take() {
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if line == UP {
                    let _ = tell.send(());
                }
            }
        });
    }
    Ok((screen, words))
}

/// The lock screen that [`run`] looks after. It fails unless the user got in.
pub fn show() -> Result<(), Error> {
    let missing = || Error::Said("nothing here can check a password".into());
    let service = login::service().ok_or_else(missing)?;
    let user = login::user().ok_or_else(missing)?;
    let (news, heard) = mpsc::channel();
    let (passwords, to_check) = mpsc::channel();
    let name = user.name.clone();
    thread::spawn({
        let news = news.clone();
        move || check(service, &user, &to_check, &news)
    });
    thread::spawn({
        let news = news.clone();
        move || {
            if let Some(picture) = picture() {
                let _ = news.send(News::Picture(picture));
            }
        }
    });
    thread::spawn(move || watch(&news));
    window::when_shown(|| {
        let mut output = std::io::stdout();
        // Nobody listens when this fails, and the screen is locked anyway.
        let _ = writeln!(output, "{UP}").and_then(|()| output.flush());
    });
    if lock::lock(name, passwords, heard)? {
        Ok(())
    } else {
        Err(Error::Said("the lock screen stopped".into()))
    }
}

fn check(service: &str, user: &User, passwords: &Receiver<String>, news: &Sender<News>) {
    for password in passwords {
        let said = |words| {
            let _ = news.send(News::Said(words));
        };
        let answer = match login::check(service, user, password, said) {
            Ok(()) => News::Right,
            Err(refused) => News::Wrong(refused.to_string()),
        };
        // The lock screen is there for as long as this is.
        let _ = news.send(answer);
    }
}

/// Tells what changes: the minute, and Caps Lock.
fn watch(news: &Sender<News>) {
    let (mut clock, mut caps_lock) = (None, false);
    loop {
        let now = Some(read_clock(&Zoned::now(), false));
        let is_on = is_caps_lock_on(Path::new("/sys/class/leds"));
        let mut all = Vec::new();
        if now != clock {
            all.extend(now.clone().map(News::Clock));
            clock = now;
        }
        if is_on != caps_lock {
            caps_lock = is_on;
            all.push(News::CapsLock(is_on));
        }
        for one in all {
            if news.send(one).is_err() {
                return;
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
}

/// By the light on one of the keyboards.
fn is_caps_lock_on(lights: &Path) -> bool {
    let all = fs::read_dir(lights).into_iter().flatten().flatten();
    all.filter(|light| light.file_name().to_string_lossy().ends_with("::capslock"))
        .filter_map(|light| fs::read_to_string(light.path().join("brightness")).ok())
        .any(|brightness| brightness.trim() != "0")
}

/// The wallpaper, out of focus.
fn picture() -> Option<Frame> {
    /// Small, as nobody sees the difference once it is blurred.
    const WIDTH: u32 = 480;
    let path: PathBuf = Cosmic::open()?.wallpaper()?;
    let small = image::open(path).ok()?.thumbnail(WIDTH, WIDTH).to_rgba8();
    let blurred = image::imageops::fast_blur(&small, 6.0);
    let size = Size::new(blurred.width(), blurred.height());
    Frame::from_rgba(size, blurred.into_raw()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_lit_keyboard_is_enough_for_caps_lock() {
        let folder = std::env::temp_dir().join(format!("desktop-leds-{}", std::process::id()));
        let light = |name: &str, on: &str| {
            fs::create_dir_all(folder.join(name)).unwrap();
            fs::write(folder.join(name).join("brightness"), on).unwrap();
        };
        assert!(!is_caps_lock_on(&folder));
        light("input1::capslock", "0\n");
        light("input1::numlock", "1\n");
        assert!(!is_caps_lock_on(&folder));
        light("input7::capslock", "1\n");
        assert!(is_caps_lock_on(&folder));
        fs::remove_dir_all(folder).unwrap();
    }
}
