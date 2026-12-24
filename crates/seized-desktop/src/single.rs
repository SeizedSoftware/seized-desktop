//! Keeps something from running twice.

use std::{
    fs::{File, TryLockError},
    path::PathBuf,
};

use crate::error::Error;

/// Held while an overlay may be on screen: a hotkey makes it easy to open a
/// second one on top by accident.
pub const OVERLAY: &str = "seized-desktop";

/// The system releases it when the program ends, however it ends.
pub struct Lock {
    _file: File,
}

impl Lock {
    /// `None` when another Seized Desktop holds the lock with this name.
    pub fn claim(name: &str) -> Result<Option<Self>, Error> {
        let path = runtime_folder().join(name).with_extension("lock");
        let file = File::create(path).map_err(Error::Lock)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(Error::Lock(error)),
        }
    }
}

/// Private to the user, and emptied when they log out.
pub fn runtime_folder() -> PathBuf {
    // Wayland needs this folder too, so it is there.
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from)
}
