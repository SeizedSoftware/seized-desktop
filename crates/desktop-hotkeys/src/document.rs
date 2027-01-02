//! Edits COSMIC's list of shortcuts as text.
//!
//! The list holds every kind of action COSMIC knows, and will know. Reading it
//! into types and writing it back would lose what Seized Desktop has not heard of, so
//! only Seized Desktop's own entries are touched and the rest stays byte for byte.

use std::{ops::Range, path::Path};

use desktop_core::hotkey::{Hotkey, Modifiers, Target};
use serde::Deserialize;

use super::command;

/// The text of a shortcuts file: `{ binding: action, ... }`.
#[derive(Debug, Clone)]
pub struct Document {
    text: String,
    entries: Vec<Entry>,
    /// Where the closing brace is.
    end: usize,
}

#[derive(Debug, Clone)]
struct Entry {
    /// From the space before the entry up to and including its comma. Comments
    /// before it stay when it is removed.
    span: Range<usize>,
    /// `None` when Seized Desktop cannot express the combination.
    hotkey: Option<Hotkey>,
    action: String,
    /// Where the action starts.
    action_at: usize,
}

/// COSMIC's notation for a combination.
#[derive(Deserialize)]
struct Binding {
    modifiers: Vec<Modifier>,
    #[serde(default)]
    key: Option<String>,
}

#[derive(Deserialize, PartialEq)]
enum Modifier {
    Super,
    Ctrl,
    Alt,
    Shift,
}

impl Document {
    /// `None` when the text does not have the expected shape.
    pub fn parse(text: String) -> Option<Self> {
        let text = if text.trim().is_empty() {
            "{\n}\n".to_owned()
        } else {
            text
        };
        let (entries, end) = scan(&text)?;
        Some(Self { text, entries, end })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn find(&self, target: Target) -> Option<Hotkey> {
        self.entries
            .iter()
            .filter(|entry| entry.starts(target))
            .find_map(|entry| entry.hotkey.clone())
    }

    /// What a combination does, unless that is nothing.
    pub fn user_of(&self, hotkey: &Hotkey) -> Option<String> {
        self.entry(hotkey)
            .filter(|entry| !entry.is_off())
            .map(|entry| entry.command().unwrap_or_else(|| entry.action.clone()))
    }

    pub fn turns_off(&self, hotkey: &Hotkey) -> bool {
        self.entry(hotkey).is_some_and(Entry::is_off)
    }

    /// The document without the target's hotkeys.
    pub fn remove(&self, target: Target) -> Self {
        self.without(|entry| entry.starts(target))
    }

    /// The document with a new hotkey at the end, in COSMIC's own layout.
    pub fn add(&self, hotkey: &Hotkey, command: &str, description: &str) -> Self {
        // Replace an entry that only turned the combination off.
        let base = self.without(|entry| entry.hotkey.as_ref() == Some(hotkey));
        let modifiers = names(hotkey.modifiers())
            .map(|name| format!("            {name},\n"))
            .collect::<String>();
        let entry = format!(
            "    (\n        modifiers: [\n{modifiers}        ],\n        key: {:?},\n        \
             description: Some({description:?}),\n    ): Spawn({command:?}),\n",
            hotkey.key(),
        );

        let before = base.text[..base.end].trim_end();
        // The last entry may lack a comma; a comment after it may hide one.
        let needs_comma = base
            .entries
            .last()
            .is_some_and(|last| !base.text[last.span.clone()].ends_with(','));
        let (head, tail) = if needs_comma {
            let last = base.entries.last().map_or(0, |entry| entry.span.end);
            (&before[..last], &before[last..])
        } else {
            (before, "")
        };
        let comma = if needs_comma { "," } else { "" };
        let text = format!("{head}{comma}{tail}\n{entry}{}", &base.text[base.end..]);
        // The text is built from a parsed document and a checked entry. Should
        // it not parse after all, change nothing.
        Self::parse(text).unwrap_or(base)
    }

    /// The document in which our hotkeys start `program`, as the shell reads
    /// it. They keep their keys, also when a target has more than one. `None`
    /// when they all do so already.
    pub fn starting(&self, program: &str) -> Option<Self> {
        let mut text = self.text.clone();
        let mut has_changed = false;
        for entry in self.entries.iter().rev() {
            let Some(target) = Target::all().find(|target| entry.starts(*target)) else {
                continue;
            };
            let command = command(program, target);
            if entry.command().as_ref() == Some(&command) {
                continue;
            }
            let place = entry.action_at;
            text.replace_range(
                place..place + entry.action.len(),
                &format!("Spawn({command:?})"),
            );
            has_changed = true;
        }
        Self::parse(text).filter(|_| has_changed)
    }

    fn without(&self, unwanted: impl Fn(&Entry) -> bool) -> Self {
        let mut text = self.text.clone();
        for entry in self.entries.iter().rev().filter(|entry| unwanted(entry)) {
            text.replace_range(entry.span.clone(), "");
        }
        Self::parse(text).unwrap_or_else(|| self.clone())
    }

    fn entry(&self, hotkey: &Hotkey) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.hotkey.as_ref() == Some(hotkey))
    }
}

