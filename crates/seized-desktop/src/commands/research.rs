use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, mpsc},
};

use desktop_core::{
    Config,
    research::{Mode, News, Report, Researcher},
};
use desktop_research::{Desk, Model};
use directories::BaseDirs;
use jiff::Zoned;

use crate::{cli::ResearchArgs, error::Error, output::clipboard, secret, single::Lock};

/// The server of llama.cpp, for one that is installed in the usual way.
const SERVER: &str = "llama-server";

pub fn run(args: &ResearchArgs) -> Result<(), Error> {
    // Two models would not fit in the memory of most graphics cards.
    let _lock = Lock::claim("seized-desktop-research")?.ok_or(Error::IsResearching)?;
    let config = Config::load()?.research;
    let folders = BaseDirs::new().ok_or(Error::NoDirectory)?;
    let folder = folders.data_dir().join("seized-desktop");
    let secret = || secret::new().map_err(Error::Secret);
    let model = Model::start(
        &server(&folder),
        &folder.join("models"),
        config.model.as_deref(),
        &secret()?,
    )?;
    let today = Zoned::now().strftime("%-d %B %Y").to_string();
    let desk = Desk::new(model, folder.join("search"), secret()?, today);
    let result = if args.question.is_empty() {
        desktop_ui::research::open(Arc::new(Window(desk.clone()))).map_err(Error::from)
    } else {
        let mode = match (args.deep, args.offline) {
            (true, _) => Mode::Deep,
            (_, true) => Mode::Offline,
            _ => Mode::Quick,
        };
        print(&desk, &args.question.join(" "), mode)
    };
    desk.close();
    result
}

/// The answer in the terminal. What happens meanwhile goes beside it, so that the
/// answer alone can go to a file.
fn print(desk: &Desk, question: &str, mode: Mode) -> Result<(), Error> {
    let (tell, news) = mpsc::channel();
    desk.start(Box::new(move |one| {
        // After the end nobody listens any more.
        let _ = tell.send(one);
    }));
    desk.ask(question, mode);
    let mut sources = Vec::new();
    for one in news {
        match one {
            News::Ready | News::Reading(_) => {}
            News::Searching(words) => eprintln!("Searching for {}", words.join(", ")),
            News::Sources(found) => sources = found,
            News::Text(piece) => {
                print!("{piece}");
                io::stdout().flush().map_err(Error::Terminal)?;
            }
            News::Done(speed) => {
                println!();
                for (number, source) in sources.iter().enumerate() {
                    println!(
                        "{}[{}] {}",
                        if number == 0 { "\n" } else { "" },
                        number + 1,
                        source.url
                    );
                }
                eprintln!(
                    "\n{:.1} s until the first word, {:.1} s in all, {:.0} tokens per second",
                    speed.first, speed.all, speed.pace
                );
                break;
            }
            News::Broken(problem) | News::Failed(problem) => return Err(Error::NoAnswer(problem)),
        }
    }
    Ok(())
}

/// The one beside the models goes first.
fn server(folder: &Path) -> PathBuf {
    let own = folder.join("llama").join(SERVER);
    if own.exists() { own } else { SERVER.into() }
}

struct Window(Desk);

impl Researcher for Window {
    fn start(&self, report: Report) {
        self.0.start(report);
    }

    fn ask(&self, question: &str, mode: Mode) {
        self.0.ask(question, mode);
    }

    fn stop(&self) {
        self.0.stop();
    }

    fn forget(&self) {
        self.0.forget();
    }

    fn copy(&self, text: &str) {
        if let Err(error) = clipboard::copy_text(text) {
            eprintln!("{error}");
        }
    }

    fn open(&self, url: &str) {
        // It comes from the internet, so it has to be a web address.
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return;
        }
        let started = Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Err(error) = started {
            eprintln!("xdg-open does not start: {error}");
        }
    }
}
