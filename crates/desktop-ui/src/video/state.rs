//! What the video editor remembers and how it reacts. Draws nothing.
//!
//! A video is cut into parts at the moments the user splits it. Each part is
//! kept or left out, and the kept ones are joined when the file is written.

use std::time::{Duration, Instant};

use iced::{
    keyboard::{Key, Modifiers, key::Named},
    widget::image,
};

/// No part is shorter than this, in seconds.
const SHORTEST: f32 = 0.2;
/// The smallest crop, from 0 to 1 of the picture.
const SMALLEST_CROP: f32 = 0.04;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Same,
    /// Small enough to send in a chat.
    Small,
    Gif,
}

impl Format {
    pub const ALL: [Self; 3] = [Self::Same, Self::Small, Self::Gif];
}

/// A part of the picture, each side from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Crop {
    fn between(a: (f32, f32), b: (f32, f32)) -> Self {
        Self {
            left: a.0.min(b.0).clamp(0.0, 1.0),
            top: a.1.min(b.1).clamp(0.0, 1.0),
            right: a.0.max(b.0).clamp(0.0, 1.0),
            bottom: a.1.max(b.1).clamp(0.0, 1.0),
        }
    }

    fn is_large_enough(&self) -> bool {
        self.right - self.left >= SMALLEST_CROP && self.bottom - self.top >= SMALLEST_CROP
    }
}

/// One moment of the video.
#[derive(Debug, Clone)]
pub struct Picture {
    pub whole: image::Handle,
    /// For the timeline.
    pub small: image::Handle,
}

/// A stretch between two splits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// In seconds.
    pub from: f32,
    pub to: f32,
    pub kept: bool,
}

#[derive(Debug, Clone)]
pub enum Input {
    /// Show this moment, from 0 to 1.
    Seek(f32),
    Split,
    /// Leave out the part that is shown, or keep it again.
    Toggle,
    /// Leave out or keep this part.
    TogglePart(usize),
    Play,
    Mute,
    /// Start or stop choosing a crop.
    Cropping,
    /// Where a crop starts and where it is dragged, from 0 to 1 of the picture.
    CropFrom(f32, f32),
    CropTo(f32, f32),
    ClearCrop,
    Undo,
    Format(Format),
    Save,
    Key(Key, Modifiers),
    Tick(Instant),
    Loaded(Vec<Picture>),
    AllLoaded,
    /// How far the new file is.
    Progress(f32),
    Failed(String),
    Close,
}

/// What to write.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub parts: Vec<(Duration, Duration)>,
    pub crop: Option<Crop>,
    pub mute: bool,
    pub format: Format,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    Close,
    Save(Plan),
}

/// What undo goes back to.
#[derive(Debug, Clone, PartialEq)]
struct Edit {
    splits: Vec<f32>,
    left_out: Vec<bool>,
    crop: Option<Crop>,
    mute: bool,
}

pub struct Editor {
    pub name: String,
    /// The width and height of the video, in pixels.
    pub size: (u32, u32),
    /// Of the whole video, in seconds.
    length: f32,
    edit: Edit,
    history: Vec<Edit>,
    /// The moment that is shown.
    position: f32,
    playing: Option<Instant>,
    pub cropping: bool,
    /// Where a crop drag started, and whether it changed the crop yet.
    crop_from: Option<((f32, f32), bool)>,
    pub format: Format,
    pictures: Vec<Picture>,
    expected: usize,
    opened: Instant,
    /// While the new file is being written.
    pub progress: Option<f32>,
    pub problem: Option<String>,
}