impl Entry {
    fn is_off(&self) -> bool {
        self.action == "Disable"
    }

    fn command(&self) -> Option<String> {
        let argument = self.action.strip_prefix("Spawn")?.trim();
        ron::from_str(argument.strip_prefix('(')?.strip_suffix(')')?).ok()
    }

    /// Whether this starts `target` with a `seized-desktop` program, at any path, so
    /// a hotkey is still recognised after the program has moved.
    fn starts(&self, target: Target) -> bool {
        self.command().is_some_and(|command| {
            command
                .strip_suffix(target.arguments())
                .map(|program| program.trim().trim_matches('\''))
                .is_some_and(|program| {
                    Path::new(program).file_name() == Some("seized-desktop".as_ref())
                })
        })
    }
}

fn names(modifiers: Modifiers) -> impl Iterator<Item = &'static str> {
    [
        (modifiers.logo, "Super"),
        (modifiers.ctrl, "Ctrl"),
        (modifiers.alt, "Alt"),
        (modifiers.shift, "Shift"),
    ]
    .into_iter()
    .filter_map(|(held, name)| held.then_some(name))
}

fn read_binding(text: &str) -> Option<Hotkey> {
    let options =
        ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    let binding: Binding = options.from_str(text).ok()?;
    let held = |modifier| binding.modifiers.contains(&modifier);
    let modifiers = Modifiers {
        logo: held(Modifier::Super),
        ctrl: held(Modifier::Ctrl),
        alt: held(Modifier::Alt),
        shift: held(Modifier::Shift),
    };
    Hotkey::new(modifiers, &binding.key?).ok()
}

/// Finds the entries and the closing brace.
fn scan(text: &str) -> Option<(Vec<Entry>, usize)> {
    let mut entries = Vec::new();
    let mut depth = 0_usize;
    let mut colon = None;
    let mut content = None;
    let mut position = 0;

    while position < text.len() {
        let rest = &text[position..];
        let (length, kind) = token(rest)?;
        let here = position;
        position += length;
        match kind {
            Token::Skip => continue,
            Token::Open => {
                depth += 1;
                if depth == 1 {
                    if !rest.starts_with('{') {
                        return None;
                    }
                    continue;
                }
            }
            Token::Close => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    if let Some(first) = content {
                        let last = text[..here].trim_end().len();
                        // Comments after an entry without a comma are not part
                        // of it.
                        let end = end_of_action(text, colon?, last)?;
                        entries.push(entry(text, first, end, colon?, end)?);
                    }
                    return Some((entries, here));
                }
            }
            Token::Other if depth == 1 && rest.starts_with(':') => {
                colon = colon.or(Some(here));
            }
            Token::Other if depth == 1 && rest.starts_with(',') => {
                entries.push(entry(text, content?, position, colon?, here)?);
                (colon, content) = (None, None);
                continue;
            }
            Token::Other => {}
        }
        if depth == 0 {
            return None;
        }
        content = content.or(Some(here));
    }
    None
}

/// `first` and `last` enclose the entry; the action ends at `end`.
fn entry(text: &str, first: usize, last: usize, colon: usize, end: usize) -> Option<Entry> {
    let action = text.get(colon + 1..end)?;
    Some(Entry {
        span: text[..first].trim_end().len()..last,
        hotkey: read_binding(text.get(first..colon)?),
        action: action.trim().to_owned(),
        action_at: end - action.trim_start().len(),
    })
}

/// The end of the last token that is not a space or a comment.
fn end_of_action(text: &str, from: usize, to: usize) -> Option<usize> {
    let mut position = from;
    let mut end = from;
    while position < to {
        let (length, kind) = token(&text[position..])?;
        position += length;
        if !matches!(kind, Token::Skip) {
            end = position;
        }
    }
    Some(end)
}

