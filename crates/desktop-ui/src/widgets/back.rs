//! The way back to the menu, for windows opened from it.
//!
//! The menu runs a tool after it closes, so going back means the tool's window
//! closes and the menu opens again. A window says so through [`take`], and
//! only when the menu offered it with [`offer`].

use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

use iced::{
    Alignment::Center,
    Element, Event, Length, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    keyboard::{self, key::Named},
    widget::{container, row, text},
};

use crate::theme::{BOLD, INK, MUTED, faded, size};

static OFFERED: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);
static TOLD: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Whether the windows from now on came from the menu, and may go back to it.
/// A new offer forgets an old answer; taking the offer back keeps it for
/// [`take`].
pub fn offer(offered: bool) {
    OFFERED.store(offered, Ordering::Relaxed);
    if offered {
        ASKED.store(false, Ordering::Relaxed);
    }
}

pub fn is_offered() -> bool {
    OFFERED.load(Ordering::Relaxed)
}

/// Whether the user asked to go back to the menu, once.
pub fn take() -> bool {
    ASKED.swap(false, Ordering::Relaxed)
}

/// Asks to go back, as the bar does.
pub fn ask() {
    if is_offered()
        && !ASKED.swap(true, Ordering::Relaxed)
        && let Some(told) = TOLD.get()
    {
        told();
    }
}

/// Runs `told` when the user asks to go back, while the window is still
/// there. The menu can get ready behind it.
pub fn when_asked(told: impl Fn() + Send + Sync + 'static) {
    // There is one menu to go back to.
    let _ = TOLD.set(Box::new(told));
}

/// The bar at the top of a window opened from the menu: a way back that a
/// click or Esc takes. Esc still reaches the window, which closes as always.
pub fn bar<'a, Message: Clone + 'a>(close: Message) -> Element<'a, Message> {
    let label = row![
        text("←").font(BOLD).size(size::BODY).color(INK),
        text("Menu").size(size::SMALL).color(INK),
        text("Esc").font(BOLD).size(size::SMALL).color(MUTED),
    ]
    .spacing(10)
    .align_y(Center);
    let button = Element::new(Back {
        content: container(label).padding([7, 14]).into(),
        close,
        hovered: false,
    });
    container(button)
        .padding([6, 18])
        .width(Length::Fill)
        .style(|_: &iced::Theme| container::background(faded(INK, 0.025)))
        .into()
}

struct Back<'a, Message> {
    content: Element<'a, Message>,
    close: Message,
    hovered: bool,
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for Back<'_, Message> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        if cursor.is_over(layout.bounds()) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: layout.bounds(),
                    ..renderer::Quad::default()
                },
                faded(INK, 0.08),
            );
        }
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                ask();
                shell.publish(self.close.clone());
                shell.capture_event();
                return;
            }
            // The window still gets Esc and closes by itself.
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(Named::Escape),
                ..
            }) => ask(),
            Event::Mouse(mouse::Event::CursorMoved { .. }) if over != self.hovered => {
                self.hovered = over;
                shell.request_redraw();
            }
            _ => {}
        }
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_back_is_only_asked_when_offered_and_kept_until_taken() {
        offer(false);
        ask();
        assert!(!take());
        offer(true);
        ask();
        assert!(take());
        assert!(!take());
        // The menu takes the offer back as soon as the tool's window closes,
        // and only then asks whether to open again.
        offer(true);
        ask();
        offer(false);
        assert!(take());
        offer(true);
        assert!(!take());
        offer(false);
    }
}
