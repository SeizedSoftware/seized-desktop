//! What a region is selected for, and so what the user can do with it.

use iced::keyboard::{Key, Modifiers, key::Named};

use desktop_core::Sound;

use crate::Finish;

/// What to do with a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// The main choice: open the editor, start recording a video, or
    /// copy what is in it.
    Continue,
    /// Keep the screenshot as it is.
    Finish(Finish),
    /// Record a GIF.
    Gif,
    /// Turn this on or off, and go on selecting.
    Microphone,
    ComputerSound,
    /// Another time to wait, and go on selecting.
    Countdown,
}

/// What this machine can record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recorder {
    /// A GIF always works.
    pub mp4: bool,
    /// What is heard in an MP4. `None` when it cannot have sound.
    pub sound: Option<Sound>,
    /// The seconds before it starts.
    pub countdown: u32,
}

impl Recorder {
    fn next_countdown(self) -> u32 {
        match self.countdown {
            0 => 3,
            1..=3 => 5,
            4..=5 => 10,
            _ => 0,
        }
    }

    fn countdown_choice(self) -> Choice {
        let label = match self.countdown {
            0 => "Wait: no",
            3 => "Wait: 3 s",
            5 => "Wait: 5 s",
            10 => "Wait: 10 s",
            _ => "Wait: yes",
        };
        Choice {
            label,
            key: "W",
            next: Some(Next::Countdown),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// `edits` tells whether the editor opens next.
    Screenshot {
        edits: bool,
    },
    Record(Recorder),
    /// Copy the text in it.
    Text,
    /// Follow it while the user scrolls.
    Scroll,
    /// Copy what the QR code in it says.
    Code,
    /// Give it to a tool someone made.
    Run,
}

pub struct Choice {
    pub label: &'static str,
    /// The key that does the same.
    pub key: &'static str,
    /// `None` cancels.
    pub next: Option<Next>,
}

impl Purpose {
    pub fn choices(self) -> Vec<Choice> {
        let choice = |label, key, next| Choice { label, key, next };
        let mut choices = match self {
            Self::Screenshot { edits } => vec![
                choice(
                    if edits { "Preview" } else { "Done" },
                    "Enter",
                    Some(Next::Continue),
                ),
                choice("Copy", "Ctrl+C", Some(Next::Finish(Finish::Copy))),
                choice("Save", "Ctrl+S", Some(Next::Finish(Finish::Save))),
            ],
            Self::Record(
                recorder @ Recorder {
                    mp4: true, sound, ..
                },
            ) => {
                let mut choices = vec![
                    choice("Record video", "Enter", Some(Next::Continue)),
                    choice("Record GIF", "G", Some(Next::Gif)),
                ];
                if let Some(sound) = sound {
                    let pick = |on, yes, no| if on { yes } else { no };
                    let label = pick(sound.computer, "Sound: on", "Sound: off");
                    choices.push(choice(label, "S", Some(Next::ComputerSound)));
                    let label = pick(sound.microphone, "Mic: on", "Mic: off");
                    choices.push(choice(label, "M", Some(Next::Microphone)));
                }
                choices.push(recorder.countdown_choice());
                choices
            }
            Self::Text => vec![choice("Copy text", "Enter", Some(Next::Continue))],
            Self::Scroll => vec![choice("Start", "Enter", Some(Next::Continue))],
            Self::Code => vec![choice("Read code", "Enter", Some(Next::Continue))],
            Self::Run => vec![choice("Run", "Enter", Some(Next::Continue))],
            Self::Record(recorder @ Recorder { mp4: false, .. }) => vec![
                choice("Record GIF", "Enter", Some(Next::Gif)),
                recorder.countdown_choice(),
            ],
        };
        choices.push(choice("Cancel", "Esc", None));
        choices
    }

    /// After [`Next::Microphone`], [`Next::ComputerSound`] or
    /// [`Next::Countdown`]. `None` for anything
    /// that ends selecting.
    pub fn toggled(self, next: Next) -> Option<Self> {
        let Self::Record(mut recorder) = self else {
            return None;
        };
        if next == Next::Countdown {
            recorder.countdown = recorder.next_countdown();
            return Some(Self::Record(recorder));
        }
        let sound = recorder.sound.as_mut()?;
        let switch = match next {
            Next::Microphone => &mut sound.microphone,
            Next::ComputerSound => &mut sound.computer,
            _ => return None,
        };
        *switch = !*switch;
        Some(Self::Record(recorder))
    }

    /// What the user sees before there is a selection.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Screenshot { .. } => "Drag to select    Esc to cancel",
            Self::Scroll => "Drag around the part that scrolls    Esc to cancel",
            Self::Code => "Drag around the QR code    Esc to cancel",
            Self::Text => "Drag over the text    Esc to cancel",
            Self::Run => "Drag over what the tool gets    Esc to cancel",
            Self::Record(_) => "Drag to select what to record    Esc to cancel",
        }
    }

    /// The choice a key stands for.
    pub fn choice(self, key: &Key, modifiers: Modifiers) -> Option<Choice> {
        let name = match key.as_ref() {
            Key::Named(Named::Enter) => "Enter".to_owned(),
            Key::Named(Named::Escape) => "Esc".to_owned(),
            Key::Character(key) if modifiers.control() => format!("Ctrl+{}", key.to_uppercase()),
            Key::Character(key) => key.to_uppercase(),
            _ => return None,
        };
        self.choices().into_iter().find(|choice| choice.key == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_do_what_their_button_does() {
        let press = |purpose: Purpose, key: &str, modifiers| {
            let choice = purpose.choice(&Key::Character(key.into()), modifiers);
            choice.map(|choice| choice.next)
        };
        let shot = Purpose::Screenshot { edits: true };
        let copy = Some(Some(Next::Finish(Finish::Copy)));
        assert_eq!(press(shot, "c", Modifiers::CTRL), copy);
        assert_eq!(press(shot, "c", Modifiers::empty()), None);
        let mut record = Purpose::Record(Recorder {
            mp4: true,
            sound: Some(Sound::NONE),
            countdown: 0,
        });
        assert_eq!(
            press(record, "g", Modifiers::empty()),
            Some(Some(Next::Gif))
        );
        assert_eq!(record.toggled(Next::Gif), None);
        record = record.toggled(Next::Microphone).unwrap();
        let labels: Vec<_> = record.choices().iter().map(|choice| choice.label).collect();
        assert!(labels.contains(&"Mic: on") && labels.contains(&"Sound: off"));
        for seconds in [3, 5, 10, 0] {
            record = record.toggled(Next::Countdown).unwrap();
            assert!(matches!(record, Purpose::Record(now) if now.countdown == seconds));
        }
    }

    #[test]
    fn without_video_enter_records_a_gif() {
        let enter = Key::Named(Named::Enter);
        let choice = Purpose::Record(Recorder {
            mp4: false,
            sound: None,
            countdown: 0,
        })
        .choice(&enter, Modifiers::empty());
        assert_eq!(choice.unwrap().next, Some(Next::Gif));
    }
}
