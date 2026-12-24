use desktop_capture::Capturer;
use desktop_core::{Area, Frame, desktop::Monitor};
use std::time::{Duration, Instant};

use desktop_ui::{
    Finish, pinned,
    region::{self, Next, Purpose, Selection},
    toast::{self, Notice},
    windows::{self, Offered},
};

use super::{delivery::Delivery, edit};
use crate::{
    cli::{RegionArgs, ScreenArgs},
    error::Error,
    recall,
    single::Lock,
};

pub fn screen(args: ScreenArgs) -> Result<(), Error> {
    let delivery = Delivery::plan(args.destination)?;
    wait(args.delay)?;
    let mut capturer = Capturer::connect()?;
    let frame = match &args.output {
        Some(name) => capturer.capture(name)?,
        None => capturer.capture_all()?,
    };
    delivery.deliver(&frame)
}

/// Freezes the screen, lets the user drag a box, and opens that part in the
/// editor. Nothing is saved or copied before they are done, so what they redact
/// never reaches the disk or the clipboard.
pub fn region(args: RegionArgs, overlay: Option<Lock>) -> Result<(), Error> {
    let mut delivery = Delivery::plan(args.destination)?;
    wait(args.delay)?;
    let mut frozen = Capturer::connect()?.freeze()?;
    let monitors = frozen.monitors();

    let edits = delivery.edit && !args.no_edit;
    let purpose = Purpose::Screenshot { edits };
    let Some(selection) = region::select(&monitors, purpose, recall::last(&monitors))? else {
        return Ok(());
    };
    let Selection {
        monitor,
        area,
        next,
        ..
    } = selection;
    if let Some(monitor) = monitors.get(monitor) {
        recall::remember(monitor, area);
    }
    let frame = frozen.frame(monitor)?.crop(area)?;
    // The screen comes back to life under the editor.
    drop(frozen);
    if let Next::Finish(finish) = next {
        delivery.follow(finish)?;
        return delivery.deliver(&frame);
    }
    match monitors.get(monitor) {
        Some(monitor) => finish(frame, monitor, Some(area), delivery, edits, overlay),
        None => delivery.deliver(&frame),
    }
}

/// Takes every open window first, then shows them to choose one: what is
/// chosen is the window as it was when the chooser opened.
pub fn window(args: RegionArgs, overlay: Option<Lock>) -> Result<(), Error> {
    let delivery = Delivery::plan(args.destination)?;
    wait(args.delay)?;
    let mut capturer = Capturer::connect()?;
    let monitors = capturer.monitors();
    let mut offered = Vec::new();
    for window in capturer.windows()? {
        // A window that closed or hides itself meanwhile is left out.
        if let Ok(picture) = capturer.capture_window(&window.id) {
            offered.push(Offered {
                title: window.title,
                app: window.app,
                picture,
            });
        }
    }
    drop(capturer);
    let Some(index) = windows::choose(&offered)? else {
        return Ok(());
    };
    if index >= offered.len() {
        return Ok(());
    }
    let frame = offered.swap_remove(index).picture;
    drop(offered);
    let edits = delivery.edit && !args.no_edit;
    match monitors.first() {
        Some(monitor) => finish(frame, monitor, None, delivery, edits, overlay),
        None => delivery.deliver(&frame),
    }
}

/// Waits `seconds` before a screenshot. A short notice says so, and is gone
/// well before the picture is taken.
fn wait(seconds: u64) -> Result<(), Error> {
    if seconds == 0 {
        return Ok(());
    }
    let until = Instant::now() + Duration::from_secs(seconds);
    if seconds >= 3 {
        let unit = if seconds == 1 { "second" } else { "seconds" };
        toast::say(Notice::new(format!("Screenshot in {seconds} {unit}"), ""))?;
    }
    // The notice must have left the screen; the rest of the time is waited here.
    std::thread::sleep(
        until
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(300)),
    );
    Ok(())
}

/// Opens the editor, if that is wanted, and delivers the picture. `area` is where
/// it was on the monitor.
pub fn finish(
    mut frame: Frame,
    monitor: &Monitor,
    area: Option<Area>,
    mut delivery: Delivery,
    edits: bool,
    overlay: Option<Lock>,
) -> Result<(), Error> {
    let mut pins = false;
    if edits && delivery.edit {
        let Some((drawing, finish)) = edit::draw_on(&frame, Some(monitor))? else {
            return Ok(());
        };
        frame = desktop_annotate::render(&frame, &drawing)?;
        delivery.follow(finish)?;
        pins = finish == Finish::Pin;
    }
    delivery.deliver(&frame)?;
    if pins {
        // Or a pinned picture would keep the menu from opening.
        drop(overlay);
        pinned::show(&frame, monitor, area)?;
    }
    Ok(())
}
