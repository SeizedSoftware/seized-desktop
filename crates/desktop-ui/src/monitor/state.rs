//! What the system monitor remembers and how it reacts. Draws nothing.

use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

use desktop_core::meter::{Awake, Graphics, Program, Reading};
use iced::keyboard::{Key, Modifiers, key::Named};

use crate::widgets::Choice;

/// How many programs are visible.
pub const ROWS: usize = 9;
/// How many looks the graphs go back.
pub const HISTORY: usize = 60;

/// How long the switch keeps the screen on.
const HOUR: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Processor,
    Memory,
}

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    Read(Reading, Awake),
    Order(Order),
    Click(usize),
    Scroll(isize),
    /// Ask whether the selected program has to stop.
    Stop,
    Confirm,
    Keep,
    Awake,
    Key(Key, Modifiers),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    /// Stop this program, with force or not.
    Stop(String, bool),
    KeepAwake(Awake),
}

/// The graphs, the last value at the end. All from 0 to 1.
#[derive(Debug, Default)]
pub struct History {
    pub processor: VecDeque<f32>,
    pub memory: VecDeque<f32>,
    pub graphics: VecDeque<f32>,
    pub network: VecDeque<f32>,
}

/// What the question is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub name: String,
    pub processes: usize,
    /// It was asked to end before, and is still there.
    pub force: bool,
}

pub struct Monitor {
    pub query: String,
    pub reading: Option<Reading>,
    pub history: History,
    pub order: Order,
    pub awake: Awake,
    /// The programs that match, in order.
    shown: Vec<Program>,
    list: Choice,
    /// The selected one keeps its place by name, as the list moves.
    selected: Option<String>,
    pub question: Option<Question>,
    asked: HashSet<String>,
    pub problem: Option<String>,
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            reading: None,
            history: History::default(),
            order: Order::Processor,
            awake: None,
            shown: Vec::new(),
            list: Choice::default(),
            selected: None,
            question: None,
            asked: HashSet::new(),
            problem: None,
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Search(query) => {
                self.query = query;
                self.selected = None;
                self.sort();
            }
            Input::Read(reading, awake) => self.read(reading, awake),
            Input::Order(order) => self.set_order(order),
            Input::Click(row) => {
                self.list.point(row, self.shown.len());
                self.remember();
            }
            Input::Scroll(rows) => self.select(self.list.selected.saturating_add_signed(rows)),
            Input::Stop => self.ask(),
            Input::Confirm => return self.confirm(),
            Input::Keep => self.question = None,
            Input::Awake => return self.switch_awake(),
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    pub fn failed(&mut self, problem: String) {
        self.problem = Some(problem);
    }

    /// What is visible, and whether each is selected.
    pub fn rows(&self) -> impl Iterator<Item = (&Program, bool)> {
        let visible = self.shown.iter().enumerate();
        let visible = visible.skip(self.list.first()).take(ROWS);
        visible.map(|(row, program)| (program, row == self.list.selected))
    }

    pub fn can_stop(&self) -> bool {
        let program = self.shown.get(self.list.selected);
        program.is_some_and(|program| program.can_stop)
    }

    fn read(&mut self, reading: Reading, awake: Awake) {
        /// A full graph, in bytes per second.
        const FAST: f32 = 12_500_000.0;
        let busy = match reading.graphics {
            Some(Graphics::Awake { busy, .. }) => busy,
            _ => 0.0,
        };
        let traffic = (reading.received + reading.sent) as f32;
        for (graph, value) in [
            (&mut self.history.processor, reading.processor),
            (&mut self.history.memory, reading.memory.part()),
            (&mut self.history.graphics, busy),
            // Small traffic has to be visible beside large.
            (&mut self.history.network, (traffic / FAST).min(1.0).sqrt()),
        ] {
            if graph.len() == HISTORY {
                graph.pop_front();
            }
            graph.push_back(value);
        }
        let names: HashSet<_> = reading.programs.iter().map(|one| &one.name).collect();
        self.asked.retain(|name| names.contains(name));
        self.awake = awake;
        self.reading = Some(reading);
        self.sort();
    }

    fn set_order(&mut self, order: Order) {
        self.order = order;
        self.selected = None;
        self.sort();
    }

    fn sort(&mut self) {
        let words = self.query.to_lowercase();
        let programs = self.reading.iter().flat_map(|reading| &reading.programs);
        self.shown = programs
            .filter(|program| program.name.to_lowercase().contains(words.trim()))
            .cloned()
            .collect();
        let by_memory = |one: &Program, other: &Program| other.memory.cmp(&one.memory);
        match self.order {
            Order::Memory => self.shown.sort_by(by_memory),
            Order::Processor => self.shown.sort_by(|one, other| {
                let by_processor = other.processor.total_cmp(&one.processor);
                by_processor.then_with(|| by_memory(one, other))
            }),
        }
        let row = self.selected.as_ref().and_then(|name| {
            let mut programs = self.shown.iter();
            programs.position(|program| program.name == *name)
        });
        if self.selected.is_some() && row.is_none() {
            self.selected = None;
        }
        self.list.select(row.unwrap_or(0), self.shown.len(), ROWS);
    }

