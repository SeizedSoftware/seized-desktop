//! A window that shows what takes the space on the disk.

mod state;
mod view;

use std::{path::Path, sync::Arc, thread, time::Duration};

use desktop_core::space::Folder;
use iced::{Element, Subscription, Task, event, time};
use iced_layershell::{application, to_layer_message};

use self::state::{Effect, Input, Space};
use crate::{
    theme,
    window::{self, Inbox},
};

#[derive(Debug, thiserror::Error)]
#[error("could not open the disk space finder")]
pub struct SpaceError(#[from] iced_layershell::Error);

/// The disk. Paths start from the folder that is searched.
pub trait Disk: Send + Sync + 'static {
    /// The name of that folder, and how full its disk is.
    fn about(&self) -> About;
    /// Measures everything, which takes a while.
    fn scan(&self) -> Result<Folder, String>;
    /// How many bytes [`Self::scan`] has found until now.
    fn found(&self) -> u64;
    fn trash(&self, path: &Path) -> Result<(), String>;
    /// Brings back what this window moved to the trash.
    fn restore(&self, path: &Path) -> Result<(), String>;
}

#[derive(Debug, Clone)]
pub struct About {
    pub folder: String,
    /// In bytes. Nothing when it is not known.
    pub used: u64,
    pub size: u64,
    /// Seconds since 1970.
    pub now: i64,
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Poll,
}

struct Window {
    about: About,
    space: Space,
}

pub fn open(disk: Arc<dyn Disk>) -> Result<(), SpaceError> {
    let about = disk.about();
    let inbox = Inbox::default();
    {
        let (disk, inbox) = (Arc::clone(&disk), inbox.clone());
        // When the window is closed nobody waits for this.
        thread::spawn(move || inbox.put(Input::Scanned(disk.scan())));
    }
    application(
        move || Window {
            about: about.clone(),
            space: Space::default(),
        },
        || String::from("seized-desktop-space"),
        move |window: &mut Window, message| {
            let space = &mut window.space;
            let effect = match message {
                Message::Input(input) => space.update(input),
                Message::Poll => {
                    space.update(Input::Found(disk.found()));
                    for input in inbox.take() {
                        space.update(input);
                    }
                    Effect::None
                }
                _ => Effect::None,
            };
            match effect {
                Effect::None => {}
                Effect::Close => return iced::exit(),
                Effect::Trash(mut paths) => {
                    let mut problem = None;
                    paths.retain(|path| match disk.trash(path) {
                        Ok(()) => true,
                        Err(reason) => {
                            problem = Some(reason);
                            false
                        }
                    });
                    space.trashed(&paths, problem);
                }
                Effect::Restore(paths) => {
                    let result = paths.iter().try_for_each(|path| disk.restore(path));
                    space.restored(result.err());
                }
            }
            Task::none()
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|window| {
        let keys = event::listen_with(|event, _, _| {
            let (key, modifiers) = window::key(event)?;
            Some(Message::Input(Input::Key(key, modifiers)))
        });
        if window.space.tree.is_some() {
            return keys;
        }
        let poll = time::every(Duration::from_millis(60)).map(|_| Message::Poll);
        Subscription::batch([keys, poll])
    })
    .settings(window::settings())
    .run()?;
    Ok(())
}

fn draw(window: &Window) -> Element<'_, Message> {
    view::view(&window.space, &window.about).map(Message::Input)
}
