//! A window to ask something, with an answer from the web.

mod prose;
mod state;
mod view;

use std::{sync::Arc, time::Duration};

use desktop_core::research::Researcher;
use iced::{
    Element, Subscription, Task, event, time,
    widget::{operation, scrollable::AbsoluteOffset},
};
use iced_layershell::{application, to_layer_message};

use self::state::{Effect, Input, Research};
use crate::{
    theme,
    window::{self, Inbox},
};

#[derive(Debug, thiserror::Error)]
#[error("could not open the research window")]
pub struct ResearchError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Poll,
}

pub fn open(researcher: Arc<dyn Researcher>) -> Result<(), ResearchError> {
    let inbox = Inbox::default();
    let news = inbox.clone();
    researcher.start(Box::new(move |one| news.put(Input::News(one))));
    let last = Arc::clone(&researcher);
    application(
        || (Research::new(), operation::focus(view::PROMPT)),
        || String::from("seized-desktop-research"),
        move |research: &mut Research, message| {
            let (inputs, is_user) = match message {
                Message::Input(input) => (vec![input], true),
                Message::Poll => (inbox.take(), false),
                _ => (Vec::new(), false),
            };
            let mut tasks = Vec::new();
            for input in inputs {
                let top = AbsoluteOffset { x: 0.0, y: 0.0 };
                match research.update(input) {
                    Effect::None => {}
                    Effect::Ask(question, mode) => {
                        researcher.ask(&question, mode);
                        tasks.push(operation::scroll_to(view::ANSWER, top));
                    }
                    Effect::Stop => researcher.stop(),
                    Effect::Forget => researcher.forget(),
                    Effect::Open(url) => researcher.open(&url),
                    Effect::Copy(text) => researcher.copy(&text),
                    Effect::Scroll(way) => {
                        let step = AbsoluteOffset {
                            x: 0.0,
                            y: f32::from(way) * 160.0,
                        };
                        tasks.push(operation::scroll_by(view::ANSWER, step));
                    }
                    Effect::Top => tasks.push(operation::scroll_to(view::ANSWER, top)),
                    Effect::Close => return iced::exit(),
                }
            }
            if is_user {
                // After a click, typing goes to the question again.
                tasks.push(operation::focus(view::PROMPT));
            }
            Task::batch(tasks)
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|_| {
        Subscription::batch([
            event::listen_with(|event, _, _| {
                let (key, modifiers) = window::key(event)?;
                Some(Message::Input(Input::Key(key, modifiers)))
            }),
            time::every(Duration::from_millis(33)).map(|_| Message::Poll),
        ])
    })
    .settings(window::settings())
    .run()?;
    last.stop();
    Ok(())
}

fn draw(research: &Research) -> Element<'_, Message> {
    view::view(research).map(Message::Input)
}
