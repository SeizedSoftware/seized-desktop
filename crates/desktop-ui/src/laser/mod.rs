//! The laser pointer: a bright dot that follows the pointer over everything,
//! for presenting. Clicks go through it to the windows under it.

mod state;

use std::{
    hash::{Hash, Hasher},
    sync::{Arc, Mutex, PoisonError, mpsc::Receiver},
    thread,
    time::{Duration, Instant},
};

use iced::{
    Color, Element,
    Length::Fill,
    Point, Rectangle, Renderer, Subscription, Task, Theme,
    futures::{SinkExt, executor::block_on},
    mouse, stream, time,
    widget::{canvas, space},
    window,
};
use iced_layershell::{
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption},
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

use self::state::{Laser, TRAIL, Trace};
pub use self::state::{Look, Screen, Spot};
use crate::theme;

const FRAME: Duration = Duration::from_millis(16);

#[derive(Debug, thiserror::Error)]
#[error("could not show the laser pointer")]
pub struct LaserError(#[from] iced_layershell::Error);

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Spot(Spot),
    /// The pointer can no longer be followed.
    Lost,
    Tick(Instant),
}

struct Windows {
    laser: Laser,
    /// One for each screen.
    ids: Vec<window::Id>,
}

/// The pointer's positions, handed to the subscription once.
#[derive(Clone)]
struct Feed(Arc<Mutex<Option<Receiver<Spot>>>>);

impl Hash for Feed {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // There is only ever one.
        "laser-feed".hash(state);
    }
}

/// Shows the laser on `screens` until the program ends or `spots` does.
pub fn show(screens: Vec<Screen>, spots: Receiver<Spot>, look: Look) -> Result<(), LaserError> {
    let feed = Feed(Arc::new(Mutex::new(Some(spots))));
    daemon(
        move || {
            let ids: Vec<_> = screens.iter().map(|_| window::Id::unique()).collect();
            let open = screens.iter().zip(&ids).map(|(screen, id)| {
                Task::done(Message::NewLayerShell {
                    settings: cover(&screen.name),
                    id: *id,
                })
            });
            let open = Task::batch(open);
            let windows = Windows {
                laser: Laser::new(screens.clone(), look),
                ids,
            };
            (windows, open)
        },
        || String::from("seized-desktop-laser"),
        |windows: &mut Windows, message| {
            match message {
                Message::Spot(spot) => {
                    windows.laser.spot(&spot, Instant::now());
                }
                Message::Tick(now) => windows.laser.tick(now),
                Message::Lost => return iced::exit(),
                _ => {}
            }
            Task::none()
        },
        draw,
    )
    .theme(|_: &Windows, _| Some(theme::theme()))
    .style(|_, _| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: theme::INK,
    })
    .subscription(move |windows: &Windows| {
        let spots = Subscription::run_with(feed.clone(), follow);
        let frames = if windows.laser.is_fading() {
            time::every(FRAME).map(Message::Tick)
        } else {
            Subscription::none()
        };
        Subscription::batch([spots, frames])
    })
    .settings(Settings {
        id: Some("software.seized.desktop".to_owned()),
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

/// Passes on the positions from the pointer's own thread.
fn follow(feed: &Feed) -> impl iced::futures::Stream<Item = Message> + use<> {
    let spots = feed.0.lock().unwrap_or_else(PoisonError::into_inner).take();
    stream::channel(
        64,
        move |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
            let Some(spots) = spots else {
                return;
            };
            thread::spawn(move || {
                while let Ok(spot) = spots.recv() {
                    if block_on(output.send(Message::Spot(spot))).is_err() {
                        return;
                    }
                }
                let _ = block_on(output.send(Message::Lost));
            });
        },
    )
}

fn cover(monitor: &str) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: None,
        layer: Layer::Overlay,
        anchor: Anchor::all(),
        exclusive_zone: Some(-1),
        margin: None,
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(monitor.to_owned()),
        // Every click goes to the window under the dot.
        events_transparent: true,
        namespace: Some("seized-desktop-laser".to_owned()),
    }
}

fn draw(windows: &Windows, window: window::Id) -> Element<'_, Message> {
    let Some(trace) = windows
        .ids
        .iter()
        .position(|id| *id == window)
        .and_then(|index| windows.laser.traces.get(index))
    else {
        return space().into();
    };
    canvas(Dot {
        trace,
        look: windows.laser.look,
    })
    .width(Fill)
    .height(Fill)
    .into()
}

struct Dot<'a> {
    trace: &'a Trace,
    look: Look,
}

impl<Message> canvas::Program<Message> for Dot<'_> {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let now = Instant::now();
        let Look { rgb, size, .. } = self.look;
        let [red, green, blue] = rgb;
        let color = Color::from_rgb8(red, green, blue);
        let faded = |alpha: f32| Color { a: alpha, ..color };
        let points: Vec<&(Point, Instant)> = self.trace.trail.iter().collect();
        for pair in points.windows(2) {
            let [(from, _), (to, when)] = pair else {
                continue;
            };
            let age = now.saturating_duration_since(*when).as_secs_f32() / TRAIL.as_secs_f32();
            let left = (1.0 - age).clamp(0.0, 1.0);
            let line = canvas::Path::line(*from, *to);
            frame.stroke(
                &line,
                canvas::Stroke::default()
                    .with_color(faded(0.55 * left))
                    .with_width(size * 0.45 * left.max(0.2))
                    .with_line_cap(canvas::LineCap::Round),
            );
        }
        if let Some(dot) = self.trace.dot {
            // A soft glow, the dot, and a bright middle.
            frame.fill(&canvas::Path::circle(dot, size * 1.1), faded(0.18));
            frame.fill(&canvas::Path::circle(dot, size * 0.7), faded(0.35));
            frame.fill(&canvas::Path::circle(dot, size * 0.45), faded(1.0));
            frame.fill(
                &canvas::Path::circle(dot, size * 0.18),
                Color::from_rgba(1.0, 1.0, 1.0, 0.85),
            );
        }
        vec![frame.into_geometry()]
    }
}
