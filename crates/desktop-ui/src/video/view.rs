//! Draws the video editor: the picture, the timeline, the parts and what to
//! write.

use std::time::Duration;

use iced::{
    Alignment::Center,
    ContentFit, Element,
    Length::{Fill, FillPortion, Fixed},
    Padding,
    widget::{
        button, canvas, column, container, image, row, scrollable, space, stack, text,
        text::Wrapping,
    },
};

use super::{
    state::{Editor, Format, Input, Part, clock},
    timeline::{BELOW, Cropper, RULER, SIDE, TILES, Timeline},
};
use crate::{
    theme::{BOLD, INK, MUTED, SIGNAL, faded, size, styles},
    widgets::{
        motion,
        panel::{OPENING, framed_open, hint, rule, vertical_rule},
    },
};

/// How many pictures the timeline has.
const PICTURES: u16 = 18;
/// How far apart the parts of the window come in.
const STAGGER: Duration = Duration::from_millis(70);
const ENTER: Duration = Duration::from_millis(420);

pub fn view(editor: &Editor) -> Element<'_, Input> {
    let opened = editor.since_opened();
    let enter = |order: u32| motion::progress(opened, OPENING / 2 + STAGGER * order, ENTER);
    let stage = column![
        motion::reveal(picture(editor), enter(0)),
        motion::reveal(transport(editor), enter(1)),
        motion::reveal(timeline(editor), enter(2)),
    ]
    .spacing(14)
    .padding(Padding::from([18, 28]));
    let panel = column![
        top(editor),
        rule(),
        row![
            container(stage).width(FillPortion(3)).height(Fill),
            vertical_rule(),
            motion::reveal(side(editor), enter(3)),
        ]
        .height(Fill),
        rule(),
        footer(editor),
    ];
    framed_open(panel, opened, Input::Close)
}

fn top(editor: &Editor) -> Element<'_, Input> {
    let brand = column![
        text("SEIZED DESKTOP")
            .font(BOLD)
            .size(size::ITEM)
            .color(SIGNAL),
        text("VIDEO EDITOR").size(size::SMALL).color(MUTED),
    ]
    .spacing(2)
    .width(Fixed(170.0));
    let parts = editor.parts();
    let kept = parts.iter().filter(|part| part.kept).count();
    let mut tags = row![tag(format!(
        "{kept} of {} {}",
        parts.len(),
        if parts.len() == 1 { "part" } else { "parts" }
    ))]
    .spacing(8);
    if let Some(crop) = editor.crop() {
        let (width, height) = editor.size;
        tags = tags.push(tag(format!(
            "Cropped to {:.0} × {:.0}",
            (crop.right - crop.left) * width as f32,
            (crop.bottom - crop.top) * height as f32
        )));
    }
    if editor.is_muted() {
        tags = tags.push(tag("No sound".to_owned()));
    }
    row![
        brand,
        container(
            text(&editor.name)
                .font(BOLD)
                .size(size::TITLE)
                .wrapping(Wrapping::None)
        )
        .clip(true)
        .width(Fill),
        tags,
        text(format!("{} × {}", editor.size.0, editor.size.1))
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(24)
    .align_y(Center)
    .height(84)
    .padding([0, 28])
    .into()
}

fn tag<'a>(content: String) -> Element<'a, Input> {
    container(text(content).size(size::SMALL))
        .padding([5, 10])
        .style(styles::chip)
        .into()
}

fn picture(editor: &Editor) -> Element<'_, Input> {
    let shown: Element<_> = match editor.shown() {
        Some(picture) => image(picture.whole.clone())
            .content_fit(ContentFit::Contain)
            .width(Fill)
            .height(Fill)
            .into(),
        None => container(
            text(format!(
                "Reading the video  {:.0}%",
                editor.loaded() * 100.0
            ))
            .color(MUTED),
        )
        .center(Fill)
        .into(),
    };
    // The canvas stays the last of the same two, so it keeps its drag.
    let stage = stack![
        container(shown).padding(14).width(Fill).height(Fill),
        container(canvas(Cropper(editor)).width(Fill).height(Fill))
            .padding(14)
            .width(Fill)
            .height(Fill),
    ];
    container(stage)
        .width(Fill)
        .height(Fill)
        .style(styles::screen)
        .into()
}