impl Editor {
    /// `expected` is how many pictures will come.
    pub fn new(name: String, size: (u32, u32), length: Duration, expected: usize) -> Self {
        let length = length.as_secs_f32().max(SHORTEST);
        Self {
            name,
            size,
            length,
            edit: Edit {
                splits: Vec::new(),
                left_out: vec![false],
                crop: None,
                mute: false,
            },
            history: Vec::new(),
            position: 0.0,
            playing: None,
            cropping: false,
            crop_from: None,
            format: Format::Same,
            pictures: Vec::new(),
            expected: expected.max(1),
            opened: Instant::now(),
            progress: None,
            problem: None,
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Loaded(pictures) => self.pictures.extend(pictures),
            Input::AllLoaded => self.expected = self.pictures.len().max(1),
            Input::Progress(part) => self.progress = self.progress.map(|_| part),
            Input::Failed(problem) => {
                self.progress = None;
                self.problem = Some(problem);
            }
            Input::Tick(now) => self.tick(now),
            Input::Close => return Effect::Close,
            Input::Key(Key::Named(Named::Escape), _) if self.cropping => self.cropping = false,
            Input::Key(Key::Named(Named::Escape), _) => return Effect::Close,
            // Nothing may change while the file is being written.
            _ if self.progress.is_some() => {}
            Input::Seek(at) => self.seek(at * self.length),
            Input::Split => self.split(),
            Input::Toggle => self.toggle(self.part_at(self.position)),
            Input::TogglePart(part) => self.toggle(part),
            Input::Play => self.play(),
            Input::Mute => {
                self.remember();
                self.edit.mute = !self.edit.mute;
            }
            Input::Cropping => self.cropping = !self.cropping,
            Input::CropFrom(x, y) => {
                self.playing = None;
                self.crop_from = Some(((x, y), false));
            }
            Input::CropTo(x, y) => self.crop_to(x, y),
            Input::ClearCrop => {
                if self.edit.crop.is_some() {
                    self.remember();
                    self.edit.crop = None;
                }
            }
            Input::Undo => self.undo(),
            Input::Format(format) => self.format = format,
            Input::Save => return self.save(),
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
        }
        Effect::None
    }

