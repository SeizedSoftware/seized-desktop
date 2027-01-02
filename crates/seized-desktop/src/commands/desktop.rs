//! "Your desktop" and the setups.

use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    thread,
    time::Duration,
};

use desktop_core::{
    Frame, Size,
    shell::{Setups, ShellConfig},
};
use desktop_shell::cosmic::{self, Commands, Cosmic};
use desktop_ui::{
    desktop::{self, Facts, Job, News},
    window::Inbox,
};
use directories::{BaseDirs, UserDirs};

use crate::{cli::SetupAction, commands::shell, error::Error, shell::watch, single::Lock};

/// Small copies of the wallpapers are this wide. The preview is not wider.
const PICTURE: u32 = 640;

pub fn run() -> Result<(), Error> {
    let config = ShellConfig::load()?;
    let wallpapers = wallpapers(config.desktop.wallpaper.as_deref());
    let cosmic = Cosmic::open().filter(Cosmic::is_here);
    let behind = cosmic.as_ref().and_then(Cosmic::wallpaper);
    let facts = Facts {
        config,
        is_on: watch::is_running(),
        has_cosmic: cosmic.is_some(),
        wallpapers: wallpapers.clone(),
    };
    let news = Inbox::default();
    news.put(News::Setups(setups()));
    if let Some(behind) = &behind {
        news.put(News::Behind(behind.clone()));
    }
    // What is on the screen now comes first.
    let others = wallpapers
        .into_iter()
        .filter(|one| Some(one) != behind.as_ref());
    show_small(behind.iter().cloned().chain(others).collect(), &news);
    let (jobs, to_do) = mpsc::channel();
    let worker = thread::spawn({
        let news = news.clone();
        move || work(&to_do, &news)
    });
    desktop::open(facts, jobs, news)?;
    // The last change may still be on its way.
    let _ = worker.join();
    Ok(())
}

/// Does the jobs in order, away from the window.
fn work(jobs: &Receiver<Job>, news: &Inbox<News>) {
    let mut waiting = None;
    while let Some(job) = waiting.take().or_else(|| jobs.recv().ok()) {
        // Of changes that follow each other fast, only the last one counts.
        if matches!(job, Job::Wear(_)) {
            waiting = jobs.try_recv().ok();
            if matches!(waiting, Some(Job::Wear(_))) {
                continue;
            }
        }
        if let Err(problem) = act(job, news) {
            news.put(News::Problem(with_reasons(&problem)));
        }
    }
}

fn act(job: Job, news: &Inbox<News>) -> Result<(), Error> {
    match job {
        Job::Wear(config) => wear(&config)?,
        Job::Shell(on) => {
            let result = if on {
                shell::turn_on()
            } else {
                shell::turn_off()
            };
            news.put(News::Shell(watch::is_running()));
            result?;
        }
        Job::SaveSetup(name, config) => {
            Setups::open()?.save(&name, &config)?;
            news.put(News::Setups(setups()));
        }
        Job::RemoveSetup(name) => {
            Setups::open()?.remove(&name)?;
            news.put(News::Setups(setups()));
        }
    }
    Ok(())
}

fn with_reasons(error: &Error) -> String {
    let mut words = error.to_string();
    let mut reason = std::error::Error::source(error);
    while let Some(next) = reason {
        words = format!("{words}: {next}");
        reason = next.source();
    }
    words
}

/// Keeps the setup and makes COSMIC match it. The shell follows the file by
/// itself.
pub fn wear(config: &ShellConfig) -> Result<(), Error> {
    config.save()?;
    follow(config)
}

/// Makes COSMIC match the setup.
pub fn follow(config: &ShellConfig) -> Result<(), Error> {
    change(config, cosmic::wear)
}

/// Makes only COSMIC's shortcuts match the setup.
pub fn follow_shortcuts(config: &ShellConfig) -> Result<(), Error> {
    change(config, cosmic::shortcuts)
}