fn transport(editor: &Editor) -> Element<'_, Input> {
    let [now, length, _] = editor.times();
    let play = button(
        container(
            text(if editor.is_playing() { "II" } else { "▶" })
                .font(BOLD)
                .size(size::ITEM),
        )
        .center_x(Fixed(26.0)),
    )
    .on_press(Input::Play)
    .padding([9, 16])
    .style(styles::run_button);
    let current = editor.parts()[editor.current()];
    let toggle = if current.kept {
        "Leave out part"
    } else {
        "Keep part"
    };
    let undo = button(row![text("Undo").size(size::SMALL), key("Ctrl+Z")].spacing(8))
        .on_press_maybe(editor.can_undo().then_some(Input::Undo))
        .padding([8, 12])
        .style(styles::key);
    row![
        play,
        row![
            text(now).font(BOLD).size(size::RECORDER),
            text(format!("/ {length}")).color(MUTED),
        ]
        .spacing(10)
        .align_y(Center),
        space::horizontal(),
        action("Split", "S", Input::Split, false),
        action(toggle, "Del", Input::Toggle, !current.kept),
        action("Crop", "C", Input::Cropping, editor.cropping),
        action(
            if editor.is_muted() {
                "Sound off"
            } else {
                "Sound on"
            },
            "M",
            Input::Mute,
            editor.is_muted()
        ),
        undo,
    ]
    .spacing(10)
    .align_y(Center)
    .height(46)
    .into()
}

fn action<'a>(name: &'a str, shortcut: &'a str, input: Input, on: bool) -> Element<'a, Input> {
    button(
        row![text(name).size(size::SMALL), key(shortcut)]
            .spacing(8)
            .align_y(Center),
    )
    .on_press(input)
    .padding([8, 12])
    .style(styles::tool(on))
    .into()
}

fn key(shortcut: &str) -> Element<'_, Input> {
    container(text(shortcut).size(11).color(MUTED))
        .padding([1, 6])
        .style(styles::chip)
        .into()
}

fn timeline(editor: &Editor) -> Element<'_, Input> {
    let tiles = (0..PICTURES).map(|tile| {
        let middle = (f32::from(tile) + 0.5) / f32::from(PICTURES);
        let picture: Element<_> = match editor.picture(middle) {
            Some(picture) => image(picture.small.clone())
                .content_fit(ContentFit::Fill)
                .width(Fill)
                .height(Fill)
                .into(),
            None => space().width(Fill).height(Fill).into(),
        };
        container(picture)
            .width(FillPortion(1))
            .padding(Padding::ZERO.right(1))
            .clip(true)
            .into()
    });
    let pictures = column![
        space().height(RULER),
        container(row(tiles).width(Fill).height(Fill))
            .width(Fill)
            .height(TILES)
            .clip(true)
            .padding(Padding::from([0.0, SIDE]))
            .style(styles::screen),
    ];
    stack![pictures, canvas(Timeline(editor)).width(Fill).height(Fill)]
        .height(RULER + TILES + BELOW)
        .into()
}

fn side(editor: &Editor) -> Element<'_, Input> {
    let current = editor.current();
    let parts = editor
        .parts()
        .into_iter()
        .enumerate()
        .map(|(index, part)| part_row(index, part, index == current));
    let list = scrollable(column(parts).spacing(4)).height(Fill);
    let output = column![
        heading("WRITE"),
        row![
            text(clock(editor.kept())).font(BOLD).size(34).color(SIGNAL),
            text("long").color(MUTED),
        ]
        .spacing(10)
        .align_y(iced::alignment::Vertical::Bottom),
        column(Format::ALL.map(|format| format_row(editor, format))).spacing(4),
        save(editor),
    ]
    .spacing(14);
    container(
        column![heading("PARTS"), list, rule(), output]
            .spacing(14)
            .padding(Padding::from([22, 24])),
    )
    .width(Fixed(380.0))
    .height(Fill)
    .into()
}

