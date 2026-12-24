use std::{path::PathBuf, sync::Arc};

use desktop_core::files::FileKind;

use crate::{
    disk,
    error::Error,
    send::{Parcel, Post},
};

pub fn run(files: Vec<PathBuf>) -> Result<(), Error> {
    let files = disk::choose(files, "Choose files to send", FileKind::Any, true, None)?;
    if files.is_empty() {
        return Ok(());
    }
    let parcel = |path: PathBuf| {
        let name = path.display().to_string();
        Parcel::new(path).map_err(|error| Error::Unreadable(name, error))
    };
    let parcels = files.into_iter().map(parcel).collect::<Result<_, _>>()?;
    let post = Post::open(parcels).map_err(Error::Post)?;
    Ok(desktop_ui::send::open(Arc::new(post))?)
}