fn change(
    config: &ShellConfig,
    how: fn(&Cosmic, &ShellConfig, &Commands) -> Result<(), cosmic::WearError>,
) -> Result<(), Error> {
    let Some(cosmic) = Cosmic::open().filter(Cosmic::is_here) else {
        return Ok(());
    };
    // The window, the shell and the sync all come here. Two at once could take
    // what the other just set for what the user had.
    let _lock = wait_for_turn()?;
    let program = std::env::current_exe().map_err(Error::OwnPath)?;
    let command = |name| format!("{} {name}", program.display());
    let commands = Commands {
        menu: command("menu"),
        lock: command(crate::lock::LOCK_COMMAND),
    };
    Ok(how(&cosmic, config, &commands)?)
}

fn wait_for_turn() -> Result<Lock, Error> {
    /// The accent takes longest, as COSMIC builds its theme again.
    const TRIES: u32 = 100;
    for _ in 0..TRIES {
        if let Some(lock) = Lock::claim("seized-desktop-cosmic")? {
            return Ok(lock);
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(Error::Said("COSMIC's settings are still changing".into()))
}

/// Those that can be read.
fn setups() -> Vec<(String, ShellConfig)> {
    let Ok(setups) = Setups::open() else {
        return Vec::new();
    };
    let names = setups.names().into_iter();
    names
        .filter_map(|name| setups.load(&name).ok().map(|config| (name, config)))
        .collect()
}

pub fn setup(action: Option<SetupAction>) -> Result<(), Error> {
    let setups = Setups::open()?;
    match action.unwrap_or(SetupAction::List) {
        SetupAction::List => {
            for name in setups.names() {
                println!("{name}");
            }
        }
        SetupAction::Use { name } => wear(&setups.load(&name)?)?,
        SetupAction::Save { name } => setups.save(&name, &ShellConfig::load()?)?,
        SetupAction::Remove { name } => setups.remove(&name)?,
    }
    Ok(())
}

/// Where people and COSMIC keep wallpapers.
fn folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(pictures) = UserDirs::new().and_then(|dirs| dirs.picture_dir().map(Path::to_owned))
    {
        folders.push(pictures.join("Wallpapers"));
        folders.push(pictures);
    }
    if let Some(own) = BaseDirs::new().map(|dirs| dirs.data_dir().join("backgrounds")) {
        folders.push(own);
    }
    let shared = Path::new("/usr/share/backgrounds");
    folders.extend([shared.join("cosmic"), shared.to_owned()]);
    folders
}

/// The pictures to choose from, with `current` among them.
fn wallpapers(current: Option<&Path>) -> Vec<PathBuf> {
    /// From one folder. There may be thousands in the user's own.
    const MOST: usize = 60;
    let current_folder = current.and_then(Path::parent).map(Path::to_owned);
    let mut found: Vec<PathBuf> = Vec::new();
    for folder in current_folder.into_iter().chain(folders()) {
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut pictures: Vec<_> = files
            .map(|file| file.path())
            .filter(|path| is_picture(path) && !found.contains(path))
            .collect();
        pictures.sort();
        pictures.truncate(MOST);
        found.append(&mut pictures);
    }
    found
}

fn is_picture(path: &Path) -> bool {
    let ending = path.extension().and_then(|ending| ending.to_str());
    ending.is_some_and(|ending| {
        ["png", "jpg", "jpeg", "webp"]
            .iter()
            .any(|known| ending.eq_ignore_ascii_case(known))
    })
}

/// Large photos take a while to read, so several are read at once.
fn show_small(paths: VecDeque<PathBuf>, news: &Inbox<News>) {
    let paths = Arc::new(Mutex::new(paths));
    for _ in 0..4 {
        let (paths, news) = (Arc::clone(&paths), news.clone());
        thread::spawn(move || {
            let next = || paths.lock().ok()?.pop_front();
            while let Some(path) = next() {
                if let Some(picture) = small(&path) {
                    news.put(News::Picture(path, picture));
                }
            }
        });
    }
}

fn small(path: &Path) -> Option<Frame> {
    let picture = image::open(path).ok()?;
    let small = picture.thumbnail(PICTURE, PICTURE).to_rgba8();
    let size = Size::new(small.width(), small.height());
    Frame::from_rgba(size, small.into_raw()).ok()
}