fn heading<'a>(name: &'a str) -> Element<'a, Input> {
    text(name).font(BOLD).size(size::SMALL).color(MUTED).into()
}

fn part_row<'a>(index: usize, part: Part, current: bool) -> Element<'a, Input> {
    let color = if part.kept { INK } else { faded(INK, 0.4) };
    let state = if part.kept {
        text("kept").size(size::SMALL).color(MUTED)
    } else {
        text("left out").size(size::SMALL).color(SIGNAL)
    };
    let marker = container(space())
        .width(3)
        .height(Fill)
        .style(styles::marker(current));
    button(
        row![
            marker,
            text(format!("{:02}", index + 1))
                .size(size::SMALL)
                .color(SIGNAL),
            column![
                text(format!("{} to {}", clock(part.from), clock(part.to))).color(color),
                text(format!("{} long", clock(part.to - part.from)))
                    .size(size::SMALL)
                    .color(MUTED),
            ]
            .spacing(2)
            .width(Fill),
            state,
        ]
        .spacing(12)
        .align_y(Center)
        .height(48),
    )
    .on_press(Input::TogglePart(index))
    .padding(Padding::ZERO.right(12))
    .width(Fill)
    .style(styles::lit_row(if current { 1.0 } else { 0.0 }))
    .into()
}

fn format_row(editor: &Editor, format: Format) -> Element<'_, Input> {
    let (shortcut, name, about) = match format {
        Format::Same => ("1", "MP4, same quality", "As sharp as the original"),
        Format::Small => ("2", "MP4, under 10 MB", "Small enough for a chat"),
        Format::Gif => ("3", "GIF", "No sound, at most 720 pixels"),
    };
    let chosen = editor.format == format;
    button(
        row![
            column![
                text(name).color(if chosen { INK } else { MUTED }),
                text(about).size(size::SMALL).color(MUTED),
            ]
            .spacing(2)
            .width(Fill),
            key(shortcut),
        ]
        .align_y(Center),
    )
    .on_press(Input::Format(format))
    .padding([8, 12])
    .width(Fill)
    .style(styles::tool(chosen))
    .into()
}

fn save(editor: &Editor) -> Element<'_, Input> {
    let Some(progress) = editor.progress else {
        return button(container(text("Save and copy").font(BOLD)).center_x(Fill))
            .on_press(Input::Save)
            .padding([12, 18])
            .width(Fill)
            .style(styles::run_button)
            .into();
    };
    let part = (progress * 1000.0) as u16;
    let bar = row![
        container(space())
            .width(FillPortion(part.max(1)))
            .height(6)
            .style(styles::knob(true)),
        container(space())
            .width(FillPortion(1000_u16.saturating_sub(part).max(1)))
            .height(6)
            .style(styles::knob(false)),
    ];
    column![
        row![
            text(format!("Writing  {:.0}%", progress * 100.0)).width(Fill),
            button(text("Cancel").size(size::SMALL))
                .on_press(Input::Close)
                .padding([6, 12])
                .style(styles::key),
        ]
        .align_y(Center),
        bar,
    ]
    .spacing(10)
    .into()
}

fn footer(editor: &Editor) -> Element<'_, Input> {
    let hints = row![
        hint("Space", "play"),
        hint("←→", "move, Shift a second"),
        hint(", .", "one picture"),
        hint("S", "split"),
        hint("Del", "leave out"),
        hint("C", "crop"),
        hint("M", "sound"),
        hint("Enter", "save and copy"),
        hint(
            "Esc",
            if editor.cropping {
                "stop cropping"
            } else {
                "close"
            }
        ),
    ]
    .spacing(22);
    let (message, color) = match &editor.problem {
        Some(problem) => (problem.clone(), SIGNAL),
        None if editor.loaded() < 1.0 => {
            (format!("Reading {:.0}%", editor.loaded() * 100.0), MUTED)
        }
        None => (String::new(), MUTED),
    };
    row![
        hints,
        space::horizontal(),
        text(message).size(size::SMALL).color(color),
    ]
    .align_y(Center)
    .height(50)
    .padding([0, 28])
    .into()
}
