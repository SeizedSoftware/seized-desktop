//! A window to send files to a phone.

mod state;
mod view;

use std::{sync::Arc, time::Duration};

use desktop_core::send::{Courier, Offer};
use iced::{Element, Subscription, Task, event, time, widget::image, widget::operation};
use iced_layershell::{application, to_layer_message};

use self::state::{Effect, Input, Sender};
use crate::{
    theme,
    window::{self, Inbox},
};

#[derive(Debug, thiserror::Error)]
#[error("could not open the window to send files")]
pub struct SendError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Poll,
}

struct Window {
    sender: Sender,
    offer: Offer,
    /// The QR code of the link.
    code: Option<image::Handle>,
}

impl Window {
    fn new(offer: Offer) -> Self {
        let code = offer.link.as_ref().map(|(_, code)| window::handle(code));
        Self {
            sender: Sender::default(),
            offer,
            code,
        }
    }
}

pub fn open(courier: Arc<dyn Courier>) -> Result<(), SendError> {
    let inbox = Inbox::default();
    let news = inbox.clone();
    courier.listen(Box::new(move |one| news.put(Input::News(one))));
    let offer = courier.offer();
    let last = Arc::clone(&courier);
    application(
        move || Window::new(offer.clone()),
        || String::from("seized-desktop-send"),
        move |window: &mut Window, message| {
            let inputs = match message {
                Message::Input(input) => vec![input],
                Message::Poll => inbox.take(),
                _ => Vec::new(),
            };
            let mut task = Task::none();
            for input in inputs {
                match window.sender.update(input) {
                    Effect::None => {}
                    Effect::AskCode => task = operation::focus(view::CODE),
                    Effect::Send(device, code) => courier.send(&device, code.as_deref()),
                    Effect::Cancel => courier.cancel(),
                    Effect::Close => return iced::exit(),
                }
            }
            task
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|_| {
        Subscription::batch([
            event::listen_with(|event, _, _| {
                let (key, _) = window::key(event)?;
                Some(Message::Input(Input::Key(key)))
            }),
            time::every(Duration::from_millis(80)).map(|_| Message::Poll),
        ])
    })
    .settings(window::settings())
    .run()?;
    last.cancel();
    Ok(())
}

fn draw(window: &Window) -> Element<'_, Message> {
    view::view(window).map(Message::Input)
}
