//! What the window to send files remembers and how it reacts. Draws nothing.

use desktop_core::send::{Device, News, Progress};
use iced::keyboard::{Key, key::Named};

use crate::widgets::Choice;

/// How many devices are visible.
pub const ROWS: usize = 7;
/// A network with more than this is not somebody's home.
const MOST: usize = 50;

#[derive(Debug, Clone)]
pub enum Input {
    News(News),
    Click(usize),
    Send,
    Code(String),
    Cancel,
    Key(Key),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Give the field for the code the focus.
    AskCode,
    /// To this device, with a code when it wants one.
    Send(String, Option<String>),
    Cancel,
    Close,
}

#[derive(Default)]
pub struct Sender {
    pub devices: Vec<Device>,
    list: Choice,
    /// The last send.
    pub progress: Option<Progress>,
    pub code: String,
    /// What was fetched with the link.
    pub fetched: Vec<String>,
}

impl Sender {
    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::News(News::Found(device)) => self.add(device),
            Input::News(News::Progress(progress)) => {
                // Something that was stopped has no news any more.
                if self.is_busy() {
                    let asks = matches!(progress, Progress::NeedsCode(_));
                    self.progress = Some(progress);
                    if asks {
                        self.code.clear();
                        return Effect::AskCode;
                    }
                }
            }
            Input::News(News::Fetched(name)) => {
                if !self.fetched.contains(&name) {
                    self.fetched.push(name);
                }
            }
            Input::Click(row) => {
                if !self.is_busy() {
                    let before = self.list.selected;
                    self.list.point(row, self.devices.len());
                    if self.list.selected != before {
                        self.progress = None;
                    }
                }
            }
            Input::Send => return self.send(),
            Input::Code(code) => self.code = code,
            Input::Cancel => return self.cancel(),
            Input::Key(key) => return self.key(&key),
            Input::Close => return self.close(),
        }
        Effect::None
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.progress, Some(Progress::Asking | Progress::Sending(_)))
    }

    pub fn needs_code(&self) -> bool {
        matches!(self.progress, Some(Progress::NeedsCode(_)))
    }

    /// What is visible, and whether each is selected.
    pub fn rows(&self) -> impl Iterator<Item = (&Device, bool)> {
        let visible = self.devices.iter().enumerate();
        let visible = visible.skip(self.list.first()).take(ROWS);
        visible.map(|(row, device)| (device, row == self.list.selected))
    }

    fn add(&mut self, device: Device) {
        // The same one tells about itself again and again.
        if let Some(known) = self.devices.iter_mut().find(|one| one.id == device.id) {
            *known = device;
        } else if self.devices.len() < MOST {
            self.devices.push(device);
        }
    }

    fn send(&mut self) -> Effect {
        let Some(device) = self.devices.get(self.list.selected) else {
            return Effect::None;
        };
        if self.is_busy() {
            return Effect::None;
        }
        let code = self.needs_code().then(|| self.code.trim().to_owned());
        if code.as_ref().is_some_and(String::is_empty) {
            return Effect::None;
        }
        let id = device.id.clone();
        self.progress = Some(Progress::Asking);
        Effect::Send(id, code)
    }

    fn cancel(&mut self) -> Effect {
        self.progress = None;
        Effect::Cancel
    }

    fn close(&mut self) -> Effect {
        if self.is_busy() {
            self.cancel()
        } else {
            Effect::Close
        }
    }

    fn key(&mut self, key: &Key) -> Effect {
        match key.as_ref() {
            Key::Named(Named::Escape) => return self.close(),
            Key::Named(Named::Enter) => return self.send(),
            Key::Named(step @ (Named::ArrowDown | Named::ArrowUp)) if !self.is_busy() => {
                let count = self.devices.len().max(1);
                let step = if step == Named::ArrowDown {
                    1
                } else {
                    count - 1
                };
                let row = (self.list.selected + step) % count;
                self.list.select(row, count, ROWS);
                self.progress = None;
            }
            _ => {}
        }
        Effect::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(sender: &mut Sender, key: Named) -> Effect {
        sender.update(Input::Key(Key::Named(key)))
    }

    fn found(id: &str) -> Input {
        Input::News(News::Found(Device {
            id: id.into(),
            name: "Phone".into(),
            kind: String::new(),
        }))
    }

    #[test]
    fn a_phone_with_a_code_gets_it_the_second_time() {
        let mut sender = Sender::default();
        assert_eq!(press(&mut sender, Named::Enter), Effect::None);
        sender.update(found("a"));
        sender.update(found("a"));
        sender.update(found("b"));
        assert_eq!(sender.devices.len(), 2);
        press(&mut sender, Named::ArrowDown);
        assert_eq!(
            press(&mut sender, Named::Enter),
            Effect::Send("b".into(), None)
        );
        assert_eq!(press(&mut sender, Named::Enter), Effect::None);
        let asks = Input::News(News::Progress(Progress::NeedsCode(false)));
        assert_eq!(sender.update(asks), Effect::AskCode);
        assert_eq!(press(&mut sender, Named::Enter), Effect::None);
        sender.update(Input::Code("12".into()));
        let expected = Effect::Send("b".into(), Some("12".into()));
        assert_eq!(press(&mut sender, Named::Enter), expected);
    }

    #[test]
    fn escape_stops_sending_before_it_closes() {
        let mut sender = Sender::default();
        sender.update(found("a"));
        press(&mut sender, Named::Enter);
        assert_eq!(press(&mut sender, Named::Escape), Effect::Cancel);
        sender.update(Input::News(News::Progress(Progress::Sending(0.5))));
        assert!(!sender.is_busy());
        assert_eq!(press(&mut sender, Named::Escape), Effect::Close);
    }
}
