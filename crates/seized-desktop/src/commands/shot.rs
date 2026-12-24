use desktop_capture::Capturer;
use desktop_core::{Area, Frame, desktop::Monitor};
use desktop_ui::{
    Finish, pinned,
    region::{self, Next, Purpose, Selection},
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
