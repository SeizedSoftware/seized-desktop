//! What the timer window remembers and how it reacts.

use std::{rc::Rc, time::SystemTime};

use desktop_core::timer::{Request, Timer, TimerStore, countdown};
use iced::keyboard::{Key, key::Named};

use crate::widgets::Choice;

/// How many rows fit in the list.
pub const ROWS: usize = 8;

#[derive(Debug, Clone)]
pub enum Input {
    Type(String),
    Start,
    /// Counted from the first visible row.
    Cancel(usize),
    Scroll(isize),
    Key(Key),
    Tick,
    Close,
}

/// What the window has to do after an [`Input`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Started(Timer),
    Close,
}

pub struct Timers {
    pub query: String,
    pub problem: Option<String>,
    store: Rc<dyn TimerStore>,
    timers: Vec<Timer>,
    list: Choice,
    now: SystemTime,
}

impl Timers {
    pub fn new(store: Rc<dyn TimerStore>) -> Self {
        Self {
            query: String::new(),
            problem: None,
            timers: store.timers(),
            store,
            list: Choice::default(),
            now: SystemTime::now(),
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Type(query) => {
                self.query = query;
                self.problem = None;
            }
            Input::Start => {
                if self.query.trim().is_empty() {
                    return Effect::None;
                }
                let started = Request::parse(&self.query)
                    .ok_or_else(|| "Start with a time, such as 10m or 14:30".to_owned())
                    .and_then(|request| self.store.start(&request));
                match started {
                    Ok(timer) => return Effect::Started(timer),
                    Err(problem) => self.problem = Some(problem),
                }
            }
            Input::Cancel(row) => self.cancel(self.list.first() + row),
            Input::Scroll(rows) => {
                let row = self.list.selected.saturating_add_signed(rows);
                self.list.select(row, self.timers.len(), ROWS);
            }
            Input::Key(key) => match key.as_ref() {
                Key::Named(Named::Escape) => return Effect::Close,
                Key::Named(Named::ArrowUp) => return self.update(Input::Scroll(-1)),
                Key::Named(Named::ArrowDown) => return self.update(Input::Scroll(1)),
                // While there is text, the key belongs to that.
                Key::Named(Named::Delete) if self.query.is_empty() => {
                    self.cancel(self.list.selected);
                }
                _ => {}
            },
            Input::Tick => {
                self.now = SystemTime::now();
                self.refresh();
            }
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    /// The visible timers: what each is for, the time left, and whether it is
    /// selected.
    pub fn rows(&self) -> impl Iterator<Item = (&Timer, String, bool)> {
        let visible = self.timers.iter().enumerate();
        let visible = visible.skip(self.list.first()).take(ROWS);
        visible.map(|(index, timer)| {
            let left = self.left(timer.due);
            (timer, left, index == self.list.selected)
        })
    }

    pub fn is_empty(&self) -> bool {
        self.timers.is_empty()
    }

    /// What Enter would start: the time left, and when it rings.
    pub fn preview(&self) -> Option<(String, String)> {
        let request = Request::parse(&self.query)?;
        let due = self.store.due(request.when);
        Some((self.left(due), self.store.clock(due)))
    }

    fn left(&self, due: SystemTime) -> String {
        countdown(due.duration_since(self.now).unwrap_or_default())
    }

    fn cancel(&mut self, index: usize) {
        let Some(timer) = self.timers.get(index) else {
            return;
        };
        self.problem = self.store.cancel(&timer.id).err();
        self.refresh();
    }

    fn refresh(&mut self) {
        self.timers = self.store.timers();
        self.list
            .select(self.list.selected, self.timers.len(), ROWS);
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, time::Duration};

    use desktop_core::timer::When;

    use super::*;

    struct Memory(RefCell<Vec<Timer>>);

    impl TimerStore for Memory {
        fn timers(&self) -> Vec<Timer> {
            self.0.borrow().clone()
        }

        fn start(&self, request: &Request) -> Result<Timer, String> {
            let timer = timer(&request.text);
            self.0.borrow_mut().push(timer.clone());
            Ok(timer)
        }

        fn cancel(&self, id: &str) -> Result<(), String> {
            self.0.borrow_mut().retain(|timer| timer.id != id);
            Ok(())
        }

        fn due(&self, when: When) -> SystemTime {
            match when {
                When::After(time) => SystemTime::now() + time,
                When::At { .. } => SystemTime::now(),
            }
        }

        fn clock(&self, _: SystemTime) -> String {
            "12:00".into()
        }
    }

    fn timer(text: &str) -> Timer {
        Timer {
            id: text.into(),
            due: SystemTime::now() + Duration::from_secs(60),
            text: text.into(),
        }
    }

    #[test]
    fn enter_starts_only_what_has_a_time() {
        let mut window = Timers::new(Rc::new(Memory(RefCell::default())));
        assert_eq!(window.update(Input::Start), Effect::None);
        assert_eq!(window.problem, None);
        window.update(Input::Type("tea".into()));
        assert_eq!(window.update(Input::Start), Effect::None);
        assert!(window.problem.is_some() && window.preview().is_none());
        window.update(Input::Type("5m tea".into()));
        assert_eq!(window.preview().unwrap().1, "12:00");
        let Effect::Started(started) = window.update(Input::Start) else {
            panic!("nothing started");
        };
        assert_eq!(started.text, "tea");
    }

    #[test]
    fn delete_cancels_unless_there_is_text_to_delete() {
        let given = ["a", "b"].map(timer).to_vec();
        let mut window = Timers::new(Rc::new(Memory(RefCell::new(given))));
        let delete = Input::Key(Key::Named(Named::Delete));
        window.update(Input::Type("5".into()));
        window.update(delete.clone());
        assert_eq!(window.rows().count(), 2);
        window.update(Input::Type(String::new()));
        window.update(Input::Key(Key::Named(Named::ArrowDown)));
        window.update(delete.clone());
        let (left, _, is_selected) = window.rows().next().unwrap();
        assert_eq!((left.text.as_str(), is_selected), ("a", true));
        window.update(delete.clone());
        window.update(delete);
        assert!(window.is_empty());
    }
}
