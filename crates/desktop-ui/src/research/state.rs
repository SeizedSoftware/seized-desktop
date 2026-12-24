//! What the research window remembers and how it reacts. Draws nothing.

use desktop_core::research::{Mode, News, Source, Speed};
use iced::keyboard::{Key, Modifiers, key::Named};

use super::prose::{self, Block};

#[derive(Debug, Clone)]
pub enum Input {
    Type(String),
    Mode(Mode),
    Ask,
    News(News),
    /// A source of the visible answer, by its number.
    Open(usize),
    Copy,
    /// An earlier answer, or a later one.
    Turn(isize),
    /// Forget the conversation.
    New,
    Stop,
    Key(Key, Modifiers),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Ask(String, Mode),
    Stop,
    Forget,
    Open(String),
    Copy(String),
    /// Half a page, down or up.
    Scroll(i8),
    /// To the start of an answer.
    Top,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Starting,
    Ready,
    Broken,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    Thinking,
    Searching(Vec<String>),
    Reading(usize),
    Writing,
    Done(Speed),
    Stopped,
    Failed(String),
}

/// A question with its answer.
pub struct Exchange {
    pub question: String,
    pub mode: Mode,
    pub text: String,
    pub blocks: Vec<Block>,
    pub sources: Vec<Source>,
    pub phase: Phase,
}

pub struct Research {
    pub question: String,
    pub mode: Mode,
    pub engine: Engine,
    /// Why it does not work, or what was just done.
    pub message: Option<String>,
    pub exchanges: Vec<Exchange>,
    /// The one that is visible.
    pub shown: usize,
}

impl Research {
    pub fn new() -> Self {
        Self {
            question: String::new(),
            mode: Mode::default(),
            engine: Engine::Starting,
            message: None,
            exchanges: Vec::new(),
            shown: 0,
        }
    }

    pub fn visible(&self) -> Option<&Exchange> {
        self.exchanges.get(self.shown)
    }

    pub fn is_busy(&self) -> bool {
        self.exchanges.last().is_some_and(|last| {
            !matches!(
                last.phase,
                Phase::Done(_) | Phase::Stopped | Phase::Failed(_)
            )
        })
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Type(question) => self.question = question,
            Input::Mode(mode) => self.mode = mode,
            Input::Ask => return self.ask(),
            Input::News(news) => self.hear(news),
            Input::Open(number) => return self.open(number),
            Input::Copy => return self.copy(),
            Input::Turn(step) => return self.turn(step),
            Input::New => {
                self.exchanges.clear();
                self.question.clear();
                self.shown = 0;
                self.message = None;
                return Effect::Forget;
            }
            Input::Stop => return self.stop(),
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    fn ask(&mut self) -> Effect {
        let question = self.question.trim().to_owned();
        if question.is_empty() || self.engine == Engine::Broken || self.is_busy() {
            return Effect::None;
        }
        self.question.clear();
        self.message = None;
        self.exchanges.push(Exchange {
            question: question.clone(),
            mode: self.mode,
            text: String::new(),
            blocks: Vec::new(),
            sources: Vec::new(),
            phase: Phase::Thinking,
        });
        self.shown = self.exchanges.len() - 1;
        Effect::Ask(question, self.mode)
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Ready => {
                self.engine = Engine::Ready;
                return;
            }
            News::Broken(problem) => {
                self.engine = Engine::Broken;
                self.message = Some(problem);
                return;
            }
            _ => {}
        }
        // Something that was stopped has no news any more.
        if !self.is_busy() {
            return;
        }
        let Some(last) = self.exchanges.last_mut() else {
            return;
        };
        match news {
            News::Searching(words) => last.phase = Phase::Searching(words),
            News::Reading(count) => last.phase = Phase::Reading(count),
            News::Sources(sources) => {
                last.sources = sources;
                last.phase = Phase::Writing;
            }
            News::Text(piece) => {
                last.text.push_str(&piece);
                last.blocks = prose::read(&last.text, last.sources.len());
            }
            News::Done(speed) => last.phase = Phase::Done(speed),
            News::Failed(problem) => last.phase = Phase::Failed(problem),
            News::Ready | News::Broken(_) => {}
        }
    }

    fn open(&mut self, number: usize) -> Effect {
        let source = self
            .visible()
            .and_then(|one| one.sources.get(number.checked_sub(1)?));
        let Some(source) = source else {
            return Effect::None;
        };
        let (site, url) = (source.site.clone(), source.url.clone());
        self.message = Some(format!(
            "{site} is open in your browser, behind this window"
        ));
        Effect::Open(url)
    }

