//! From a question to an answer: search, read, write.

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use desktop_core::research::{Mode, News, Report, Source, Speed};

use crate::{
    ResearchError,
    answer::{self, Read, Turn},
    curl,
    model::Model,
    page, passages,
    search::{Finder, Hit},
};

/// How much work a question is worth.
struct Effort {
    searches: usize,
    /// Pages to ask for, and how many of them are enough.
    pages: usize,
    enough: usize,
    patience: Duration,
    /// Letters from all pages together.
    room: usize,
    /// The longest answer, in tokens.
    answer: u32,
}

impl Effort {
    fn of(mode: Mode) -> Self {
        match mode {
            Mode::Deep => Self {
                searches: 4,
                pages: 18,
                enough: 12,
                patience: Duration::from_secs(5),
                room: 30_000,
                answer: 2000,
            },
            Mode::Quick | Mode::Offline => Self {
                searches: 1,
                pages: 9,
                enough: 5,
                patience: Duration::from_millis(2500),
                room: 12_000,
                answer: 900,
            },
        }
    }
}

/// Keeps the model and the search engine running, and knows the conversation.
#[derive(Clone)]
pub struct Desk(Arc<Inner>);

struct Inner {
    model: Model,
    /// Where the search engine keeps its settings, and its secret.
    search: (PathBuf, String),
    finder: Mutex<Option<Arc<Finder>>>,
    /// Such as `17 December 2026`.
    today: String,
    report: Mutex<Option<Report>>,
    turns: Mutex<Vec<Turn>>,
    /// Set to stop the last question.
    stop: Mutex<Arc<AtomicBool>>,
}

impl Desk {
    pub fn new(model: Model, folder: PathBuf, secret: String, today: String) -> Self {
        let desk = Self(Arc::new(Inner {
            model,
            search: (folder, secret),
            finder: Mutex::default(),
            today,
            report: Mutex::default(),
            turns: Mutex::default(),
            stop: Mutex::default(),
        }));
        // It is ready by the time there is a question. A problem is told then.
        let early = desk.clone();
        thread::spawn(move || early.0.finder().map(drop));
        desk
    }

    pub fn start(&self, report: Report) {
        *lock(&self.0.report) = Some(report);
        let desk = self.clone();
        thread::spawn(move || {
            if let Err(error) = desk.0.model.wait() {
                desk.0.tell(News::Broken(sentence(&error)));
                return;
            }
            // The first words take seconds, as the graphics card prepares itself.
            let lines = answer::answer("Hi", &[], Mode::Quick, &[], &desk.0.today);
            let never = AtomicBool::new(false);
            let _ = desk.0.model.write(&lines, 1, &never, |_| {});
            desk.0.tell(News::Ready);
        });
    }

    pub fn ask(&self, question: &str, mode: Mode) {
        self.stop();
        let stop = Arc::clone(&lock(&self.0.stop));
        let (desk, question) = (self.clone(), question.to_owned());
        thread::spawn(move || {
            let tell = |news| {
                if !stop.load(Ordering::Relaxed) {
                    desk.0.tell(news);
                }
            };
            match desk.0.answer(&question, mode, &stop, &tell) {
                Ok(speed) => tell(News::Done(speed)),
                Err(error) => tell(News::Failed(sentence(&error))),
            }
        });
    }

    pub fn stop(&self) {
        let mut stop = lock(&self.0.stop);
        stop.store(true, Ordering::Relaxed);
        *stop = Arc::default();
    }

    pub fn forget(&self) {
        self.stop();
        lock(&self.0.turns).clear();
    }

    /// Ends the search engine and the model.
    pub fn close(&self) {
        self.stop();
        lock(&self.0.finder).take();
        self.0.model.stop();
    }
}

impl Inner {
    fn tell(&self, news: News) {
        if let Some(report) = lock(&self.report).as_ref() {
            report(news);
        }
    }

    fn finder(&self) -> Result<Arc<Finder>, ResearchError> {
        let mut finder = lock(&self.finder);
        if let Some(finder) = finder.as_ref() {
            return Ok(Arc::clone(finder));
        }
        let (folder, secret) = &self.search;
        let new = Arc::new(Finder::start(folder, secret)?);
        new.wait()?;
        *finder = Some(Arc::clone(&new));
        Ok(new)
    }

    fn answer(
        &self,
        question: &str,
        mode: Mode,
        stop: &AtomicBool,
        tell: &impl Fn(News),
    ) -> Result<Speed, ResearchError> {
        let start = Instant::now();
        let effort = Effort::of(mode);
        let before = lock(&self.turns).clone();
        let (hits, texts) = if mode == Mode::Offline {
            (Vec::new(), Vec::new())
        } else {
            self.read(question, &before, mode, &effort, stop, tell)?
        };
        let sources: Vec<Source> = hits.iter().map(source).collect();
        tell(News::Sources(sources.clone()));
        let pages: Vec<Read> = sources
            .iter()
            .zip(&texts)
            .map(|(source, text)| Read {
                title: &source.title,
                site: &source.site,
                text,
            })
            .collect();
        let lines = answer::answer(question, &before, mode, &pages, &self.today);
        self.model.wait()?;
        let (mut answer, mut first) = (String::new(), None);
        let pace = self.model.write(&lines, effort.answer, stop, |piece| {
            first.get_or_insert_with(|| start.elapsed());
            answer.push_str(piece);
            tell(News::Text(piece.to_owned()));
        })?;
        if !stop.load(Ordering::Relaxed) {
            lock(&self.turns).push(Turn {
                question: question.to_owned(),
                answer,
            });
        }
        Ok(Speed {
            first: first.unwrap_or_default().as_secs_f32(),
            all: start.elapsed().as_secs_f32(),
            pace,
        })
    }

