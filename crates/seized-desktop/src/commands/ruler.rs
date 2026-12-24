use desktop_ui::{
    ruler,
    toast::{self, Notice},
};

use super::color;
use crate::{cli::CopyArgs, error::Error, output::clipboard, single::Lock};

/// Freezes the screen and copies the size of what the user measures.
pub fn run(args: &CopyArgs, overlay: Option<Lock>) -> Result<(), Error> {
    let (frozen, stills) = color::stills()?;
    let Some(size) = ruler::measure(stills)? else {
        return Ok(());
    };
    drop(frozen);
    drop(overlay);

    println!("{size}");
    if !args.no_copy {
        clipboard::copy_text(&size)?;
        toast::say(Notice::new(format!("Copied {size}"), ""))?;
    }
    Ok(())
}
