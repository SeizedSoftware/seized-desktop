use std::{
    rc::Rc,
    thread,
    time::{Duration, SystemTime},
};

use desktop_core::timer::{Request, Timer, TimerStore, countdown};
use desktop_ui::{
    timer::{self, Answer},
    toast::{self, Notice},
};

use crate::{bell::Bell, error::Error, single::Lock, timers::Timers};

const LATER: Duration = Duration::from_secs(5 * 60);

/// Starts the timer in `words`, or lets the user write one.
pub fn run(words: &[String], overlay: Option<Lock>) -> Result<(), Error> {
    let timers = Timers::open().map_err(Error::Timers)?;
    if !words.is_empty() {
        let request = Request::parse(&words.join(" ")).ok_or(Error::NoTime)?;
        let timer = timers.start(&request).map_err(Error::TimerStore)?;
        println!("Rings at {}", timers.clock(timer.due));
        return Ok(());
    }
    let started = timer::open(Rc::new(timers.clone()))?;
    drop(overlay);
    if let Some(started) = started {
        let left = started.due.duration_since(SystemTime::now());
        let title = format!("Rings in {}", countdown(left.unwrap_or_default()));
        toast::say(Notice::new(title, &started.text))?;
    }
    Ok(())
}

/// The program in the background: waits, then rings until the user answers.
pub fn wait(id: &str) -> Result<(), Error> {
    let timers = Timers::open().map_err(Error::Timers)?;
    // Looks at the clock again and again, because a long sleep would also
    // stand still while the computer is suspended.
    while let Some(timer) = timers.get(id) {
        let left = timer.due.duration_since(SystemTime::now());
        match left {
            Ok(left) if !left.is_zero() => thread::sleep(left.min(Duration::from_millis(500))),
            _ => ring(&timers, &timer)?,
        }
    }
    Ok(())
}

fn ring(timers: &Timers, timer: &Timer) -> Result<(), Error> {
    timers.remove(&timer.id).map_err(Error::Timers)?;
    let bell = Bell::ring();
    let title = match timer.text.as_str() {
        "" => "Time is up",
        text => text,
    };
    let detail = format!("It is {}", timers.clock(timer.due));
    let answer = timer::ring(title, &detail, "5 more minutes")?;
    drop(bell);
    if answer == Answer::Later {
        let later = Timer {
            due: SystemTime::now() + LATER,
            ..timer.clone()
        };
        timers.write(&later).map_err(Error::Timers)?;
    }
    Ok(())
}
