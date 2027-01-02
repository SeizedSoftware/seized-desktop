//! A picture that stays on top of the other windows.
//!
//! The window covers the whole monitor but lets the pointer through, except on
//! the picture. Moving the picture inside it is smooth; a window that moves
//! under the pointer that drags it is not.

mod state;

use desktop_core::{Area, Frame, desktop::Monitor};
use iced::{
    ContentFit, Element, Event,
    Length::Fill,
    Point, Rectangle, Renderer, Size, Subscription, Task, Theme, mouse,
    widget::{
        canvas::{self, Action, Geometry},
        image, pin, stack,
    },
    window,
};
use iced_layershell::{
    actions::ActionCallback,
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption},
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

use self::state::{CLOSE_BUTTON, Effect, Input, Pinned};
use crate::{
    theme::{self, INK, PANEL, faded, signal},
    widgets::draw,
};

/// Around the picture.
const BORDER: f32 = 1.0;

#[derive(Debug, thiserror::Error)]
#[error("could not pin the picture")]
pub struct PinnedError(#[from] iced_layershell::Error);

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Opened,
    Input(Input),
}

struct Pin {
    window: window::Id,
    picture: image::Handle,
    pinned: Pinned,
}

/// Shows `frame` on `monitor` until the user closes it, at first with its
/// corner on the corner of `from`. Without that it starts in the middle, made
/// smaller when it does not fit.
pub fn show(frame: &Frame, monitor: &Monitor, from: Option<Area>) -> Result<(), PinnedError> {
    let size = frame.size();
    let picture = image::Handle::from_rgba(size.width, size.height, frame.pixels().to_vec());
    let scale = monitor.scale() as f32;
    let natural = Size::new(size.width as f32 / scale, size.height as f32 / scale);
    let screen = Size::new(monitor.area.width as f32, monitor.area.height as f32);
    let area = match from {
        Some(from) => {
            let corner = Point::new(from.x as f32 / scale, from.y as f32 / scale);
            Rectangle::new(corner, natural)
        }
        None => state::middle(natural, screen),
    };
    let name = monitor.name.clone();

    daemon(
        move || {
            let pin = Pin {
                window: window::Id::unique(),
                picture: picture.clone(),
                pinned: Pinned::new(screen, area),
            };
            let open = Task::done(Message::NewLayerShell {
                settings: settings(&name),
                id: pin.window,
            });
            (pin, open)
        },
        || String::from("seized-desktop-pin"),
        |pin: &mut Pin, message| {
            let effect = match message {
                Message::Opened => Effect::Moved,
                Message::Input(input) => pin.pinned.update(input),
                _ => Effect::None,
            };
            match effect {
                Effect::None => Task::none(),
                Effect::Moved => Task::done(catch_pointer(pin)),
                Effect::Close => iced::exit(),
            }
        },
        view,
    )
    .theme(|_: &Pin, _| Some(theme::theme()))
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: INK,
    })
    .subscription(|_| Subscription::map(window::open_events(), |_| Message::Opened))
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

fn settings(monitor: &str) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: None,
        // Above windows, but below the overlays of Seized Desktop itself.
        layer: Layer::Top,
        anchor: Anchor::all(),
        exclusive_zone: Some(-1),
        margin: None,
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::OutputName(monitor.to_owned()),
        // Until the picture is there to catch it.
        events_transparent: true,
        namespace: None,
    }
}

/// Makes only the picture catch the pointer.
fn catch_pointer(pin: &Pin) -> Message {
    let area = pin.pinned.area().expand(BORDER);
    Message::SetInputRegion {
        id: pin.window,
        callback: ActionCallback::new(move |region| {
            region.add(
                area.x.floor() as i32,
                area.y.floor() as i32,
                area.width.ceil() as i32,
                area.height.ceil() as i32,
            );
        }),
    }
}

fn view(pin_: &Pin, _: window::Id) -> Element<'_, Message> {
    let area = pin_.pinned.area();
    let picture = image(pin_.picture.clone())
        .width(area.width)
        .height(area.height)
        .content_fit(ContentFit::Fill)
        .filter_method(image::FilterMethod::Linear);
    let controls = canvas::Canvas::new(Controls(&pin_.pinned))
        .width(Fill)
        .height(Fill);
    let content = stack![pin(picture).position(area.position()), controls];
    Element::from(content).map(Message::Input)
}

/// The border, and what appears when the pointer is on the picture.
struct Controls<'a>(&'a Pinned);

impl canvas::Program<Input> for Controls<'_> {
    type State = ();

    fn update(
        &self,
        (): &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Input>> {
        let Event::Mouse(event) = event else {
            return None;
        };
        let input = match event {
            // The event, not the cursor: it keeps coming outside the window.
            mouse::Event::CursorMoved { position } if self.0.is_dragging() => {
                Input::Drag(*position)
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) if self.0.is_dragging() => {
                Input::Release
            }
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                Input::Press(cursor.position_in(bounds)?)
            }
            mouse::Event::ButtonPressed(mouse::Button::Middle) => Input::Close,
            mouse::Event::WheelScrolled { delta } => {
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                    delta;
                if *y == 0.0 {
                    return None;
                }
                Input::Zoom(cursor.position_in(bounds)?, *y > 0.0)
            }
            mouse::Event::CursorMoved { .. }
            | mouse::Event::CursorEntered
            | mouse::Event::CursorLeft => return Some(Action::request_redraw()),
            _ => return None,
        };
        Some(Action::publish(input))
    }

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let area = self.0.area().expand(BORDER / 2.0);
        draw::outline(
            &mut frame,
            area.position(),
            area.size(),
            faded(INK, 0.45),
            BORDER,
        );
        let pointer = cursor.position_in(bounds);
        if let Some(pointer) = pointer.filter(|pointer| self.0.area().contains(*pointer)) {
            let arm = (area.width.min(area.height) / 3.0).min(16.0);
            draw::corners(&mut frame, area.position(), area.size(), arm, signal(), 3.0);
            self.close_button(&mut frame, pointer);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        (): &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let on_button = cursor
            .position_in(bounds)
            .is_some_and(|at| self.0.close_button().contains(at));
        match (self.0.is_dragging(), on_button) {
            (true, _) => mouse::Interaction::Grabbing,
            (false, true) => mouse::Interaction::Pointer,
            (false, false) => mouse::Interaction::Grab,
        }
    }
}

impl Controls<'_> {
    fn close_button(&self, frame: &mut canvas::Frame, pointer: Point) {
        let button = self.0.close_button();
        let hovered = button.contains(pointer);
        let (fill, cross) = if hovered {
            (signal(), PANEL)
        } else {
            (PANEL, INK)
        };
        frame.fill_rectangle(button.position(), button.size(), fill);
        let (near, far) = (CLOSE_BUTTON * 0.34, CLOSE_BUTTON * 0.66);
        let at = |x: f32, y: f32| Point::new(button.x + x, button.y + y);
        draw::line(frame, at(near, near), at(far, far), cross, 2.0);
        draw::line(frame, at(near, far), at(far, near), cross, 2.0);
    }
}