    pub fn since_opened(&self) -> Duration {
        self.opened.elapsed()
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    pub fn is_muted(&self) -> bool {
        self.edit.mute
    }

    pub fn crop(&self) -> Option<Crop> {
        self.edit.crop
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    /// Where the moment that is shown is, from 0 to 1.
    pub fn place(&self) -> f32 {
        self.position / self.length
    }

    pub fn parts(&self) -> Vec<Part> {
        let edges: Vec<f32> = std::iter::once(0.0)
            .chain(self.edit.splits.iter().copied())
            .chain([self.length])
            .collect();
        edges
            .windows(2)
            .zip(&self.edit.left_out)
            .map(|(edge, left_out)| Part {
                from: edge[0],
                to: edge[1],
                kept: !left_out,
            })
            .collect()
    }

    /// The part that is shown.
    pub fn current(&self) -> usize {
        self.part_at(self.position)
    }

    /// How long the new file will be, in seconds.
    pub fn kept(&self) -> f32 {
        let parts = self.parts();
        parts
            .iter()
            .filter(|part| part.kept)
            .map(|part| part.to - part.from)
            .sum()
    }

    /// The moment that is shown, and the length of the video, to read.
    pub fn times(&self) -> [String; 3] {
        [self.position, self.length, self.kept()].map(clock)
    }

    /// The picture at the moment that is shown.
    pub fn shown(&self) -> Option<&Picture> {
        self.picture(self.place())
    }

    /// The last one before this place, from 0 to 1.
    pub fn picture(&self, at: f32) -> Option<&Picture> {
        let index = (at * self.expected as f32) as usize;
        self.pictures.get(index.min(self.expected - 1))
    }

    pub fn loaded(&self) -> f32 {
        (self.pictures.len() as f32 / self.expected as f32).min(1.0)
    }

    fn part_at(&self, at: f32) -> usize {
        self.edit
            .splits
            .iter()
            .filter(|split| **split <= at)
            .count()
    }

    fn remember(&mut self) {
        self.history.push(self.edit.clone());
        self.problem = None;
    }

    fn undo(&mut self) {
        if let Some(edit) = self.history.pop() {
            self.edit = edit;
        }
    }

    fn seek(&mut self, at: f32) {
        self.playing = None;
        self.problem = None;
        self.position = at.clamp(0.0, self.length);
    }

    fn split(&mut self) {
        let at = self.position;
        let parts = self.parts();
        let part = parts[self.part_at(at)];
        if at - part.from < SHORTEST || part.to - at < SHORTEST {
            return;
        }
        self.remember();
        let index = self.part_at(at);
        self.edit.splits.insert(index, at);
        let left_out = self.edit.left_out[index];
        self.edit.left_out.insert(index, left_out);
    }

    fn toggle(&mut self, part: usize) {
        let Some(left_out) = self.edit.left_out.get(part).copied() else {
            return;
        };
        // Something is always kept.
        let kept = self.edit.left_out.iter().filter(|out| !**out).count();
        if !left_out && kept <= 1 {
            self.problem = Some("At least one part stays".to_owned());
            return;
        }
        self.remember();
        self.edit.left_out[part] = !left_out;
    }

    fn crop_to(&mut self, x: f32, y: f32) {
        let Some((from, changed)) = self.crop_from else {
            return;
        };
        let crop = Crop::between(from, (x, y));
        if !crop.is_large_enough() {
            return;
        }
        // One undo for the whole drag.
        if !changed {
            self.remember();
            self.crop_from = Some((from, true));
        }
        self.edit.crop = Some(crop);
    }

    fn play(&mut self) {
        if self.playing.take().is_some() {
            return;
        }
        if self.position >= self.length - 0.05 {
            self.position = 0.0;
        }
        self.skip_left_out();
        self.playing = Some(Instant::now());
    }

    fn tick(&mut self, now: Instant) {
        let Some(last) = &mut self.playing else {
            return;
        };
        self.position += now.saturating_duration_since(*last).as_secs_f32();
        *last = now;
        if self.position >= self.length {
            self.position = 0.0;
        }
        self.skip_left_out();
    }

    /// While playing, what is left out is not shown.
    fn skip_left_out(&mut self) {
        let parts = self.parts();
        let later = parts[self.part_at(self.position)..]
            .iter()
            .find(|part| part.kept);
        let first = parts.iter().find(|part| part.kept);
        let Some(part) = later.or(first) else { return };
        if self.position < part.from || self.position >= part.to {
            self.position = part.from;
        }
    }

    fn save(&mut self) -> Effect {
        self.playing = None;
        self.cropping = false;
        self.problem = None;
        self.progress = Some(0.0);
        let time = Duration::from_secs_f32;
        let mut parts: Vec<(Duration, Duration)> = Vec::new();
        for part in self.parts().into_iter().filter(|part| part.kept) {
            // Parts beside each other are one.
            match parts.last_mut() {
                Some(last) if last.1 == time(part.from) => last.1 = time(part.to),
                _ => parts.push((time(part.from), time(part.to))),
            }
        }
        Effect::Save(Plan {
            parts,
            crop: self.edit.crop,
            mute: self.edit.mute,
            format: self.format,
        })
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        let step = if modifiers.shift() { 1.0 } else { 0.1 };
        let input = match key.as_ref() {
            Key::Named(Named::ArrowLeft) => Input::Seek((self.position - step) / self.length),
            Key::Named(Named::ArrowRight) => Input::Seek((self.position + step) / self.length),
            // One picture back or on, at 30 a second.
            Key::Character(",") => Input::Seek((self.position - 1.0 / 30.0) / self.length),
            Key::Character(".") => Input::Seek((self.position + 1.0 / 30.0) / self.length),
            Key::Named(Named::Home) => Input::Seek(0.0),
            Key::Named(Named::End) => Input::Seek(1.0),
            Key::Named(Named::Space) => Input::Play,
            Key::Named(Named::Enter) => Input::Save,
            Key::Named(Named::Delete | Named::Backspace) => Input::Toggle,
            Key::Character("z") if modifiers.command() => Input::Undo,
            Key::Character("s") => Input::Split,
            Key::Character("m") => Input::Mute,
            Key::Character("c") => Input::Cropping,
            Key::Character("x") => Input::ClearCrop,
            Key::Character("1") => Input::Format(Format::Same),
            Key::Character("2") => Input::Format(Format::Small),
            Key::Character("3") => Input::Format(Format::Gif),
            _ => return Effect::None,
        };
        self.update(input)
    }
}

/// Minutes, seconds and tenths.
pub fn clock(seconds: f32) -> String {
    let tenths = (seconds * 10.0).round() as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        Editor::new("a.mp4".into(), (1920, 1080), Duration::from_secs(10), 10)
    }

    fn character(editor: &mut Editor, key: &str) -> Effect {
        editor.update(Input::Key(Key::Character(key.into()), Modifiers::empty()))
    }

    fn seconds(plan: &Plan) -> Vec<(f32, f32)> {
        plan.parts
            .iter()
            .map(|(from, to)| (from.as_secs_f32(), to.as_secs_f32()))
            .collect()
    }

    #[test]
    fn a_split_part_can_be_left_out_and_the_rest_is_joined() {
        let mut editor = editor();
        editor.update(Input::Seek(0.3));
        character(&mut editor, "s");
        editor.update(Input::Seek(0.6));
        character(&mut editor, "s");
        assert_eq!(editor.parts().len(), 3);
        editor.update(Input::Seek(0.45));
        editor.update(Input::Key(Key::Named(Named::Delete), Modifiers::empty()));
        assert_eq!(editor.times()[2], "0:07.0");
        let Effect::Save(plan) = editor.update(Input::Save) else {
            panic!("nothing to write");
        };
        assert_eq!(seconds(&plan), [(0.0, 3.0), (6.0, 10.0)]);
    }

    #[test]
    fn undo_brings_back_a_part_and_the_last_part_stays() {
        let mut editor = editor();
        editor.update(Input::Seek(0.5));
        editor.update(Input::Split);
        editor.update(Input::TogglePart(0));
        assert!(!editor.parts()[0].kept);
        editor.update(Input::TogglePart(1));
        assert!(editor.parts()[1].kept);
        assert!(editor.problem.is_some());
        editor.update(Input::Undo);
        assert!(editor.parts()[0].kept);
        editor.update(Input::Undo);
        assert_eq!(editor.parts().len(), 1);
        assert!(!editor.can_undo());
    }

    #[test]
    fn playing_skips_what_is_left_out() {
        let mut editor = editor();
        editor.update(Input::Seek(0.2));
        editor.update(Input::Split);
        editor.update(Input::Seek(0.5));
        editor.update(Input::Split);
        editor.update(Input::TogglePart(1));
        editor.update(Input::Seek(0.1));
        editor.update(Input::Play);
        let start = Instant::now();
        editor.update(Input::Tick(start));
        editor.update(Input::Tick(start + Duration::from_millis(1500)));
        assert_eq!(editor.current(), 2);
        assert!(editor.place() >= 0.5);
    }

    #[test]
    fn a_crop_is_dragged_and_undone_at_once() {
        let mut editor = editor();
        character(&mut editor, "c");
        assert!(editor.cropping);
        editor.update(Input::CropFrom(0.8, 0.9));
        editor.update(Input::CropTo(0.81, 0.9));
        assert_eq!(editor.crop(), None);
        editor.update(Input::CropTo(0.2, 0.1));
        editor.update(Input::CropTo(0.1, 0.1));
        let crop = editor.crop().unwrap();
        assert_eq!(
            (crop.left, crop.top, crop.right, crop.bottom),
            (0.1, 0.1, 0.8, 0.9)
        );
        editor.update(Input::Undo);
        assert_eq!(editor.crop(), None);
        character(&mut editor, "m");
        let Effect::Save(plan) = editor.update(Input::Save) else {
            panic!("nothing to write");
        };
        assert!(plan.mute);
        assert_eq!(seconds(&plan), [(0.0, 10.0)]);
    }

    #[test]
    fn nothing_changes_while_writing() {
        let mut editor = editor();
        editor.update(Input::Save);
        editor.update(Input::Seek(0.5));
        editor.update(Input::Split);
        assert_eq!(editor.parts().len(), 1);
        assert_eq!(editor.update(Input::Save), Effect::None);
        editor.update(Input::Failed("full".into()));
        assert!(editor.progress.is_none());
    }
}
