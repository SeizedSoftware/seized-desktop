//! Everything the shell hears: windows, the tray, notices, the clock, and how
//! the computer is doing.

use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use desktop_core::{
    ShellConfig,
    desk::{Clock, Icon, Notice, Urgency, Vitals},
    note::{NoteKind, NoteStore},
    shell::WidgetKind,
    timer::TimerStore,
};
use desktop_shell::{
    desk::{self, DeskControl, DeskNews},
    network,
    notices::{NoticeNews, Notices},
    power,
    sound::{self, Device},
    tray::Tray,
};
use desktop_ui::shell::News;
use jiff::Zoned;

use super::icons::Icons;
use crate::{
    apps,
    commands::{ADOPT_COMMAND, desktop},
    error::Error,
    helper,
    meters::Load,
    notes::Folder,
    sync,
    timers::Timers,
};

/// Between two looks at how the computer is doing.
const VITALS: Duration = Duration::from_secs(2);
/// How often to see whether programs were installed or removed.
const PROGRAMS: Duration = Duration::from_secs(10);
/// A network can take a while to answer after a search.
const SEARCH: Duration = Duration::from_secs(4);

/// What the shell can act on, and what it looks at when asked.
pub struct Sources {
    pub desk: DeskControl,
    pub tray: Option<Arc<Tray>>,
    pub notices: Option<Notices>,
    /// Looks for wireless networks.
    pub look: Sender<()>,
}

/// The pictures, once they were read.
#[derive(Clone, Default)]
struct Pictures(Arc<(Mutex<Option<Arc<Icons>>>, Condvar)>);

impl Pictures {
    fn put(&self, icons: Arc<Icons>) {
        let (now, came) = &*self.0;
        *now.lock().unwrap_or_else(PoisonError::into_inner) = Some(icons);
        came.notify_all();
    }