    /// The answer, with the addresses its numbers are about.
    fn copy(&mut self) -> Effect {
        let Some(one) = self.visible().filter(|one| !one.text.is_empty()) else {
            return Effect::None;
        };
        let mut text = one.text.trim().to_owned();
        for (number, source) in one.sources.iter().enumerate() {
            text.push_str(if number == 0 { "\n\n" } else { "\n" });
            text.push_str(&format!("[{}] {}", number + 1, source.url));
        }
        self.message = Some("Copied, with its sources".to_owned());
        Effect::Copy(text)
    }

    fn turn(&mut self, step: isize) -> Effect {
        let last = self.exchanges.len().saturating_sub(1);
        let shown = self.shown.saturating_add_signed(step).min(last);
        if shown == self.shown {
            return Effect::None;
        }
        self.shown = shown;
        Effect::Top
    }

    fn stop(&mut self) -> Effect {
        match self.exchanges.last_mut() {
            Some(last) => last.phase = Phase::Stopped,
            None => return Effect::None,
        }
        Effect::Stop
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        let letter = match key.as_ref() {
            Key::Character(letter) if modifiers.control() => letter.to_lowercase(),
            _ => String::new(),
        };
        match key.as_ref() {
            Key::Named(Named::Escape) if self.is_busy() => self.stop(),
            Key::Named(Named::Escape) => Effect::Close,
            Key::Named(Named::Enter) => self.ask(),
            Key::Named(Named::Tab) => {
                let at = Mode::ALL.iter().position(|mode| *mode == self.mode);
                self.mode = Mode::ALL[(at.unwrap_or(0) + 1) % Mode::ALL.len()];
                Effect::None
            }
            Key::Named(Named::ArrowUp) if modifiers.alt() => self.turn(-1),
            Key::Named(Named::ArrowDown) if modifiers.alt() => self.turn(1),
            Key::Named(Named::ArrowDown | Named::PageDown) => Effect::Scroll(1),
            Key::Named(Named::ArrowUp | Named::PageUp) => Effect::Scroll(-1),
            _ => match letter.as_str() {
                "n" => self.update(Input::New),
                "y" => self.copy(),
                digit => match digit.parse() {
                    Ok(number) => self.open(number),
                    Err(_) => Effect::None,
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(research: &mut Research, key: Named) -> Effect {
        research.update(Input::Key(Key::Named(key), Modifiers::empty()))
    }

    fn control(research: &mut Research, letter: &str) -> Effect {
        research.update(Input::Key(Key::Character(letter.into()), Modifiers::CTRL))
    }

    #[test]
    fn a_question_is_answered_with_sources() {
        let mut research = Research::new();
        assert_eq!(press(&mut research, Named::Enter), Effect::None);
        research.update(Input::Type(" why? ".into()));
        press(&mut research, Named::Tab);
        let expected = Effect::Ask("why?".into(), Mode::Deep);
        assert_eq!(press(&mut research, Named::Enter), expected);
        let source = Source {
            title: "A".into(),
            site: "a.org".into(),
            url: "https://a.org/1".into(),
        };
        for news in [
            News::Sources(vec![source]),
            News::Text("Because ".into()),
            News::Text("[1]".into()),
            News::Done(Speed::default()),
        ] {
            research.update(Input::News(news));
        }
        let expected = Effect::Copy("Because [1]\n\n[1] https://a.org/1".into());
        assert_eq!(control(&mut research, "y"), expected);
        assert_eq!(
            control(&mut research, "1"),
            Effect::Open("https://a.org/1".into())
        );
        assert_eq!(control(&mut research, "2"), Effect::None);
        assert_eq!(control(&mut research, "0"), Effect::None);
        assert_eq!(press(&mut research, Named::Escape), Effect::Close);
    }

    #[test]
    fn escape_stops_first() {
        let mut research = Research::new();
        research.update(Input::Type("a".into()));
        press(&mut research, Named::Enter);
        assert_eq!(press(&mut research, Named::Escape), Effect::Stop);
        research.update(Input::News(News::Text("late".into())));
        assert!(research.visible().unwrap().text.is_empty());
        research.update(Input::Type("b".into()));
        press(&mut research, Named::Enter);
        assert_eq!(research.update(Input::Turn(-1)), Effect::Top);
        assert_eq!(research.visible().unwrap().question, "a");
        assert_eq!(research.update(Input::Turn(-1)), Effect::None);
    }
}
