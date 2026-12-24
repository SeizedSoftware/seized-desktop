//! The buttons next to a finished selection.

use iced::{Point, Rectangle, Size};

use super::{Next, Purpose, purpose::Choice};
use crate::theme::size;

const HEIGHT: f32 = 34.0;
const GAP: f32 = 10.0;
/// Around the text of a button.
const PADDING: f32 = 14.0;

pub struct Button {
    pub label: &'static str,
    pub key: &'static str,
    /// `None` cancels.
    pub next: Option<Next>,
    pub area: Rectangle,
}

impl Button {
    /// Where the key starts, from the left of the button.
    pub fn key_offset(&self) -> f32 {
        PADDING + text_width(self.label) + 8.0
    }

    pub const fn label_offset() -> f32 {
        PADDING
    }
}

/// Lays the buttons out under `selection`. Above it when there is no room, and
/// inside it when there is no room there either.
pub fn buttons(selection: Rectangle, screen: Size, purpose: Purpose) -> Vec<Button> {
    let mut left = 0.0;
    let choices = purpose.choices().into_iter();
    let mut buttons: Vec<_> = choices
        .map(|Choice { label, key, next }| {
            let width = PADDING * 2.0 + text_width(label) + 8.0 + text_width(key);
            let area = Rectangle::new(Point::new(left, 0.0), Size::new(width, HEIGHT));
            left += width;
            Button {
                label,
                key,
                next,
                area,
            }
        })
        .collect();

    let bottom = selection.y + selection.height;
    let top = if bottom + GAP + HEIGHT <= screen.height {
        bottom + GAP
    } else if selection.y >= GAP + HEIGHT {
        selection.y - GAP - HEIGHT
    } else {
        bottom - GAP - HEIGHT
    };
    let start = (selection.x + selection.width - left)
        .min(screen.width - left)
        .max(0.0);
    for button in &mut buttons {
        button.area.x += start;
        button.area.y = top;
    }
    buttons
}

/// IBM Plex Mono is 0.6 em wide at every weight.
pub fn text_width(text: &str) -> f32 {
    text.chars().count() as f32 * size::SMALL * 0.6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_stay_on_the_screen() {
        let screen = Size::new(1000.0, 800.0);
        for selection in [
            Rectangle::new(Point::new(5.0, 5.0), Size::new(20.0, 20.0)),
            Rectangle::new(Point::new(990.0, 780.0), Size::new(10.0, 20.0)),
            Rectangle::with_size(screen),
        ] {
            let buttons = buttons(selection, screen, Purpose::Screenshot { edits: true });
            let whole = Rectangle::with_size(screen);
            assert!(buttons.iter().all(|button| button.area.is_within(&whole)));
        }
    }
}