    fn select(&mut self, row: usize) {
        self.list.select(row, self.shown.len(), ROWS);
        self.remember();
    }

    fn remember(&mut self) {
        let program = self.shown.get(self.list.selected);
        self.selected = program.map(|program| program.name.clone());
        self.problem = None;
    }

    fn ask(&mut self) {
        self.remember();
        let Some(program) = self.shown.get(self.list.selected) else {
            return;
        };
        if !program.can_stop {
            self.problem = Some(format!("{} belongs to your system", program.name));
            return;
        }
        self.question = Some(Question {
            name: program.name.clone(),
            processes: program.processes,
            force: self.asked.contains(&program.name),
        });
    }

    fn confirm(&mut self) -> Effect {
        let Some(question) = self.question.take() else {
            return Effect::None;
        };
        self.asked.insert(question.name.clone());
        Effect::Stop(question.name, question.force)
    }

    fn switch_awake(&mut self) -> Effect {
        self.awake = match self.awake {
            Some(_) => None,
            None => Some(HOUR),
        };
        Effect::KeepAwake(self.awake)
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        if self.question.is_some() {
            match key {
                Key::Named(Named::Enter) => return self.confirm(),
                Key::Named(Named::Escape) => self.question = None,
                _ => {}
            }
            return Effect::None;
        }
        let count = self.shown.len().max(1);
        let row = self.list.selected;
        match key.as_ref() {
            Key::Named(Named::Escape) => return Effect::Close,
            Key::Named(Named::ArrowDown) => self.select((row + 1) % count),
            Key::Named(Named::ArrowUp) => self.select((row + count - 1) % count),
            Key::Named(Named::Enter) => self.ask(),
            Key::Named(Named::Tab) => self.set_order(match self.order {
                Order::Processor => Order::Memory,
                Order::Memory => Order::Processor,
            }),
            Key::Character("k") if modifiers.control() => return self.switch_awake(),
            _ => {}
        }
        Effect::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str, processor: f32, memory: u64) -> Program {
        Program {
            name: name.into(),
            processes: 2,
            processor,
            memory,
            can_stop: name != "desktop",
        }
    }

    fn monitor(programs: Vec<Program>) -> Monitor {
        let mut monitor = Monitor::new();
        monitor.update(read(programs));
        monitor
    }

    fn read(programs: Vec<Program>) -> Input {
        let reading = Reading {
            programs,
            ..Reading::default()
        };
        Input::Read(reading, None)
    }

    fn press(monitor: &mut Monitor, key: Named) -> Effect {
        monitor.update(Input::Key(Key::Named(key), Modifiers::empty()))
    }

    #[test]
    fn the_selected_program_stays_selected_when_the_list_moves() {
        let mut monitor = monitor(vec![program("a", 0.5, 1), program("b", 0.2, 9)]);
        press(&mut monitor, Named::ArrowDown);
        monitor.update(read(vec![program("a", 0.1, 1), program("b", 0.9, 9)]));
        let selected = monitor.rows().find(|row| row.1).unwrap();
        assert_eq!(selected.0.name, "b");
        press(&mut monitor, Named::Tab);
        assert_eq!(monitor.rows().next().unwrap().0.name, "b");
    }

    #[test]
    fn a_program_is_asked_first_and_forced_after_that() {
        let mut monitor = monitor(vec![program("a", 0.5, 1)]);
        assert_eq!(press(&mut monitor, Named::Enter), Effect::None);
        assert_eq!(
            press(&mut monitor, Named::Enter),
            Effect::Stop("a".into(), false)
        );
        press(&mut monitor, Named::Enter);
        assert_eq!(
            press(&mut monitor, Named::Enter),
            Effect::Stop("a".into(), true)
        );
        // Once it is gone, a new one starts from the beginning.
        monitor.update(read(vec![]));
        monitor.update(read(vec![program("a", 0.5, 1)]));
        press(&mut monitor, Named::Enter);
        assert!(!monitor.question.unwrap().force);
    }

    #[test]
    fn the_desktop_is_left_alone() {
        let mut monitor = monitor(vec![program("desktop", 0.5, 1)]);
        press(&mut monitor, Named::Enter);
        assert!(monitor.question.is_none() && monitor.problem.is_some());
    }
}
