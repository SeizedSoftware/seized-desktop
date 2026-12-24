use std::sync::mpsc;

use desktop_capture::Capturer;
use desktop_ui::{
    region::{self, Purpose, Selection},
    toast::{self, Notice},
};

use crate::{cli::CopyArgs, error::Error, output::clipboard, qr, single::Lock};

/// Lets the user select a region and copies what the QR code in it says. It
/// shows that too, and never opens a link by itself.
pub fn run(args: &CopyArgs, overlay: Option<Lock>) -> Result<(), Error> {
    let mut frozen = Capturer::connect()?.freeze()?;
    let monitors = frozen.monitors();
    let Some(Selection { monitor, area, .. }) = region::select(&monitors, Purpose::Code, None)?
    else {
        return Ok(());
    };
    let frame = frozen.frame(monitor)?.crop(area)?;
    drop(frozen);
    drop(overlay);

    let codes = qr::read(&frame);
    let text = codes.join("\n");
    let notice = if codes.is_empty() {
        Notice::new(
            "No QR code found",
            "Select all of it. The clipboard was left as it was.",
        )
    } else {
        println!("{text}");
        if !args.no_copy {
            clipboard::copy_text(&text)?;
        }
        let verb = if args.no_copy { "Read" } else { "Copied" };
        let title = match codes.len() {
            1 => format!("{verb} the QR code"),
            count => format!("{verb} {count} QR codes"),
        };
        Notice::new(title, &text)
    };
    let (done, next) = mpsc::channel();
    let _ = done.send(notice.clone());
    let name = monitors.get(monitor).map(|monitor| monitor.name.as_str());
    Ok(toast::show(name, notice, next)?)
}
