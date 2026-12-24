use std::sync::Arc;

use desktop_ui::catalogue::{self, Choice};

use super::edit;
use crate::{
    error::Error,
    input,
    output::{clipboard, png},
    shelf::Shelf,
    single::Lock,
};

/// Opens the catalogue, and does what the user chose with a picture.
pub fn run(overlay: Option<Lock>) -> Result<(), Error> {
    let shelf = Arc::new(Shelf::open()?);
    let Some((choice, id)) = catalogue::open(shelf.clone())? else {
        return Ok(());
    };
    let path = shelf.path(&id);
    match choice {
        Choice::Edit => edit::run(Some(path), overlay),
        Choice::Copy => clipboard::copy_png(&png::encode(&input::open(path)?.frame)?),
        Choice::Pin => edit::pin(&input::open(path)?.frame, overlay),
    }
}