    /// The pages about the question, with the parts of them that matter.
    fn read(
        &self,
        question: &str,
        before: &[Turn],
        mode: Mode,
        effort: &Effort,
        stop: &AtomicBool,
        tell: &impl Fn(News),
    ) -> Result<(Vec<Hit>, Vec<String>), ResearchError> {
        // A question is often not how the answer is written, and one about an earlier
        // answer finds nothing at all.
        self.model.wait()?;
        let lines = answer::searches(question, before, mode, &self.today);
        let mut searches = self.model.searches(&lines, effort.searches, stop)?;
        if before.is_empty() || searches.is_empty() {
            searches.insert(0, question.to_owned());
        }
        tell(News::Searching(searches.clone()));
        let finder = self.finder()?;
        let found = thread::scope(|scope| {
            let searches: Vec<_> = searches
                .iter()
                .map(|words| scope.spawn(|| finder.find(words)))
                .collect();
            let found = searches.into_iter().filter_map(|search| search.join().ok());
            found.collect::<Vec<_>>()
        });
        if let Some(Err(_)) = found.iter().find(|one| one.is_err())
            && found.iter().all(Result::is_err)
        {
            return found
                .into_iter()
                .next()
                .map_or(Err(ResearchError::Search), |one| {
                    one.map(|_| (Vec::new(), Vec::new()))
                });
        }
        let hits = merge(found.into_iter().flatten().collect(), effort.pages);
        if stop.load(Ordering::Relaxed) {
            return Err(ResearchError::Stopped);
        }
        let mut texts = visit(&hits, effort, &|count| tell(News::Reading(count)));
        let mut left = Vec::new();
        let mut pages = Vec::new();
        for (place, (hit, text)) in hits.into_iter().zip(texts.drain(..)).enumerate() {
            // The best page may only work with scripts, or refuse programs. What the
            // search engine showed of it is better than nothing.
            let short = || hit.content.clone().filter(|_| place < effort.enough);
            if let Some(text) = text.or_else(short) {
                left.push(hit);
                pages.push(text);
            }
        }
        let about = format!("{question} {}", searches.join(" "));
        let chosen = passages::choose(&about, &pages, effort.room);
        let both = left.into_iter().zip(chosen);
        Ok(both.filter(|(_, text)| !text.trim().is_empty()).unzip())
    }
}

/// The best of every search first, and no site more than twice.
fn merge(found: Vec<Vec<Hit>>, most: usize) -> Vec<Hit> {
    let longest = found.iter().map(Vec::len).max().unwrap_or(0);
    let mut seen = HashSet::new();
    let mut sites: Vec<String> = Vec::new();
    let mut merged = Vec::new();
    for place in 0..longest {
        for hit in found.iter().filter_map(|hits| hits.get(place)) {
            let Some((site, _)) = curl::host(&hit.url) else {
                continue;
            };
            let times = sites.iter().filter(|one| **one == site).count();
            if times < 2 && merged.len() < most && seen.insert(hit.url.clone()) {
                sites.push(site);
                merged.push(hit.clone());
            }
        }
    }
    merged
}

/// Visits all pages at once and goes on when there are enough, so that one slow
/// site does not hold up the rest.
fn visit(hits: &[Hit], effort: &Effort, came: &dyn Fn(usize)) -> Vec<Option<String>> {
    /// Less is a page that only works with scripts, or an error.
    const SHORTEST: usize = 300;
    let (done, pages) = mpsc::channel();
    for (number, hit) in hits.iter().enumerate() {
        let (done, url) = (done.clone(), hit.url.clone());
        thread::spawn(move || {
            let text = curl::page(&url).map(page::text);
            // After enough others, nobody waits for this one.
            let _ = done.send((number, text.filter(|text| text.len() > SHORTEST)));
        });
    }
    drop(done);
    let end = Instant::now() + effort.patience;
    let mut texts = vec![None; hits.len()];
    let mut count = 0;
    while count < effort.enough {
        let left = end.saturating_duration_since(Instant::now());
        let Ok((number, text)) = pages.recv_timeout(left) else {
            break;
        };
        if text.is_some() {
            count += 1;
            came(count);
        }
        texts[number] = text;
    }
    texts
}

fn source(hit: &Hit) -> Source {
    let site = curl::host(&hit.url)
        .map(|(host, _)| host)
        .unwrap_or_default();
    let title = hit.title.split_whitespace().collect::<Vec<_>>().join(" ");
    Source {
        title: if title.is_empty() {
            site.clone()
        } else {
            title
        },
        site: site.strip_prefix("www.").unwrap_or(&site).to_owned(),
        url: hit.url.clone(),
    }
}

fn sentence(error: &ResearchError) -> String {
    let mut text = error.to_string();
    if let Some(source) = std::error::Error::source(error) {
        text = format!("{text}: {source}");
    }
    let mut letters = text.chars();
    let first = letters.next().map(|first| first.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(url: &str) -> Hit {
        Hit {
            title: " A \n title ".into(),
            url: url.into(),
            content: None,
        }
    }

    #[test]
    fn searches_are_merged() {
        let one = ["https://a.org/1", "https://a.org/2", "https://a.org/3"];
        let other = ["https://b.org", "https://a.org/1", "file:///x"];
        let found = [one, other].map(|urls| urls.map(hit).to_vec());
        let merged = merge(found.to_vec(), 10);
        let urls: Vec<_> = merged.iter().map(|hit| hit.url.as_str()).collect();
        assert_eq!(
            urls,
            ["https://a.org/1", "https://b.org", "https://a.org/2"]
        );
        assert_eq!(source(&hit("https://www.b.org/x")).site, "b.org");
        assert_eq!(source(&hit("https://b.org")).title, "A title");
    }
}
