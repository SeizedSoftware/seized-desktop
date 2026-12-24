//! Remembers what was copied.
//!
//! [`Watcher`] follows the clipboard and puts what it sees in a [`Store`].
//! See `docs/adr/0010-clipboard-history.md`.

mod store;
mod watcher;

pub use store::{Content, Store};
pub use watcher::{Cancel, Watcher};

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("could not keep the clipboard history")]
    Store(#[from] std::io::Error),
    #[error("could not follow the clipboard")]
    Clipboard(#[from] wl_clipboard_rs::paste::Error),
}
