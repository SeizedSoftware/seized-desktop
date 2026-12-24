//! Things that were copied.

use std::time::SystemTime;

use crate::Frame;

/// One thing the user copied before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    /// Newer clips have a higher id.
    pub id: u64,
    pub copied: SystemTime,
    pub content: ClipContent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipContent {
    Text(String),
    /// The pixels come from [`History::picture`], because most are never shown.
    Picture,
}

/// The clips, as the window that shows them sees them.
pub trait History {
    /// Newest first.
    fn clips(&self) -> Vec<Clip>;
    /// `None` when it is no picture, or gone.
    fn picture(&self, id: u64) -> Option<Frame>;
    fn delete(&mut self, id: u64);
}
