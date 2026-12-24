//! Asking a question, and getting an answer with its sources.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// One search, and a short answer.
    #[default]
    Quick,
    /// Several searches, more pages and a longer answer.
    Deep,
    /// Only what the model knows by itself.
    Offline,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Quick, Self::Deep, Self::Offline];
}

/// A page the answer was made from. Its place in the list, from 1, is the number
/// in the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub title: String,
    /// Such as `wikipedia.org`.
    pub site: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// The model can be asked now.
    Ready,
    /// The model cannot start. With the reason.
    Broken(String),
    /// For these words.
    Searching(Vec<String>),
    /// How many pages came in.
    Reading(usize),
    Sources(Vec<Source>),
    /// The next piece of the answer.
    Text(String),
    Done(Speed),
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Speed {
    /// From the question until the first word, in seconds.
    pub first: f32,
    /// From the question until the end, in seconds.
    pub all: f32,
    /// How many words, or parts of words, the model wrote in a second.
    pub pace: f32,
}

pub type Report = Box<dyn Fn(News) + Send + Sync>;

/// Finds answers. Nothing here waits.
pub trait Researcher: Send + Sync + 'static {
    /// Starts the model. News goes here from now on.
    fn start(&self, report: Report);
    /// Knows what was asked before, until `forget`.
    fn ask(&self, question: &str, mode: Mode);
    /// Stops the answer that is being written.
    fn stop(&self);
    fn forget(&self);
    /// Puts an answer on the clipboard.
    fn copy(&self, text: &str);
    /// Shows a source in the browser.
    fn open(&self, url: &str);
}
