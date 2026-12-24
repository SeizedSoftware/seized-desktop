use std::{sync::mpsc, thread};

use desktop_capture::Capturer;
use desktop_core::{Config, Frame};
use desktop_ui::{
    region::{self, Purpose, Selection},
    toast::{self, Notice},
};

use crate::{cli::CopyArgs, error::Error, ocr, output::clipboard, single::Lock};

/// Lets the user select a region and copies the text in it. `overlay` is let go
/// once the region is chosen.
pub fn run(args: &CopyArgs, overlay: Option<Lock>) -> Result<(), Error> {
    let languages = ocr::languages(&Config::load()?.text.languages)?;
    let mut frozen = Capturer::connect()?.freeze()?;
    let monitors = frozen.monitors();
    let Some(Selection { monitor, area, .. }) = region::select(&monitors, Purpose::Text, None)?
    else {
        return Ok(());
    };
    let frame = frozen.frame(monitor)?.crop(area)?;
    drop(frozen);
    drop(overlay);

    let copies = !args.no_copy;
    let (done, next) = mpsc::channel();
    let reader = thread::spawn(move || {
        let text = read(&frame, &languages, copies)?;
        // Without a window, the text itself still counts.
        let _ = done.send(describe(&text, copies));
        Ok::<_, Error>(text)
    });
    let name = monitors.get(monitor).map(|monitor| monitor.name.as_str());
    let shown = toast::show(name, Notice::new("Reading text", ""), next);
    match reader.join() {
        Ok(text) => println!("{}", text?),
        Err(panic) => std::panic::resume_unwind(panic),
    }
    Ok(shown?)
}

fn read(frame: &Frame, languages: &str, copies: bool) -> Result<String, Error> {
    let text = ocr::read(frame, languages)?;
    // Finding nothing must not cost the user what they copied before.
    if copies && !text.is_empty() {
        clipboard::copy_text(&text)?;
    }
    Ok(text)
}

fn describe(text: &str, copies: bool) -> Notice {
    if text.is_empty() {
        return Notice::new("No text found", "The clipboard was left as it was.");
    }
    let count = text.split_whitespace().count();
    let words = if count == 1 { "word" } else { "words" };
    let verb = if copies { "Copied" } else { "Found" };
    Notice::new(format!("{verb} {count} {words}"), text)
}
