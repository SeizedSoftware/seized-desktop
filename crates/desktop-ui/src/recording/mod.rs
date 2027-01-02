//! What is on screen while a region is being recorded: a frame around it and a
//! button to stop. Neither may end up in the recording, so both stay outside
//! the region.

mod clock;
mod layout;

use std::time::{Duration, Instant};

use desktop_core::{Area, desktop::Monitor};
use iced::{
    Alignment::Center,
    Color, Element,
    Length::Fill,
    Point, Rectangle, Renderer, Size, Task, Theme, alignment, mouse, time,
    widget::{
        button,
        canvas::{self, Frame, Geometry, Path},
        container, row, space, text,
    },
    window,
};
use iced_layershell::{
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption},
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

use self::clock::Clock;
use crate::{
    theme::{self, BOLD, INK, MUTED, faded, signal, size, styles},
    widgets::draw,
};

#[derive(Debug, thiserror::Error)]
#[error("could not show that the screen is being recorded")]
pub struct RecordingError(#[from] iced_layershell::Error);

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Tick,
    Pause,
    Stop,
}

/// What the window shows and controls.
pub trait Remote: 'static {
    /// Shown next to the time.
    fn note(&self) -> String;
    fn is_done(&self) -> bool;
    /// `None` when it cannot be paused.
    fn is_paused(&self) -> Option<bool> {
        None
    }
    fn pause(&self, _pause: bool) {}
}

struct Recording {
    /// In logical pixels.
    region: Rectangle,
    outline: window::Id,
    clock: Clock,
    note: String,
    button: String,
    is_paused: Option<bool>,
}

/// Marks `area` of `monitor` until the user presses the button, or until
/// `remote` is done.
///
/// `button` is the label of that button. The buttons are missing when the region
/// leaves no room for them. With a `countdown` the remote has to start paused:
/// it goes on once the countdown has ended.
pub fn show(
    monitor: &Monitor,
    area: Area,
    button: &str,
    countdown: Duration,
    remote: impl Remote,
) -> Result<(), RecordingError> {
    let scale = monitor.scale() as f32;
    let region = Rectangle::new(
        Point::new(area.x as f32 / scale, area.y as f32 / scale),
        Size::new(area.width as f32 / scale, area.height as f32 / scale),
    );
    let screen = Size::new(monitor.area.width as f32, monitor.area.height as f32);
    let name = monitor.name.clone();
    let button = button.to_owned();

    daemon(
        move || {
            let outline = window::Id::unique();
            let mut open = vec![Task::done(Message::NewLayerShell {
                settings: outline_settings(&name),
                id: outline,
            })];
            if let Some(corner) = layout::controls(region, screen) {
                open.push(Task::done(Message::NewLayerShell {
                    settings: controls_settings(&name, corner),
                    id: window::Id::unique(),
                }));
            }
            let recording = Recording {
                region,
                outline,
                clock: Clock::start(Instant::now(), countdown),
                note: String::new(),
                button: button.clone(),
                is_paused: None,
            };
            (recording, Task::batch(open))
        },
        || String::from("seized-desktop-recording"),
        move |recording: &mut Recording, message| match message {
            Message::Stop => iced::exit(),
            Message::Tick if remote.is_done() => iced::exit(),
            Message::Pause => {
                if let Some(paused) = remote.is_paused() {
                    remote.pause(!paused);
                    recording.is_paused = Some(!paused);
                }
                Task::none()
            }
            Message::Tick => {
                let is_paused = remote.is_paused();
                if recording
                    .clock
                    .tick(Instant::now(), is_paused == Some(true))
                {
                    remote.pause(false);
                }
                recording.is_paused = is_paused;
                recording.note = remote.note();
                Task::none()
            }
            _ => Task::none(),
        },
        draw,
    )
    .theme(|_: &Recording, _| Some(theme::theme()))
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: INK,
    })
    .subscription(|_| time::every(Duration::from_millis(100)).map(|_| Message::Tick))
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

/// Covers the monitor, but lets the pointer and the keyboard through.
fn outline_settings(monitor: &str) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: None,
        layer: Layer::Overlay,
        anchor: Anchor::all(),
        exclusive_zone: Some(-1),
        margin: None,
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(monitor.to_owned()),
        events_transparent: true,
        namespace: None,
    }
}

fn controls_settings(monitor: &str, corner: Point) -> NewLayerShellSettings {
    let Size { width, height } = layout::CONTROLS;
    NewLayerShellSettings {
        size: Some((width as u32, height as u32)),
        anchor: Anchor::Top | Anchor::Left,
        // Top, right, bottom, left.
        margin: Some((corner.y as i32, 0, 0, corner.x as i32)),
        events_transparent: false,
        ..outline_settings(monitor)
    }
}

fn draw(recording: &Recording, window: window::Id) -> Element<'_, Message> {
    if window == recording.outline {
        return canvas::Canvas::new(Outline {
            region: recording.region,
            count: recording.clock.count(),
        })
        .width(Fill)
        .height(Fill)
        .into();
    }
    let seconds = recording.clock.recorded().as_secs();
    let dot = container(space())
        .width(10)
        .height(10)
        .style(styles::signal_dot);
    let time = text(format!("{:02}:{:02}", seconds / 60, seconds % 60)).size(size::BODY);
    let is_waiting = recording.clock.is_waiting();
    let paused = recording.is_paused == Some(true);
    let note = match (is_waiting, paused) {
        (true, _) => "get ready",
        (false, true) => "paused",
        (false, false) => &recording.note,
    };
    let note = text(note).size(size::SMALL).color(MUTED);
    let pause = recording.is_paused.filter(|_| !is_waiting).map(|paused| {
        button(text(if paused { "Continue" } else { "Pause" }).size(size::SMALL))
            .on_press(Message::Pause)
            .padding([5, 12])
            .style(styles::quiet)
    });
    let stop = button(text(&recording.button).font(BOLD).size(size::SMALL))
        .on_press(Message::Stop)
        .padding([5, 14])
        .style(styles::run_button);
    container(
        row![dot, time, note, space().width(Fill), pause, stop]
            .spacing(10)
            .align_y(Center),
    )
    .padding([0, 12])
    .center_y(Fill)
    .width(Fill)
    .style(styles::panel)
    .into()
}

struct Outline {
    region: Rectangle,
    /// The number to count down with.
    count: Option<u64>,
}

impl canvas::Program<Message> for Outline {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        // The middle of the line, so that all of it is outside the region.
        let line = self.region.expand(layout::OUTLINE);
        draw::outline(
            &mut frame,
            line.position(),
            line.size(),
            signal(),
            layout::OUTLINE,
        );
        if let Some(count) = self.count {
            let radius = (self.region.width.min(self.region.height) / 3.0).min(70.0);
            let center = self.region.center();
            frame.fill(&Path::circle(center, radius), faded(Color::BLACK, 0.75));
            frame.fill_text(canvas::Text {
                content: count.to_string(),
                position: center,
                color: signal(),
                size: (radius * 1.1).into(),
                font: BOLD,
                align_x: text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }
        vec![frame.into_geometry()]
    }
}
