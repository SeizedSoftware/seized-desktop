//! Draws the clipboard history.

use desktop_core::clip::{Clip, ClipContent};
use iced::{
    Alignment::Center,
    ContentFit, Element,
    Length::{Fill, FillPortion},
    Padding, mouse,
    widget::{
        button, column, container, image, mouse_area, row, space, text, text::Wrapping, text_input,
    },
};

use super::state::{History, Input};
use crate::{
    theme::{BOLD, INK, MUTED, signal, size, styles},
    widgets::panel::{first_line, framed, header, hint, rule, vertical_rule},
};

/// The search field's id, to give it focus.
pub const PROMPT: &str = "prompt";

/// Enough to fill the preview; laying out more only costs time.
const PREVIEW: usize = 3000;

pub fn view(history: &History) -> Element<'_, Input> {
    let prompt = row![
        text(">").font(BOLD).size(size::PROMPT).color(signal()),
        text_input("Search what you copied", &history.query)
            .id(PROMPT)
            .on_input(Input::Search)
            .on_submit(Input::Copy)
            .size(size::PROMPT)
            .padding(0)
            .style(styles::prompt),
    ]
    .spacing(16)
    .align_y(Center)
    .height(76)
    .padding([0, 28]);

    let footer = row![
        hint("↑↓", "choose"),
        hint("Enter", "copy again"),
        hint("Shift+Del", "forget"),
        hint("Esc", "close"),
        space::horizontal(),
        text(match history.count() {
            0 => String::new(),
            count => format!("{} of {count}", history.selected() + 1),
        })
        .size(size::SMALL)
        .color(MUTED),
    ]
    .spacing(22)
    .align_y(Center)
    .height(46)
    .padding([0, 28]);

    let panel = column![
        header(),
        prompt,
        rule(),
        row![list(history), vertical_rule(), preview(history)].height(Fill),
        rule(),
        footer,
    ];
    framed(panel, Input::Close)
}

/// Shown while the history is off. Its button gives [`Input::Copy`], as Enter
/// does.
pub fn offer<'a>() -> Element<'a, Input> {
    let point = |line| text(line).color(MUTED).line_height(1.5);
    let explanation = column![
        text("Clipboard history is off")
            .font(BOLD)
            .size(size::TITLE),
        point("Turn it on to find back text and pictures you copied earlier."),
        column![
            point("- It keeps the last 200 things you copy, in memory, on this computer only."),
            point("- It forgets them when you log out, and when you turn it off."),
            point("- It skips passwords that a password manager marks as secret."),
            point("- A password copied from a web page or a note is not marked, so it is kept."),
            point("- A small helper runs in the background, and starts when you log in."),
        ]
        .spacing(4),
        row![
            button(text("Turn on").font(BOLD).center().width(Fill))
                .on_press(Input::Copy)
                .padding([10, 18])
                .width(170)
                .style(styles::run_button),
            hint("Enter", "turn on"),
            hint("Esc", "not now"),
        ]
        .spacing(22)
        .align_y(Center),
        text("Turn it off again with: seized-desktop clipboard off")
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(22);
    framed(
        column![
            header(),
            container(explanation).center_y(Fill).padding([0, 90])
        ],
        Input::Close,
    )
}

fn list(history: &History) -> Element<'_, Input> {
    let list: Element<_> = if history.count() == 0 {
        let message = if history.is_empty() {
            "Nothing yet. Copy something first."
        } else {
            "Nothing you copied matches that."
        };
        container(text(message)).padding([16, 28]).into()
    } else {
        let rows = history.rows().enumerate();
        column(rows.map(|(row, (clip, selected))| clip_row(history, row, clip, selected))).into()
    };
    mouse_area(
        container(list)
            .padding([8, 0])
            .width(FillPortion(11))
            .height(Fill),
    )
    .on_scroll(|delta| {
        let down = match delta {
            mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y < 0.0,
        };
        Input::Scroll(if down { 1 } else { -1 })
    })
    .into()
}

fn clip_row<'a>(
    history: &History,
    row: usize,
    clip: &'a Clip,
    selected: bool,
) -> Element<'a, Input> {
    let title = match &clip.content {
        ClipContent::Text(text) => first_line(text),
        ClipContent::Picture => "Picture",
    };
    let content = row![
        container(space())
            .width(3)
            .height(Fill)
            .style(styles::marker(selected)),
        container(
            text(title)
                .size(size::BODY)
                .font(if selected { BOLD } else { crate::theme::FONT })
                .wrapping(Wrapping::None),
        )
        .clip(true)
        .width(Fill),
        text(history.age(clip)).size(size::SMALL).color(MUTED),
    ]
    .spacing(25)
    .align_y(Center)
    .padding(Padding::ZERO.right(24));
    mouse_area(
        button(content)
            .on_press(Input::Copy)
            .padding(0)
            .width(Fill)
            .height(50)
            .style(styles::row(selected)),
    )
    .on_enter(Input::Point(row))
    .into()
}

fn preview(history: &History) -> Element<'_, Input> {
    let content: Element<_> = match history.current() {
        Some(clip) => match &clip.content {
            ClipContent::Text(content) => {
                let end = content
                    .char_indices()
                    .nth(PREVIEW)
                    .map_or(content.len(), |(end, _)| end);
                text(&content[..end])
                    .size(size::SMALL)
                    .color(INK)
                    .line_height(1.5)
                    .wrapping(Wrapping::WordOrGlyph)
                    .into()
            }
            ClipContent::Picture => match &history.picture {
                Some((id, picture)) if *id == clip.id => container(
                    image(picture.clone())
                        .content_fit(ContentFit::ScaleDown)
                        .width(Fill)
                        .height(Fill),
                )
                .center(Fill)
                .into(),
                _ => text("This picture cannot be shown.").color(MUTED).into(),
            },
        },
        None => space().into(),
    };
    container(
        container(content)
            .clip(true)
            .padding(16)
            .width(Fill)
            .height(Fill)
            .style(styles::screen),
    )
    .padding(24)
    .width(FillPortion(10))
    .height(Fill)
    .into()
}
