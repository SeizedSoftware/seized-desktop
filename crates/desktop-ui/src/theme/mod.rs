//! Seized Desktop's look: bone-white instruments on warm black, with one signal red.
//!
//! The colours and the typeface are those of seized.software's dark mode.

pub mod styles;

use std::borrow::Cow;

use iced::{Color, Font, Theme, color, font::Weight, theme::Palette};

pub const FONT: Font = Font::with_name("IBM Plex Mono");
pub const BOLD: Font = Font {
    weight: Weight::Bold,
    ..FONT
};

/// The font files, built into the binary so the look never depends on what is
/// installed.
pub fn fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        include_bytes!("../../../../assets/fonts/IBMPlexMono-Regular.ttf").into(),
        include_bytes!("../../../../assets/fonts/IBMPlexMono-Bold.ttf").into(),
    ]
}

/// Main text and drawn lines.
pub const INK: Color = color!(0xec_e6_d8);
/// Secondary text. Passes 4.5:1 on [`PANEL`].
pub const MUTED: Color = color!(0xa3_9b_8b);
/// The one accent: whatever is selected or live.
pub const SIGNAL: Color = color!(0xff_5a_5f);
/// Not available yet.
pub const PENDING: Color = color!(0xe0_a6_3a);
pub const PANEL: Color = color!(0x12_10_0d);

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
            primary: SIGNAL,
            success: INK,
            warning: PENDING,
            danger: SIGNAL,
        },
    )
}
