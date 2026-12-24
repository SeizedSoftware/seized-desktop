//! A window that shows how busy the computer is, and with what.

mod graph;
mod state;
mod view;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use desktop_core::meter::{Controls, Meter};
use iced::{Element, Subscription, Task, event, time, widget::operation};
use iced_layershell::{application, to_layer_message};

use self::state::{Effect, Input, Monitor};
use crate::{
    theme,
    window::{self, Inbox},
};

/// Between two looks.
const PACE: Duration = Duration::from_millis(1000);

#[derive(Debug, thiserror::Error)]
#[error("could not open the system monitor")]
pub struct MonitorError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Poll,
    Done(Result<(), String>),
}

pub fn open(mut meter: impl Meter, controls: Arc<dyn Controls>) -> Result<(), MonitorError> {
    let inbox = Inbox::default();
    let closed = Arc::new(AtomicBool::new(false));
    {
        let (inbox, closed) = (inbox.clone(), Arc::clone(&closed));
        let controls = Arc::clone(&controls);
        thread::spawn(move || {
            // Rates need two looks, so the second comes soon.
            let mut pause = Duration::from_millis(250);
            while !closed.load(Ordering::Relaxed) {
                inbox.put(Input::Read(meter.read(), controls.awake()));
                thread::sleep(pause);
                pause = PACE;
            }
        });
    }
    application(
        || (Monitor::new(), operation::focus(view::PROMPT)),
        || String::from("seized-desktop-monitor"),
        move |monitor: &mut Monitor, message| {
            let mut refocus = false;
            let effect = match message {
                Message::Input(input) => {
                    // After a click, typing goes to the search again.
                    refocus = !matches!(input, Input::Search(_));
                    monitor.update(input)
                }
                Message::Poll => {
                    for input in inbox.take() {
                        monitor.update(input);
                    }
                    Effect::None
                }
                Message::Done(result) => {
                    if let Err(problem) = result {
                        monitor.failed(problem);
                    }
                    Effect::None
                }
                _ => Effect::None,
            };
            let controls = Arc::clone(&controls);
            let work = match effect {
                Effect::None => Task::none(),
                Effect::Close => return iced::exit(),
                Effect::Stop(name, force) => beside(move || controls.stop(&name, force)),
                Effect::KeepAwake(time) => beside(move || controls.keep_awake(time)),
            };
            if refocus && monitor.question.is_none() {
                Task::batch([operation::focus(view::PROMPT), work])
            } else {
                work
            }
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
            time::every(Duration::from_millis(100)).map(|_| Message::Poll),
        ])
    })
    .settings(window::settings())
    .run()?;
    closed.store(true, Ordering::Relaxed);
    Ok(())
}

/// Does something slow without stopping the window.
fn beside(work: impl FnOnce() -> Result<(), String> + Send + 'static) -> Task<Message> {
    let (done, result) = iced::futures::channel::oneshot::channel();
    thread::spawn(move || {
        // When the window is closed nobody waits for this.
        let _ = done.send(work());
    });
    Task::perform(result, |result| Message::Done(result.unwrap_or(Ok(()))))
}

fn draw(monitor: &Monitor) -> Element<'_, Message> {
    view::view(monitor).map(Message::Input)
}
