use std::{io, path::PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum HotkeyStoreError {
    #[error(
        "Seized Desktop can only set hotkeys on COSMIC; bind its commands in your desktop's settings"
    )]
    NotCosmic,
    #[error("there is no home folder to keep shortcuts in")]
    NoHome,
    #[error("the path of the seized-desktop program is not valid text")]
    ProgramPath,
    #[error("{hotkey} is already used by {user}")]
    Taken { hotkey: String, user: String },
    #[error("could not read {path}")]
    Read { path: PathBuf, source: io::Error },
    #[error("could not save {path}")]
    Write { path: PathBuf, source: io::Error },
    #[error("{path} is not a list of shortcuts Seized Desktop understands, so it was left alone")]
    Format { path: PathBuf },
}