    /// Waits for the first ones, so an icon that is asked for early is not
    /// without a picture for good.
    fn find(&self, icon: &mut Icon) {
        /// A very slow disk should not hold back a notice.
        const PATIENCE: Duration = Duration::from_secs(3);
        let (now, came) = &*self.0;
        let now = now.lock().unwrap_or_else(PoisonError::into_inner);
        let (now, _) = came
            .wait_timeout_while(now, PATIENCE, |now| now.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(icons) = &*now {
            *icon = icons.find(std::mem::take(icon));
        }
    }
}

/// Starts bringing the news to `tell`. Only the windows are needed; whatever
/// else this computer lacks is left out.
pub fn start(config: &ShellConfig, tell: &Sender<News>) -> Result<Sources, Error> {
    let pictures = Pictures::default();
    let desk = desk::follow({
        let tell = tell.clone();
        move |news| {
            let news = match news {
                DeskNews::Desk(desk) => News::Desk(desk),
                DeskNews::Monitors(monitors) => News::Monitors(monitors),
                // Without a desktop there is nothing to be the shell of.
                DeskNews::Lost => std::process::exit(0),
            };
            let _ = tell.send(news);
        }
    })?;
    // The icon themes are large, and the bar does not wait for them.
    programs(tell.clone(), pictures.clone());
    let tray = Tray::follow({
        let (tell, pictures) = (tell.clone(), pictures.clone());
        move |mut items| {
            for item in &mut items {
                pictures.find(&mut item.icon);
            }
            let _ = tell.send(News::Tray(items));
        }
    });
    let notices = Notices::serve({
        let tell = tell.clone();
        move |news| {
            let news = match news {
                NoticeNews::Came(mut notice) => {
                    pictures.find(&mut notice.icon);
                    News::Notice(notice)
                }
                NoticeNews::TakenBack(id) => News::TakenBack(id),
            };
            let _ = tell.send(news);
        }
    });
    vitals(tell.clone());
    every_second(config.clone(), tell.clone());
    sync_along(tell.clone());
    Ok(Sources {
        desk,
        tray: said(tray).map(Arc::new),
        notices: said(notices),
        look: wireless(tell.clone()),
    })
}

/// Brings what changed to the user's other computers, and back.
fn sync_along(tell: Sender<News>) {
    const PAUSE: Duration = Duration::from_secs(10);
    thread::spawn(move || {
        let mut problem = None;
        loop {
            let new = sync::now().err().map(|error| error.to_string());
            // Once, and not every ten seconds.
            if new != problem {
                problem.clone_from(&new);
                if let Some(words) = new
                    && tell.send(ours("Sync stopped", words)).is_err()
                {
                    return;
                }
            }
            thread::sleep(PAUSE);
        }
    });
}

/// A notification of the shell itself.
fn ours(title: &str, body: String) -> News {
    News::Notice(Box::new(Notice {
        // Programs get theirs from 1 up.
        id: u32::MAX,
        app: "Seized Desktop".to_owned(),
        entry: None,
        icon: Icon::default(),
        title: title.to_owned(),
        body,
        urgency: Urgency::Normal,
        actions: Vec::new(),
        time: None,
        is_transient: false,
        came: SystemTime::now(),
    }))
}

fn said<T, E: std::fmt::Display>(result: Result<T, E>) -> Option<T> {
    result
        .inspect_err(|error| eprintln!("seized-desktop: {error}"))
        .ok()
}

/// The installed programs with their pictures, and again when that changes.
fn programs(tell: Sender<News>, pictures: Pictures) {
    thread::spawn(move || {
        let mut before = None;
        loop {
            let now = Some(apps::changed());
            if now != before {
                let read = Arc::new(Icons::read());
                pictures.put(Arc::clone(&read));
                let programs = apps::programs(&apps::installed(), |icon| read.find(icon));
                if tell.send(News::Programs(programs)).is_err() {
                    return;
                }
                before = now;
            }
            thread::sleep(PROGRAMS);
        }
    });
}

fn vitals(tell: Sender<News>) {
    let (wake, woken) = mpsc::channel();
    sound::follow(move || {
        let _ = wake.send(());
    });
    thread::spawn(move || {
        let mut load = Load::default();
        let mut vitals = Vitals::default();
        let mut next = Instant::now();
        loop {
            if Instant::now() >= next {
                next = Instant::now() + VITALS;
                (vitals.processor, vitals.memory) = load.read();
                vitals.battery = power::battery();
                vitals.network = network::now();
                vitals.brightness = power::brightness();
            }
            vitals.speaker = sound::volume(Device::Speaker);
            vitals.microphone = sound::volume(Device::Microphone);
            if tell.send(News::Vitals(Box::new(vitals.clone()))).is_err() {
                return;
            }
            let left = next.saturating_duration_since(Instant::now());
            match woken.recv_timeout(left) {
                // A change comes as a few at once.
                Ok(()) => {
                    thread::sleep(Duration::from_millis(30));
                    woken.try_iter().for_each(drop);
                }
                Err(RecvTimeoutError::Timeout) => {}
                // Without `pactl` nobody wakes it.
                Err(RecvTimeoutError::Disconnected) => thread::sleep(left),
            }
        }
    });
}

/// Looks for wireless networks each time it is asked to, and now and then
/// whether the card is on.
fn wireless(tell: Sender<News>) -> Sender<()> {
    let (look, looks) = mpsc::channel();
    thread::spawn(move || {
        let show = || {
            let news = News::Wireless(network::is_wireless_on(), network::in_reach());
            tell.send(news).is_ok()
        };
        loop {
            if !show() {
                return;
            }
            match looks.recv_timeout(Duration::from_secs(30)) {
                Ok(()) => {
                    // What is known shows at once, and what is found follows.
                    show();
                    network::scan();
                    thread::sleep(SEARCH);
                    looks.try_iter().for_each(drop);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    look
}

/// Also after a change in the file by hand, and when this program moved since
/// COSMIC heard where it is.
fn match_cosmic(config: &ShellConfig) {
    let config = config.clone();
    thread::spawn(move || {
        if let Err(problem) = desktop::follow(&config) {
            eprintln!("seized-desktop: {problem}");
        }
    });
}

/// The clock, the timers, and the files the user may change.
fn every_second(mut config: ShellConfig, tell: Sender<News>) {
    thread::spawn(move || {
        let mut clock = Clock::default();
        let mut had_timers = false;
        let mut changed = config_changed();
        let mut notes = Vec::new();
        let mut reads_notes = 0u32;
        match_cosmic(&config);
        // In a program of its own, as it may have something to say.
        match helper::command(&[ADOPT_COMMAND]).and_then(|mut command| command.spawn()) {
            Ok(child) => helper::forget(child),
            Err(problem) => eprintln!("seized-desktop: {problem}"),
        }
        loop {
            let mut news = Vec::new();
            if config_changed() != changed {
                changed = config_changed();
                // Half a file, or one with a mistake, leaves things as they are.
                if let Ok(new) = ShellConfig::load()
                    && new != config
                {
                    config = new;
                    match_cosmic(&config);
                    news.push(News::Config(Box::new(config.clone())));
                }
            }
            let now = Zoned::now();
            let new = read_clock(&now, config.bar.seconds);
            if new != clock {
                clock = new;
                news.push(News::Clock(clock.clone()));
            }
            let timers = Timers::open().map_or_else(|_| Vec::new(), |one| one.timers());
            // Counts down, so it is news each second.
            if !timers.is_empty() || had_timers {
                had_timers = !timers.is_empty();
                news.push(News::Timers(timers));
            }
            if config
                .widgets
                .iter()
                .any(|one| one.kind == WidgetKind::Notes)
            {
                if reads_notes == 0 {
                    let new = first_lines();
                    if new != notes {
                        notes = new;
                        news.push(News::Notes(notes.clone()));
                    }
                }
                reads_notes = (reads_notes + 1) % 3;
            }
            for one in news {
                if tell.send(one).is_err() {
                    return;
                }
            }
            // To the start of the next second, so the clock does not skip one.
            let past = Duration::from_nanos(now.subsec_nanosecond().unsigned_abs().into());
            thread::sleep(
                Duration::from_secs(1)
                    .saturating_sub(past)
                    .max(Duration::from_millis(20)),
            );
        }
    });
}

fn config_changed() -> Option<SystemTime> {
    let path: PathBuf = ShellConfig::path()?;
    fs::metadata(path).ok()?.modified().ok()
}

fn first_lines() -> Vec<String> {
    let notes = Folder::open(NoteKind::Note).map_or_else(|_| Vec::new(), |one| one.notes());
    let lines = notes.iter().filter_map(|note| {
        let mut lines = note.text.lines().map(str::trim);
        lines.find(|line| !line.is_empty()).map(str::to_owned)
    });
    lines.take(4).collect()
}

/// Without `seconds`, those stay empty, so it only changes each minute.
pub fn read_clock(now: &Zoned, seconds: bool) -> Clock {
    let text = |format: &str| now.strftime(format).to_string();
    Clock {
        hour: text("%H"),
        minute: text("%M"),
        second: if seconds { text("%S") } else { String::new() },
        date: text("%a %-d %b"),
        long_date: text("%A %-d %B"),
        year: now.year().into(),
        month: now.month().unsigned_abs().into(),
        day: now.day().unsigned_abs().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_reads_like_people_do() {
        let now: Zoned = "2026-12-04T09:05:07[UTC]".parse().unwrap();
        let clock = read_clock(&now, false);
        assert_eq!((clock.hour.as_str(), clock.minute.as_str()), ("09", "05"));
        assert_eq!(clock.second, "");
        assert_eq!(clock.date, "Fri 4 Dec");
        assert_eq!(clock.long_date, "Friday 4 December");
        assert_eq!((clock.year, clock.month, clock.day), (2026, 12, 4));
        assert_eq!(read_clock(&now, true).second, "07");
    }
}
