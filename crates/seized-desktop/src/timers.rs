//! Timers. Each one is a small file, and a program in the background that waits
//! for its time. Removing the file stops the timer.

use std::{
    fs, io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use desktop_core::timer::{Request, Timer, TimerStore, When};
use jiff::{Timestamp, ToSpan, Zoned, tz::TimeZone};

use crate::single::runtime_folder;

pub const RING_COMMAND: &str = "ring-timer";

/// A timer this late has lost the program that should ring it.
const LOST: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub struct Timers(PathBuf);

impl Timers {
    /// In a folder that is emptied when the user logs out, as the programs that
    /// wait are gone then too.
    pub fn open() -> io::Result<Self> {
        Self::at(runtime_folder().join("seized-desktop-timers"))
    }

    fn at(folder: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }

    /// `None` when it was stopped.
    pub fn get(&self, id: &str) -> Option<Timer> {
        read(&self.0.join(id))
    }

    pub fn write(&self, timer: &Timer) -> io::Result<()> {
        let due = timer.due.duration_since(UNIX_EPOCH).unwrap_or_default();
        // Renamed when complete, so nobody reads half a timer.
        let unfinished = self.0.join(format!(".{}", timer.id));
        fs::write(&unfinished, format!("{}\n{}", due.as_millis(), timer.text))?;
        fs::rename(unfinished, self.0.join(&timer.id))
    }

    pub fn remove(&self, id: &str) -> io::Result<()> {
        match fs::remove_file(self.0.join(id)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn add(&self, request: &Request) -> io::Result<Timer> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let timer = Timer {
            id: now.unwrap_or_default().as_nanos().to_string(),
            due: self.due(request.when),
            text: request.text.clone(),
        };
        self.write(&timer)?;
        let started = start_waiting(&timer.id);
        if started.is_err() {
            self.remove(&timer.id)?;
        }
        started.map(|()| timer)
    }
}

impl TimerStore for Timers {
    fn timers(&self) -> Vec<Timer> {
        let Ok(files) = fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let now = SystemTime::now();
        let mut timers: Vec<_> = files
            .filter_map(|file| read(&file.ok()?.path()))
            .filter(|timer| timer.due + LOST > now)
            .collect();
        timers.sort_by_key(|timer| timer.due);
        timers
    }

    fn start(&self, request: &Request) -> Result<Timer, String> {
        self.add(request)
            .map_err(|error| format!("The timer could not be started: {error}"))
    }

    fn cancel(&self, id: &str) -> Result<(), String> {
        self.remove(id)
            .map_err(|error| format!("The timer could not be stopped: {error}"))
    }

    fn due(&self, when: When) -> SystemTime {
        match when {
            When::After(time) => SystemTime::now() + time,
            When::At { hour, minute } => next(&Zoned::now(), hour, minute).into(),
        }
    }

    fn clock(&self, time: SystemTime) -> String {
        let time = Timestamp::try_from(time).unwrap_or_default();
        time.to_zoned(TimeZone::system())
            .strftime("%H:%M")
            .to_string()
    }
}

/// The first moment after `now` when the clock says this.
fn next(now: &Zoned, hour: i8, minute: i8) -> Timestamp {
    let at = |day: &Zoned| {
        day.date()
            .at(hour, minute, 0, 0)
            .to_zoned(now.time_zone().clone())
    };
    let today = at(now).ok().filter(|time| time > now);
    let tomorrow = || at(&now.checked_add(1.day()).ok()?).ok();
    // Dates only run out in the year 9999.
    today
        .or_else(tomorrow)
        .map_or(now.timestamp(), |time| time.timestamp())
}

fn read(path: &Path) -> Option<Timer> {
    let id = path.file_name()?.to_str()?;
    if id.starts_with('.') {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    let (due, text) = content.split_once('\n')?;
    Some(Timer {
        id: id.to_owned(),
        due: UNIX_EPOCH.checked_add(Duration::from_millis(due.parse().ok()?))?,
        text: text.to_owned(),
    })
}

fn start_waiting(id: &str) -> io::Result<()> {
    Command::new(std::env::current_exe()?)
        .args([RING_COMMAND, id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Ctrl+C in the terminal that started it is not for this timer.
        .process_group(0)
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_are_found_back_until_they_are_removed() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop-timers-{}", std::process::id()));
        let timers = Timers::at(path.clone()).unwrap();
        let after = |id: &str, seconds: u64| Timer {
            id: id.into(),
            due: UNIX_EPOCH + Duration::from_secs(40_000_000_000 + seconds),
            text: "two\nlines".into(),
        };
        let (late, early) = (after("1", 60), after("2", 30));
        timers.write(&late).unwrap();
        timers.write(&early).unwrap();
        let lost = Timer {
            due: UNIX_EPOCH,
            ..after("3", 0)
        };
        timers.write(&lost).unwrap();
        assert_eq!(timers.timers(), [early.clone(), late]);
        timers.cancel("2").unwrap();
        timers.cancel("2").unwrap();
        assert_eq!(timers.get("2"), None);
        assert_eq!(timers.timers().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn a_time_that_has_passed_is_tomorrow() {
        let now: Zoned = "2026-12-17T14:30:20[UTC]".parse().unwrap();
        let next = |hour, minute| next(&now, hour, minute).to_string();
        assert_eq!(next(14, 31), "2026-12-17T14:31:00Z");
        assert_eq!(next(14, 30), "2026-12-18T14:30:00Z");
    }
}
