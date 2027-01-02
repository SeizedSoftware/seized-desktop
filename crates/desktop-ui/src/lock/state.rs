//! What the lock screen shows, and what it does with the keys.

use std::time::{Duration, Instant};

use desktop_core::{Frame, desk::Clock};
use iced::{
    keyboard::{Key, Modifiers, key::Named},
    widget::image::Handle,
};

use crate::window;

/// What the program tells the lock screen.
#[derive(Debug, Clone)]
pub enum News {
    Clock(Clock),
    CapsLock(bool),
    /// What lies behind everything.
    Picture(Frame),
    /// The login has something to say while it checks.
    Said(String),
    Wrong(String),
    Right,
}

#[derive(Debug, Clone)]
pub(super) enum Input {
    News(News),
    Key(Key, Modifiers, Option<String>),
    /// A frame of a movement.
    Tick,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Effect {
    None,
    Check(String),
    Unlock,
}

/// How long the line shakes after a wrong password.
const SHAKE: Duration = Duration::from_millis(420);

pub(super) struct Locked {
    pub name: String,
    pub clock: Clock,
    pub caps_lock: bool,
    pub picture: Option<Handle>,
    pub typed: String,
    pub is_checking: bool,
    pub said: Option<String>,
    wrong_at: Option<Instant>,
}

impl Locked {
    pub fn new(name: String) -> Self {
        Self {
            name,
            clock: Clock::default(),
            caps_lock: false,
            picture: None,
            typed: String::new(),
            is_checking: false,
            said: None,
            wrong_at: None,
        }
    }

    pub fn update(&mut self, input: Input, now: Instant) -> Effect {
        match input {
            Input::News(news) => return self.hear(news, now),
            Input::Key(key, modifiers, text) => return self.press(&key, modifiers, text),
            Input::Tick => {
                if self.wrong_at.is_some_and(|at| now - at >= SHAKE) {
                    self.wrong_at = None;
                }
            }
        }
        Effect::None
    }

    fn hear(&mut self, news: News, now: Instant) -> Effect {
        match news {
            News::Clock(clock) => self.clock = clock,
            News::CapsLock(on) => self.caps_lock = on,
            News::Picture(picture) => self.picture = Some(window::handle(&picture)),
            News::Said(words) => self.said = Some(words),
            News::Wrong(words) => {
                self.is_checking = false;
                self.said = Some(words);
                self.wrong_at = Some(now);
            }
            // Only an answer to a question can open the screen.
            News::Right if self.is_checking => return Effect::Unlock,
            News::Right => {}
        }
        Effect::None
    }

    fn press(&mut self, key: &Key, modifiers: Modifiers, text: Option<String>) -> Effect {
        if self.is_checking {
            return Effect::None;
        }
        match key.as_ref() {
            // An empty one is a mistake, and would count as a wrong try.
            Key::Named(Named::Enter) if !self.typed.is_empty() => {
                self.is_checking = true;
                self.said = None;
                return Effect::Check(std::mem::take(&mut self.typed));
            }
            Key::Named(Named::Enter) => {}
            Key::Named(Named::Escape) => self.typed.clear(),
            Key::Named(Named::Backspace) if modifiers.control() => self.typed.clear(),
            Key::Named(Named::Backspace) => {
                self.typed.pop();
            }
            Key::Character("u" | "a") if modifiers.control() => self.typed.clear(),
            _ if modifiers.control() || modifiers.logo() => {}
            _ => {
                let letters = text.unwrap_or_default();
                let letters = letters.chars().filter(|letter| !letter.is_control());
                let before = self.typed.len();
                self.typed.extend(letters);
                if self.typed.len() > before {
                    self.said = None;
                }
            }
        }
        Effect::None
    }

    pub fn is_moving(&self) -> bool {
        self.wrong_at.is_some()
    }

    /// How far the line is from its place, in logical pixels.
    pub fn shake(&self, now: Instant) -> f32 {
        let Some(at) = self.wrong_at else {
            return 0.0;
        };
        let part = (now - at).as_secs_f32() / SHAKE.as_secs_f32();
        let swing = (part * std::f32::consts::TAU * 3.0).sin();
        swing * 14.0 * (1.0 - part).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locked() -> Locked {
        Locked::new("Kim".into())
    }

    fn type_in(locked: &mut Locked, words: &str) {
        for letter in words.chars() {
            let text = letter.to_string();
            let key = Key::Character(text.as_str().into());
            let _ = locked.press(&key, Modifiers::empty(), Some(text));
        }
    }

    fn named(locked: &mut Locked, key: Named) -> Effect {
        locked.press(&Key::Named(key), Modifiers::empty(), None)
    }

    #[test]
    fn only_a_right_answer_to_a_question_opens_it() {
        let mut locked = locked();
        let now = Instant::now();
        let right = || Input::News(News::Right);
        assert_eq!(locked.update(right(), now), Effect::None);
        assert_eq!(named(&mut locked, Named::Enter), Effect::None);
        type_in(&mut locked, "pässword 1");
        assert_eq!(
            named(&mut locked, Named::Enter),
            Effect::Check("pässword 1".into())
        );
        // Nothing of it stays here.
        assert_eq!(locked.typed, "");
        let wrong = Input::News(News::Wrong("No".into()));
        assert_eq!(locked.update(wrong, now), Effect::None);
        assert!(locked.is_moving());
        assert_eq!(locked.update(right(), now), Effect::None);
        locked.update(Input::Tick, now + SHAKE);
        assert!(!locked.is_moving());

        type_in(&mut locked, "b");
        assert_eq!(locked.said, None);
        assert_eq!(named(&mut locked, Named::Enter), Effect::Check("b".into()));
        assert_eq!(locked.update(right(), now), Effect::Unlock);
    }

    #[test]
    fn keys_while_it_checks_are_not_part_of_the_next_try() {
        let mut locked = locked();
        type_in(&mut locked, "a");
        let _ = named(&mut locked, Named::Enter);
        type_in(&mut locked, "bcd");
        assert_eq!(named(&mut locked, Named::Enter), Effect::None);
        assert_eq!(locked.typed, "");
    }

    #[test]
    fn what_was_typed_can_be_taken_back() {
        let mut locked = locked();
        type_in(&mut locked, "abc");
        let _ = named(&mut locked, Named::Backspace);
        assert_eq!(locked.typed, "ab");
        let _ = named(&mut locked, Named::Escape);
        assert_eq!(locked.typed, "");
        // Shortcuts are no letters.
        let _ = locked.press(
            &Key::Character("c".into()),
            Modifiers::CTRL,
            Some("\u{3}".into()),
        );
        let _ = named(&mut locked, Named::Shift);
        assert_eq!(locked.typed, "");
    }
}
