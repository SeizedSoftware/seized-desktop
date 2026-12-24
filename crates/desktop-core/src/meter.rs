//! How busy the computer is, and with what.

use std::time::Duration;

/// One look at the computer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// From 0 to 1, of all cores together.
    pub processor: f32,
    /// In degrees Celsius.
    pub heat: Option<f32>,
    pub memory: Filled,
    pub graphics: Option<Graphics>,
    /// In bytes per second.
    pub received: u64,
    pub sent: u64,
    pub programs: Vec<Program>,
}

/// In bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Filled {
    pub used: u64,
    pub size: u64,
}

impl Filled {
    /// From 0 to 1.
    pub fn part(self) -> f32 {
        (self.used as f64 / self.size.max(1) as f64) as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Graphics {
    /// Switched off to save power. Looking closer would switch it on.
    Asleep,
    Awake {
        /// From 0 to 1.
        busy: f32,
        memory: Option<Filled>,
        heat: Option<f32>,
    },
}

/// A program, with all its processes together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Program {
    pub name: String,
    pub processes: usize,
    /// From 0 to 1, of all cores together.
    pub processor: f32,
    /// In bytes.
    pub memory: u64,
    /// False for what belongs to the system or the desktop.
    pub can_stop: bool,
}

/// How long it takes before the screen may go off again.
pub type Awake = Option<Duration>;

pub trait Meter: Send + 'static {
    /// Rates are since the last time, so the first look has none.
    fn read(&mut self) -> Reading;
}

/// What can be changed.
pub trait Controls: Send + Sync + 'static {
    /// Asks the program to end, or ends it when `force`.
    fn stop(&self, name: &str, force: bool) -> Result<(), String>;
    fn awake(&self) -> Awake;
    /// Keeps the screen on for this long, or not any more.
    fn keep_awake(&self, time: Awake) -> Result<(), String>;
}
