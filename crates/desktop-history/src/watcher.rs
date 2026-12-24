//! Follows the clipboard.

use std::{
    io::{self, Read},
    sync::mpsc,
    thread,
    time::Duration,
};

use wl_clipboard_rs::{
    paste::Seat,
    watch::{self, CancelHandle, ClipboardEvent, ClipboardType, Offer},
};

use crate::{Content, HistoryError, Store};

/// Password managers offer this next to a password, to keep it out of
/// histories like this one. KDE came up with it; others use it too.
const SECRET: &str = "x-kde-passwordManagerHint";

const PNG: &str = "image/png";
const TEXT: [&str; 4] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];

/// Larger things are not remembered.
const MOST_TEXT: u64 = 1_000_000;
const MOST_PICTURE: u64 = 32_000_000;

/// How long a program may take to hand over what was copied.
const PATIENCE: Duration = Duration::from_secs(3);

pub struct Watcher(watch::Watcher);

/// Ends [`Watcher::run`], from any thread.
pub struct Cancel(CancelHandle);

impl Cancel {
    pub fn now(&self) {
        self.0.cancel();
    }
}

impl Watcher {
    pub fn connect() -> Result<Self, HistoryError> {
        let watcher = watch::Watcher::new(ClipboardType::Regular, Seat::Unspecified)?;
        Ok(Self(watcher))
    }

    pub fn cancel(&self) -> Cancel {
        Cancel(self.0.cancel_handle())
    }

    /// Puts everything that is copied in `store`, until cancelled or until the
    /// desktop session ends.
    pub fn run(mut self, store: &Store) -> Result<(), HistoryError> {
        while let Some(event) = self.0.next_event()? {
            let ClipboardEvent::Changed {
                mime_types,
                mut offer,
                ..
            } = event
            else {
                continue;
            };
            let Some(kind) = choose(&mime_types) else {
                continue;
            };
            // A program that fails to hand something over must not stop the
            // history; the next copy may go well.
            if let Some(content) = receive(&mut offer, kind)? {
                store.add(&content)?;
            }
        }
        Ok(())
    }
}

/// What to remember of everything a program offers. `None` for secrets, and for
/// things the history cannot show.
fn choose(offered: &[String]) -> Option<&'static str> {
    let has = |kind: &str| offered.iter().any(|offer| offer == kind);
    if has(SECRET) {
        return None;
    }
    // Programs that offer both, such as spreadsheets, mean the text.
    TEXT.into_iter().chain([PNG]).find(|kind| has(kind))
}

fn receive(offer: &mut Offer, kind: &'static str) -> Result<Option<Content>, HistoryError> {
    let pipe = offer.receive(kind)?;
    let most = if kind == PNG { MOST_PICTURE } else { MOST_TEXT };
    let (done, result) = mpsc::channel();
    // On a thread, so that a program that never finishes costs only a moment.
    thread::spawn(move || {
        // Nobody listens any more when it took too long.
        let _ = done.send(read(pipe, most));
    });
    let Ok(Ok(Some(bytes))) = result.recv_timeout(PATIENCE) else {
        return Ok(None);
    };
    Ok(if kind == PNG {
        Some(Content::Png(bytes))
    } else {
        String::from_utf8(bytes)
            .ok()
            .filter(|text| !text.trim().is_empty())
            .map(Content::Text)
    })
}

/// `None` when there is nothing, or more than `most` bytes.
fn read(source: impl Read, most: u64) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    source.take(most + 1).read_to_end(&mut bytes)?;
    Ok((!bytes.is_empty() && bytes.len() as u64 <= most).then_some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(offered: &[&str]) -> Option<&'static str> {
        let offered: Vec<_> = offered.iter().map(|kind| (*kind).to_owned()).collect();
        choose(&offered)
    }

    #[test]
    fn secrets_are_never_chosen() {
        assert_eq!(choice(&["text/plain", SECRET]), None);
        assert_eq!(choice(&[SECRET, "image/png"]), None);
    }

    #[test]
    fn text_goes_before_a_picture() {
        assert_eq!(choice(&["image/png", "UTF8_STRING"]), Some("UTF8_STRING"));
        assert_eq!(choice(&["text/html", "image/png"]), Some("image/png"));
        assert_eq!(choice(&["application/x-secret-sauce"]), None);
    }

    #[test]
    fn too_much_is_left_out_instead_of_cut_off() {
        assert_eq!(read(&b"abc"[..], 3).unwrap().unwrap(), b"abc");
        assert_eq!(read(&b"abcd"[..], 3).unwrap(), None);
        assert_eq!(read(&b""[..], 3).unwrap(), None);
    }
}
