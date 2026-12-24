//! What the image converter remembers and how it reacts. Draws nothing.

use desktop_core::files;
use iced::{
    keyboard::{Key, key::Named},
    widget::image,
};

use crate::widgets::Choice;

/// How many pictures are visible.
pub const ROWS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Every picture stays what it is.
    Keep,
    Jpeg,
    Webp,
    Png,
}

impl Format {
    pub const ALL: [Self; 4] = [Self::Keep, Self::Jpeg, Self::Webp, Self::Png];
}

/// How a picture is made smaller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    Original,
    /// The longest side, in pixels. Smaller pictures stay as they are.
    Longest(u32),
    Half,
}

impl Scale {
    pub const ALL: [Self; 5] = [
        Self::Original,
        Self::Longest(1920),
        Self::Longest(1280),
        Self::Longest(800),
        Self::Half,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Best,
    Good,
    Small,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::Best, Self::Good, Self::Small];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub format: Format,
    pub scale: Scale,
    pub quality: Quality,
}

/// What is known about a picture after a look at it.
#[derive(Debug, Clone)]
pub struct Look {
    pub picture: Option<image::Handle>,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

#[derive(Debug, Clone)]
pub enum Input {
    Format(Format),
    Scale(Scale),
    Quality(Quality),
    Scroll(isize),
    Start,
    Close,
    Key(Key),
    Looked(usize, Option<Look>),
    /// The size of the new file, or why there is none.
    Converted(usize, Result<u64, String>),
    /// Every picture was tried.
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    Convert(Options),
}

pub struct Row {
    pub name: String,
    pub look: Option<Look>,
    pub result: Option<Result<u64, String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Choosing,
    Working,
    Done,
}

pub struct Converter {
    rows: Vec<Row>,
    list: Choice,
    pub options: Options,
    pub phase: Phase,
}

impl Converter {
    pub fn new(names: Vec<String>) -> Self {
        let row = |name| Row {
            name,
            look: None,
            result: None,
        };
        Self {
            rows: names.into_iter().map(row).collect(),
            list: Choice::default(),
            options: Options {
                format: Format::Keep,
                scale: Scale::Original,
                quality: Quality::Good,
            },
            phase: Phase::Choosing,
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        let is_choosing = self.phase == Phase::Choosing;
        match input {
            Input::Close => return Effect::Close,
            Input::Key(key) => return self.key(&key),
            Input::Scroll(rows) => {
                let first = self.list.first().saturating_add_signed(rows);
                self.show(first);
            }
            Input::Looked(index, look) => {
                if let Some(row) = self.rows.get_mut(index) {
                    row.look = look;
                }
            }
            Input::Converted(index, result) => {
                if let Some(row) = self.rows.get_mut(index) {
                    row.result = Some(result);
                }
                self.list.select(index, self.rows.len(), ROWS);
            }
            Input::Finished => self.phase = Phase::Done,
            Input::Start if is_choosing => return self.start(),
            Input::Format(format) if is_choosing => self.options.format = format,
            Input::Scale(scale) if is_choosing => self.options.scale = scale,
            Input::Quality(quality) if is_choosing => self.options.quality = quality,
            Input::Start | Input::Format(_) | Input::Scale(_) | Input::Quality(_) => {}
        }
        Effect::None
    }

    /// The pictures that are visible.
    pub fn visible(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().skip(self.list.first()).take(ROWS)
    }

    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// How many were tried, and how many of those failed.
    pub fn tried(&self) -> (usize, usize) {
        let results = || self.rows.iter().filter_map(|row| row.result.as_ref());
        (
            results().count(),
            results().filter(|one| one.is_err()).count(),
        )
    }

    /// What the pictures that worked took before and take now.
    pub fn saved(&self) -> (String, String) {
        let worked = self.rows.iter().filter_map(|row| {
            let before = row.look.as_ref()?.bytes;
            Some((before, *row.result.as_ref()?.as_ref().ok()?))
        });
        let (before, after) = worked.fold((0, 0), |all, one| (all.0 + one.0, all.1 + one.1));
        (files::size(before), files::size(after))
    }

    fn show(&mut self, first: usize) {
        let last = self.rows.len().saturating_sub(ROWS);
        let first = first.min(last);
        self.list = Choice::default();
        self.list.select(first + ROWS - 1, self.rows.len(), ROWS);
    }

    fn start(&mut self) -> Effect {
        self.phase = Phase::Working;
        Effect::Convert(self.options)
    }

    fn key(&mut self, key: &Key) -> Effect {
        let is_choosing = self.phase == Phase::Choosing;
        match key.as_ref() {
            Key::Named(Named::Escape) => return Effect::Close,
            Key::Named(Named::Enter) if is_choosing => return self.start(),
            Key::Named(Named::Enter) if self.phase == Phase::Done => return Effect::Close,
            Key::Named(Named::ArrowDown) => self.show(self.list.first() + 1),
            Key::Named(Named::ArrowUp) => self.show(self.list.first().saturating_sub(1)),
            Key::Character("f") if is_choosing => {
                self.options.format = next(&Format::ALL, self.options.format);
            }
            Key::Character("s") if is_choosing => {
                self.options.scale = next(&Scale::ALL, self.options.scale);
            }
            Key::Character("q") if is_choosing => {
                self.options.quality = next(&Quality::ALL, self.options.quality);
            }
            _ => {}
        }
        Effect::None
    }
}

fn next<T: Copy + PartialEq>(all: &[T], now: T) -> T {
    let mut rest = all.iter().cycle().skip_while(|one| **one != now);
    rest.nth(1).copied().unwrap_or(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(converter: &mut Converter, key: Key) -> Effect {
        converter.update(Input::Key(key))
    }

    #[test]
    fn choices_go_round_and_stop_once_it_runs() {
        let mut converter = Converter::new(vec!["a.png".into()]);
        for _ in 0..4 {
            press(&mut converter, Key::Character("f".into()));
        }
        assert_eq!(converter.options.format, Format::Keep);
        press(&mut converter, Key::Character("s".into()));
        let effect = press(&mut converter, Key::Named(Named::Enter));
        assert_eq!(effect, Effect::Convert(converter.options));
        converter.update(Input::Format(Format::Png));
        assert_eq!(converter.options.format, Format::Keep);
        assert_eq!(converter.update(Input::Start), Effect::None);
    }

    #[test]
    fn only_what_worked_counts_as_saved() {
        let mut converter = Converter::new(vec!["a.png".into(), "b.png".into()]);
        for index in 0..2 {
            let look = Look {
                picture: None,
                width: 1,
                height: 1,
                bytes: 4_000_000,
            };
            converter.update(Input::Looked(index, Some(look)));
        }
        converter.update(Input::Converted(0, Ok(1_000_000)));
        converter.update(Input::Converted(1, Err("full".into())));
        assert_eq!(converter.saved(), ("4.0 MB".into(), "1.0 MB".into()));
        assert_eq!(converter.tried(), (2, 1));
    }
}
