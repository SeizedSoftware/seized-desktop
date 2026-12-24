//! What the emoji window shows, and how it answers typing, keys and the pointer.

use desktop_core::emoji::{self, Glyph, Group};
use iced::{keyboard, keyboard::key::Named};

/// Glyphs in a row of the grid.
pub const COLUMNS: usize = 20;
/// At most this many search results.
const FOUND: usize = 300;

/// A tab above the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Recent,
    Group(Group),
}

impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::Group(group) => group.label(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    Key(keyboard::Key, keyboard::Modifiers),
    Hover(usize),
    Pick(usize),
    Tab(Tab),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Focus,
    Close,
    Pick(&'static Glyph),
}

pub struct Picker {
    pub query: String,
    pub tab: Tab,
    pub tabs: Vec<Tab>,
    recent: Vec<&'static Glyph>,
    /// What the grid shows now: a tab, or what the search found.
    pub shown: Vec<&'static Glyph>,
    pub selected: usize,
}

impl Picker {
    pub fn new(recent: Vec<&'static Glyph>) -> Self {
        let mut tabs = Vec::new();
        if !recent.is_empty() {
            tabs.push(Tab::Recent);
        }
        tabs.extend(Group::ALL.map(Tab::Group));
        let tab = tabs.first().copied().unwrap_or(Tab::Group(Group::Smileys));
        let mut picker = Self {
            query: String::new(),
            tab,
            tabs,
            recent,
            shown: Vec::new(),
            selected: 0,
        };
        picker.refresh();
        picker
    }

    pub fn is_searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    pub fn current(&self) -> Option<&'static Glyph> {
        self.shown.get(self.selected).copied()
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Search(query) => {
                self.query = query;
                self.refresh();
            }
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Hover(index) => {
                if index < self.shown.len() {
                    self.selected = index;
                }
            }
            Input::Pick(index) => {
                if let Some(glyph) = self.shown.get(index) {
                    return Effect::Pick(glyph);
                }
            }
            Input::Tab(tab) => {
                self.query.clear();
                self.tab = tab;
                self.refresh();
                return Effect::Focus;
            }
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    fn refresh(&mut self) {
        self.shown = if self.is_searching() {
            emoji::find(&self.query, FOUND)
        } else {
            match self.tab {
                Tab::Recent => self.recent.clone(),
                Tab::Group(group) => emoji::in_group(group).collect(),
            }
        };
        self.selected = 0;
    }

    fn key(&mut self, key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Effect {
        let count = self.shown.len();
        let at = self.selected;
        match key.as_ref() {
            keyboard::Key::Named(Named::Escape) => return Effect::Close,
            keyboard::Key::Named(Named::Enter) => {
                return self.current().map_or(Effect::None, Effect::Pick);
            }
            keyboard::Key::Named(Named::Tab) => {
                let place = self
                    .tabs
                    .iter()
                    .position(|tab| *tab == self.tab)
                    .unwrap_or(0);
                let tabs = self.tabs.len();
                let next = if modifiers.shift() {
                    (place + tabs - 1) % tabs
                } else {
                    (place + 1) % tabs
                };
                if let Some(tab) = self.tabs.get(next).copied() {
                    return self.update(Input::Tab(tab));
                }
            }
            keyboard::Key::Named(Named::ArrowRight) if count > 0 => {
                self.selected = (at + 1).min(count - 1);
            }
            keyboard::Key::Named(Named::ArrowLeft) => self.selected = at.saturating_sub(1),
            keyboard::Key::Named(Named::ArrowDown) if count > 0 => {
                self.selected = (at + COLUMNS).min(count - 1);
            }
            keyboard::Key::Named(Named::ArrowUp) => self.selected = at.saturating_sub(COLUMNS),
            _ => {}
        }
        Effect::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(picker: &mut Picker, key: Named) -> Effect {
        picker.update(Input::Key(
            keyboard::Key::Named(key),
            keyboard::Modifiers::empty(),
        ))
    }

    #[test]
    fn opens_on_recent_when_there_is_any() {
        let recent = emoji::by_text(["😀"]);
        let picker = Picker::new(recent);
        assert_eq!(picker.tab, Tab::Recent);
        assert_eq!(picker.shown.len(), 1);
        assert_eq!(Picker::new(Vec::new()).tab, Tab::Group(Group::Smileys));
    }

    #[test]
    fn search_tabs_and_arrows() {
        let mut picker = Picker::new(Vec::new());
        key(&mut picker, Named::ArrowDown);
        assert_eq!(picker.selected, COLUMNS);
        key(&mut picker, Named::Tab);
        assert_eq!(picker.tab, Tab::Group(Group::People));
        assert_eq!(picker.selected, 0);
        picker.update(Input::Search("thumbs up".into()));
        let first = picker.current().map(|glyph| glyph.name);
        assert_eq!(first, Some("thumbs up"));
        assert!(matches!(key(&mut picker, Named::Enter), Effect::Pick(_)));
        assert_eq!(key(&mut picker, Named::Escape), Effect::Close);
    }
}
