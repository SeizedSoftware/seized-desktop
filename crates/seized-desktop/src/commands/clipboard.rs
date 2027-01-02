use std::{path::PathBuf, thread, time::Duration};

use desktop_core::{
    Frame,
    clip::{Clip, History},
};
use desktop_history::{Content, Store, Watcher};
use desktop_ui::{
    history,
    toast::{self, Notice},
};

use crate::{
    autostart,
    cli::ClipboardAction,
    control::{self, Listener},
    error::Error,
    helper,
    output::{clipboard, png},
    single::Lock,
};

/// Names the helper's lock and its socket.
const HELPER: &str = "seized-desktop-clipboard";
const WATCH: [&str; 2] = ["clipboard", "watch"];

/// Opens the history, and copies what the user picks. While the history is off,
/// it offers to turn it on.
pub fn open() -> Result<(), Error> {
    if !is_on() {
        if history::offer()? {
            turn_on()?;
            toast::say(Notice::new(
                "Clipboard history is on",
                "Open this tool again to see what you copied.",
            ))?;
        }
        return Ok(());
    }
    // It may have been stopped, or have crashed.
    start_helper()?;
    let store = store()?;
    let Some(id) = history::open(Box::new(Clips(store.clone())))? else {
        return Ok(());
    };
    match store.get(id) {
        Some(Content::Text(text)) => clipboard::copy_text(&text),
        Some(Content::Png(picture)) => clipboard::copy_png(&picture),
        None => Ok(()),
    }
}

pub fn run(action: ClipboardAction) -> Result<(), Error> {
    match action {
        ClipboardAction::On => {
            turn_on()?;
            println!("Clipboard history is on");
        }
        ClipboardAction::Off => {
            turn_off()?;
            println!("Clipboard history is off, and forgotten");
        }
        ClipboardAction::Clear => store()?.clear().map_err(Error::Clips)?,
        ClipboardAction::Watch => watch()?,
    }
    Ok(())
}

pub fn is_on() -> bool {
    autostart::CLIPBOARD.is_enabled()
}

pub fn turn_on() -> Result<(), Error> {
    autostart::CLIPBOARD
        .enable(&WATCH.join(" "))
        .map_err(Error::Autostart)?;
    start_helper()
}

/// Takes the history over from another copy of this program, when one keeps it.
/// Its helper goes on until somebody stops it, also after an update.
pub fn adopt() -> Result<bool, Error> {
    let is_of_another = autostart::CLIPBOARD
        .is_of_another(&WATCH.join(" "))
        .map_err(Error::Autostart)?;
    let runs_another = is_on() && helper::is_of_another(&WATCH).map_err(Error::ClipboardHelper)?;
    if !is_of_another && !runs_another {
        return Ok(false);
    }
    stop_helper()?;
    turn_on()?;
    Ok(true)
}

/// Also forgets everything.
pub fn turn_off() -> Result<(), Error> {
    autostart::CLIPBOARD.disable().map_err(Error::Autostart)?;
    stop_helper()?;
    store()?.clear().map_err(Error::Clips)
}

/// The helper itself. Every session starts empty and leaves nothing behind.
fn watch() -> Result<(), Error> {
    let Some(_lock) = Lock::claim(HELPER)? else {
        return Ok(());
    };
    let store = store()?;
    store.clear().map_err(Error::Clips)?;
    let watcher = Watcher::connect()?;
    let cancel = watcher.cancel();
    let _listener = Listener::start(HELPER, move |_, _| cancel.now())?;
    let result = watcher.run(&store);
    store.clear().map_err(Error::Clips)?;
    Ok(result?)
}

/// Does nothing when it runs already: the second one ends by itself.
fn start_helper() -> Result<(), Error> {
    helper::start(&WATCH).map_err(Error::ClipboardHelper)
}

fn stop_helper() -> Result<(), Error> {
    if !control::send(HELPER, "stop") {
        return Ok(());
    }
    // Until it is gone, it could still add something.
    for _ in 0..100 {
        if Lock::claim(HELPER)?.is_some() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(Error::HelperStays)
}

fn store() -> Result<Store, Error> {
    // Without this folder there is no place that is emptied after logging out.
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or(Error::NoRuntimeFolder)?;
    let folder = PathBuf::from(runtime).join("seized-desktop-history");
    Store::open(folder).map_err(Error::Clips)
}

struct Clips(Store);

impl History for Clips {
    fn clips(&self) -> Vec<Clip> {
        self.0.clips()
    }

    fn picture(&self, id: u64) -> Option<Frame> {
        match self.0.get(id)? {
            Content::Png(picture) => png::decode(&picture),
            Content::Text(_) => None,
        }
    }

    fn delete(&mut self, id: u64) {
        // When this fails the clip shows up again the next time.
        let _ = self.0.delete(id);
    }
}
