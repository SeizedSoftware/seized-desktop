use desktop_capture::{Capturer, Frozen};
use desktop_ui::{
    eyedropper::{self, Still},
    toast::{self, Notice},
};

use crate::{cli::CopyArgs, error::Error, output::clipboard, single::Lock};

/// Freezes the screen and copies the colour of the pixel the user clicks.
pub fn run(args: &CopyArgs, overlay: Option<Lock>) -> Result<(), Error> {
    let (frozen, stills) = stills()?;
    let Some(color) = eyedropper::pick(stills)? else {
        return Ok(());
    };
    drop(frozen);
    drop(overlay);

    println!("{color}");
    if !args.no_copy {
        clipboard::copy_text(&color)?;
        toast::say(Notice::new(format!("Copied {color}"), ""))?;
    }
    Ok(())
}

/// Freezes the screen, with a picture of each monitor.
pub fn stills() -> Result<(Frozen, Vec<Still>), Error> {
    let mut frozen = Capturer::connect()?.freeze()?;
    let monitors = frozen.monitors().into_iter().enumerate();
    let stills: Result<_, Error> = monitors
        .map(|(index, monitor)| {
            let frame = frozen.frame(index)?;
            Ok(Still { monitor, frame })
        })
        .collect();
    Ok((frozen, stills?))
}
