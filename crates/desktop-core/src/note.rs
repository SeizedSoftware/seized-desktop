//! Quick notes, and snippets: texts to copy again and again.

use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    Note,
    Snippet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// The name of its file, without the extension.
    pub id: String,
    pub text: String,
    pub changed: SystemTime,
}

/// Where notes are kept. Errors are messages for the user.
pub trait NoteStore {
    /// Newest first.
    fn notes(&self) -> Vec<Note>;
    /// Writes a note, or a new one without an `id`. Returns the id.
    fn save(&mut self, id: Option<&str>, text: &str) -> Result<String, String>;
    /// Puts a note away, so that [`restore`](Self::restore) can undo it.
    fn delete(&mut self, id: &str) -> Result<(), String>;
    fn restore(&mut self, id: &str) -> Result<(), String>;
}

/// Replaces `{date}` and `{time}` in a snippet, and leaves any other braces.
pub fn fill(text: &str, date: &str, time: &str) -> String {
    text.replace("{date}", date).replace("{time}", time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_places_are_filled_in() {
        let filled = fill("{date}, {time}: {name} {date}", "17-12-2026", "09:05");
        assert_eq!(filled, "17-12-2026, 09:05: {name} 17-12-2026");
    }
}
