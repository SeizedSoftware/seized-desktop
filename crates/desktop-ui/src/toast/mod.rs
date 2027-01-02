//! A short message at the bottom of the screen, for work that has no window.
//!
//! It lets the pointer and the keyboard through, and goes away by itself.

use std::{
    sync::{
        Mutex, PoisonError,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Task, time,
    widget::{column, container, row, space, text},
    window,
};
use iced_layershell::{
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption},
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

use crate::theme::{self, BOLD, INK, MUTED, size, styles};

const SIZE: (u32, u32) = (520, 68);
const FROM_BOTTOM: i32 = 72;
/// How much of the detail fits on its line.
const DETAIL: usize = 58;

#[derive(Debug, thiserror::Error)]
#[error("could not show a message on the screen")]
pub struct ToastError(#[from] iced_layershell::Error);

#[derive(Debug, Clone)]
pub struct Notice {
    pub title: String,
    pub detail: String,
}

impl Notice {
    /// Only the first line of `detail` is shown, and no more than fits.
    pub fn new(title: impl Into<String>, detail: &str) -> Self {
        let line = detail
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default();
        let mut detail: String = line.chars().take(DETAIL).collect();
        if detail.len() < line.len() {
            detail.pop();
            detail.push('…');
        }
        Self {
            title: title.into(),
            detail,
        }
    }

    /// Long enough to read it.
    fn time_on_screen(&self) -> Duration {
        let length = self.title.chars().count() + self.detail.chars().count();
        Duration::from_millis(1400 + 25 * length as u64)
    }
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Tick,
}

struct Toast {
    notice: Notice,
    /// When the last notice came. `None` while the work goes on.
    finished: Option<Instant>,
}

/// Shows one message for a moment, on the monitor in use.
pub fn say(notice: Notice) -> Result<(), ToastError> {
    let (done, next) = mpsc::channel();
    // It is shown at once, and this only starts its clock.
    let _ = done.send(notice.clone());
    show(None, notice, next)
}

/// Shows `first` until something comes through `next`, and that for a moment.
/// `monitor` is the name of a monitor; without one the compositor picks.
pub fn show(
    monitor: Option<&str>,
    first: Notice,
    next: Receiver<Notice>,
) -> Result<(), ToastError> {
    let output = monitor.map_or(OutputOption::Active, |name| {
        OutputOption::OutputName(name.to_owned())
    });
    // iced wants to be able to share this between threads, and never does.
    let next = Mutex::new(next);
    daemon(
        move || {
            let toast = Toast {
                notice: first.clone(),
                finished: None,
            };
            let open = Task::done(Message::NewLayerShell {
                settings: settings(output.clone()),
                id: window::Id::unique(),
            });
            (toast, open)
        },
        || String::from("seized-desktop-toast"),
        move |toast: &mut Toast, message| {
            if !matches!(message, Message::Tick) {
                return Task::none();
            }
            match toast.finished {
                Some(since) if since.elapsed() > toast.notice.time_on_screen() => iced::exit(),
                Some(_) => Task::none(),
                None => {
                    let next = next.lock().unwrap_or_else(PoisonError::into_inner);
                    match next.try_recv() {
                        Ok(notice) => {
                            toast.notice = notice;
                            toast.finished = Some(Instant::now());
                        }
                        // Nobody is left to finish the work.
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => return iced::exit(),
                        Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    }
                    Task::none()
                }
            }
        },
        draw,
    )
    .theme(|_: &Toast, _| Some(theme::theme()))
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: INK,
    })
    .subscription(|_| time::every(Duration::from_millis(50)).map(|_| Message::Tick))
    .settings(Settings {
        id: Some("software.seized.desktop".to_owned()),
        fonts: theme::fonts(),
        default_font: theme::FONT,
        antialiasing: true,
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..LayerShellSettings::default()
        },
        ..Settings::default()
    })
    .run()?;
    Ok(())
}

fn settings(output_option: OutputOption) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some(SIZE),
        layer: Layer::Overlay,
        anchor: Anchor::Bottom,
        exclusive_zone: Some(-1),
        // Top, right, bottom, left.
        margin: Some((0, 0, FROM_BOTTOM, 0)),
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option,
        events_transparent: true,
        namespace: None,
    }
}

fn draw(toast: &Toast, _: window::Id) -> Element<'_, Message> {
    let dot = container(space())
        .width(10)
        .height(10)
        .style(styles::signal_dot);
    let mut lines = column![text(&toast.notice.title).font(BOLD).size(size::BODY)].spacing(4);
    if !toast.notice.detail.is_empty() {
        lines = lines.push(text(&toast.notice.detail).size(size::SMALL).color(MUTED));
    }
    container(row![dot, lines].spacing(16).align_y(Center))
        .padding([0, 20])
        .center_y(Fill)
        .width(Fill)
        .style(|_: &iced::Theme| {
            container::background(theme::PANEL).border(
                iced::border::rounded(theme::ROUNDER)
                    .width(1)
                    .color(theme::faded(INK, 0.14)),
            )
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_shows_one_line_that_fits() {
        let long = format!("\n  {}\nsecond", "é".repeat(80));
        let notice = Notice::new("Copied", &long);
        assert_eq!(notice.detail.chars().count(), DETAIL);
        assert!(notice.detail.ends_with('…'));
        assert_eq!(Notice::new("Copied", " short \n").detail, "short");
        assert_eq!(Notice::new("Nothing", "").detail, "");
    }
}