enum Token {
    /// A space or a comment.
    Skip,
    Open,
    Close,
    Other,
}

/// The length and kind of the first token. Strings count as one token, so
/// brackets inside them do not confuse the scan.
fn token(text: &str) -> Option<(usize, Token)> {
    let first = text.chars().next()?;
    Some(match first {
        _ if first.is_whitespace() => (first.len_utf8(), Token::Skip),
        '/' if text.starts_with("//") => (text.find('\n').unwrap_or(text.len()), Token::Skip),
        '/' if text.starts_with("/*") => (text.find("*/")? + 2, Token::Skip),
        '"' => (string_length(text)?, Token::Other),
        '(' | '[' | '{' => (1, Token::Open),
        ')' | ']' | '}' => (1, Token::Close),
        _ => (first.len_utf8(), Token::Other),
    })
}

fn string_length(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices().skip(1) {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(index + 1),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Hotkey {
        text.parse().unwrap()
    }

    fn parse(text: &str) -> Document {
        Document::parse(text.to_owned()).unwrap()
    }

    #[test]
    fn hotkeys_move_to_another_program_and_the_rest_stays() {
        let old = r#"{
    // mine
    (modifiers: [Alt], key: "s"): Spawn("/old/seized-desktop laser"),
    (modifiers: [Alt], key: "l"):   Spawn("'/a b/seized-desktop' laser"), // twice
    (modifiers: [Super], key: "Up"): PreviousWorkspace,
    (modifiers: [Alt], key: "x"): Spawn("firefox")
}"#;
        let moved = parse(old).starting("/new one/seized-desktop").unwrap();
        let expected = old
            .replace(
                "/old/seized-desktop laser",
                "'/new one/seized-desktop' laser",
            )
            .replace("'/a b/", "'/new one/");
        assert_eq!(moved.text(), expected);
        assert!(moved.starting("/new one/seized-desktop").is_none());
        assert!(parse("").starting("/x/seized-desktop").is_none());
    }

    #[test]
    fn writes_what_cosmic_settings_would_write() {
        let document = parse("").add(
            &key("Super+Shift+I"),
            "/bin/seized-desktop",
            "Open Seized Desktop",
        );
        assert_eq!(
            document.text(),
            r#"{
    (
        modifiers: [
            Super,
            Shift,
        ],
        key: "i",
        description: Some("Open Seized Desktop"),
    ): Spawn("/bin/seized-desktop"),
}
"#
        );
        assert_eq!(document.find(Target::Menu), Some(key("Super+Shift+I")));
    }

    #[test]
    fn brackets_and_commas_in_strings_and_comments_are_text() {
        let document = parse(
            r#"{ // a, { comment
                (modifiers: [Super], key: "F1"): Spawn("echo \"}, {\" ("), /* , */
                (modifiers: [Super]): System(Launcher),
                (modifiers: [], key: "XF86AudioMute"): System(Mute),
            }"#,
        );
        assert_eq!(document.entries.len(), 3);
        assert_eq!(
            document.user_of(&key("Super+F1")).unwrap(),
            r#"echo "}, {" ("#
        );
    }

    #[test]
    fn adds_a_comma_after_an_entry_that_lacks_one() {
        let document = parse("{ (modifiers: [Alt], key: \"q\"): Close // no comma, yet\n}");
        let added = document.add(&key("Super+F1"), "seized-desktop", "x");
        assert_eq!(added.entries.len(), 2);
        assert_eq!(added.user_of(&key("Alt+Q")).unwrap(), "Close");
        assert_eq!(added.find(Target::Menu), Some(key("Super+F1")));
    }

    #[test]
    fn tells_its_own_commands_from_others() {
        let document = parse(
            r#"{ (modifiers: [Alt], key: "a"): Spawn("seized-desktop shot region"),
                 (modifiers: [Alt], key: "b"): Spawn("notseized-desktop"),
                 (modifiers: [Alt], key: "c"): Spawn("'/old place/seized-desktop'") }"#,
        );
        assert_eq!(document.find(Target::Menu), Some(key("Alt+C")));
        assert_eq!(document.remove(Target::Menu).entries.len(), 2);
    }

    #[test]
    fn refuses_text_of_another_shape() {
        for text in ["[1, 2]", "{ (modifiers: [", "{ nonsense }", "hello"] {
            assert!(Document::parse(text.to_owned()).is_none(), "{text:?}");
        }
    }
}
