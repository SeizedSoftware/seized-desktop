//! Seized Desktop's look: warm white on soft black, round corners, and one accent
//! for what is selected.

pub mod styles;

use std::{
    borrow::Cow,
    sync::atomic::{AtomicU32, Ordering},
};

use iced::{
    Color, Font, Size, Theme,
    advanced::{
        graphics::text::Paragraph,
        text::{Alignment, LineHeight, Paragraph as _, Shaping, Text, Wrapping},
    },
    alignment::Vertical,
    color,
    font::Weight,
    theme::Palette,
};

pub const FONT: Font = Font::with_name("IBM Plex Sans");
pub const BOLD: Font = Font {
    weight: Weight::Semibold,
    ..FONT
};

/// The font files, built into the binary so the look never depends on what is
/// installed.
pub fn fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        include_bytes!("../../../../assets/fonts/IBMPlexSans-Regular.ttf").into(),
        include_bytes!("../../../../assets/fonts/IBMPlexSans-SemiBold.ttf").into(),
    ]
}

/// Main text and drawn lines.
pub const INK: Color = color!(0xec_e6_d8);
/// Secondary text. Passes 4.5:1 on [`PANEL`].
pub const MUTED: Color = color!(0xa3_9b_8b);
static ACCENT: AtomicU32 = AtomicU32::new(0xff_5a_5f);

/// The one accent: whatever is selected or live. The user picks it.
pub fn signal() -> Color {
    let [_, red, green, blue] = ACCENT.load(Ordering::Relaxed).to_be_bytes();
    Color::from_rgb8(red, green, blue)
}

/// Changes the accent of every window that is drawn from now on.
pub fn set_accent([red, green, blue]: [u8; 3]) {
    let accent = u32::from_be_bytes([0, red, green, blue]);
    ACCENT.store(accent, Ordering::Relaxed);
}

/// Not available yet.
pub const PENDING: Color = color!(0xe0_a6_3a);
pub const PANEL: Color = color!(0x19_18_17);

/// Of the corners of buttons and rows, and of the larger areas around them.
pub const ROUND: f32 = 8.0;
pub const ROUNDER: f32 = 14.0;

/// How wide one line of text is.
pub fn text_width(words: &str, size: f32, font: Font) -> f32 {
    Paragraph::with_text(Text {
        content: words,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: LineHeight::default(),
        font,
        align_x: Alignment::Default,
        align_y: Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::None,
    })
    .min_bounds()
    .width
}

/// `words` cut to what fits on one line of `room` pixels, with an ellipsis
/// when it is cut.
pub fn fit(words: &str, room: f32, size: f32, font: Font) -> String {
    let fits = |words: &str| text_width(words, size, font) <= room;
    if fits(words) {
        return words.to_owned();
    }
    let ends: Vec<usize> = words.char_indices().map(|(at, _)| at).collect();
    let cut = |end: usize| format!("{}…", words[..end].trim_end_matches([',', ';', ':', ' ']));
    let count = ends.partition_point(|end| fits(&cut(*end)));
    cut(count.checked_sub(1).map_or(0, |last| ends[last]))
}

/// Type sizes.
pub mod size {
    pub const SMALL: f32 = 13.0;
    pub const BODY: f32 = 15.0;
    pub const ITEM: f32 = 18.0;
    pub const TITLE: f32 = 26.0;
    pub const RECORDER: f32 = 20.0;
    pub const PROMPT: f32 = 28.0;
}

pub const fn faded(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

pub fn theme() -> Theme {
    Theme::custom(
        "Seized Desktop",
        Palette {
            background: PANEL,
            text: INK,
            primary: signal(),
            success: INK,
            warning: PENDING,
            danger: signal(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_title_is_cut_to_its_room() {
        let title = "Trains from Ghent to Antwerp, and back again on a Sunday";
        let fitted = fit(title, 120.0, 14.0, FONT);
        assert!(fitted.ends_with('…'), "{fitted}");
        assert!(text_width(&fitted, 14.0, FONT) <= 120.0);
        assert!(fitted.len() > 8);
        assert_eq!(fit("Short", 120.0, 14.0, FONT), "Short");
    }
}
