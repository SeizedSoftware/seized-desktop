//! "Your desktop": the look, the bar, the widgets and whole setups, with a
//! preview. Changes work at once and can be undone.

mod preview;
mod state;
mod view;

use std::{cell::RefCell, sync::mpsc::Sender, time::Duration};

use iced::{
    Element, Subscription, Task, event, time,
    widget::{operation, space},
};
use iced_layershell::{application, to_layer_message};

use self::state::{Effect, Input, Page};
pub use self::state::{Facts, Job, News};
use crate::{
    shell, theme,
    window::{self, Inbox},
};

#[derive(Debug, thiserror::Error)]
#[error("could not open the window of your desktop")]
pub struct DesktopError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Look,
}

/// How often it looks for news from the program.
const LOOKS: Duration = Duration::from_millis(50);

struct Window {
    page: Page,
    jobs: Sender<Job>,
    news: Inbox<News>,
}

/// Shows the window until the user closes it. What they change goes to `jobs`,
/// and what becomes of it comes back in `news`.
pub fn open(facts: Facts, jobs: Sender<Job>, news: Inbox<News>) -> Result<(), DesktopError> {
    let window = RefCell::new(Some(Window {
        page: Page::new(facts),
        jobs,
        news,
    }));
    application(
        // Only called once, so it is always there.
        move || (window.take(), Task::none()),
        || String::from("seized-desktop-desktop"),
        |window: &mut Option<Window>, message| match window {
            Some(window) => window.update(message),
            None => Task::none(),
        },
        draw,
    )
    .theme(|_: &Option<Window>| Some(theme::theme()))
    .style(|_, _| window::style())
    .subscription(|_| {
        let keys = event::listen_with(|event, _, _| {
            let (key, modifiers) = window::key(event)?;
            Some(Message::Input(Input::Key(key, modifiers)))
        });
        Subscription::batch([keys, time::every(LOOKS).map(|_| Message::Look)])
    })
    .settings(window::settings())
    .run()?;
    Ok(())
}

impl Window {
    fn update(&mut self, message: Message) -> Task<Message> {
        let input = match message {
            Message::Input(input) => input,
            Message::Look => match self.news.take() {
                news if news.is_empty() => return Task::none(),
                news => Input::News(news),
            },
            _ => return Task::none(),
        };
        match self.page.update(input) {
            Effect::None => Task::none(),
            Effect::Do(jobs) => {
                shell::wear(&self.page.config().look);
                for job in jobs {
                    // The program listens for as long as the window is there.
                    let _ = self.jobs.send(job);
                }
                Task::none()
            }
            Effect::Type => operation::focus(view::NAME),
            Effect::Close => iced::exit(),
        }
    }
}

fn draw(window: &Option<Window>) -> Element<'_, Message> {
    match window {
        Some(window) => view::view(&window.page).map(Message::Input),
        None => space().into(),
    }
}
