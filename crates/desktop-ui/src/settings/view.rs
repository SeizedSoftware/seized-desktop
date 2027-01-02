//! Draws the settings window.

use iced::{
    Alignment::{Center, End, Start},
    Element,
    Length::{Fill, FillPortion},
    Padding, mouse,
    widget::{button, column, container, mouse_area, row, space, text, text::Wrapping, text_input},
};

use super::state::{Input, Item, Pick, Section, Settings, Switch, Value};
use crate::{
    theme::{BOLD, FONT, INK, MUTED, PENDING, size, styles},
    widgets::{
        RECORDER_HEIGHT,
        panel::{framed, header, hint, rule, vertical_rule},
        recorder,
    },
};

/// The field for a folder, to give it focus.
pub const FOLDER: &str = "folder";

pub fn view(settings: &Settings) -> Element<'_, Input> {
    let panel = column![
        header(),
        match &settings.recording {
            Some(recording) => recorder(recording),
            None => title(settings),
        },
        rule(),
        row![sections(settings), vertical_rule(), list(settings)].height(Fill),
        rule(),
        footer(settings),
    ];
    framed(panel, Input::Close)
}

fn title(settings: &Settings) -> Element<'_, Input> {
    let (message, color) = match &settings.problem {
        Some(problem) => (problem.as_str(), PENDING),
        None => ("Changes are saved at once", MUTED),
    };
    column![
        text("Settings").size(size::RECORDER).line_height(1.0),
        text(message).size(size::SMALL).color(color),
    ]
    .spacing(6)
    .height(RECORDER_HEIGHT)
    .padding([18, 28])
    .into()
}

fn sections(settings: &Settings) -> Element<'_, Input> {
    let sections = Section::ALL.map(|section| {
        let selected = section == settings.section;
        let content = row![
            marker(selected),
            text(section.name())
                .size(size::ITEM)
                .font(if selected { BOLD } else { FONT }),
        ]
        .spacing(25)
        .align_y(Center);
        button(content)
            .on_press(Input::Open(section))
            .padding(0)
            .width(Fill)
            .height(53)
            .style(styles::row(selected))
            .into()
    });
    container(column(sections))
        .padding([12, 0])
        .width(FillPortion(3))
        .height(Fill)
        .into()
}

fn marker<'a>(selected: bool) -> Element<'a, Input> {
    container(space())
        .width(3)
        .height(Fill)
        .style(styles::marker(selected))
        .into()
}

fn list(settings: &Settings) -> Element<'_, Input> {
    let rows = settings.rows().enumerate();
    let rows = rows.map(|(index, (item, selected))| setting(settings, index, item, selected));
    mouse_area(
        container(column(rows))
            .padding([12, 0])
            .width(FillPortion(8))
            .height(Fill),
    )
    .on_scroll(|delta| {
        let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
        Input::Scroll(if y < 0.0 { 1 } else { -1 })
    })
    .into()
}

fn setting<'a>(
    settings: &'a Settings,
    index: usize,
    item: &'a Item,
    selected: bool,
) -> Element<'a, Input> {
    let (name, about) = words(item);
    let control: Element<_> = match (settings.value(item), &settings.typing) {
        (Value::Folder(_), Some(typing)) if selected => text_input(
            if *item == Item::SyncFolder {
                "Such as ~/Sync/seized-desktop"
            } else {
                "Empty for the usual folder"
            },
            typing,
        )
        .id(FOLDER)
        .on_input(Input::Type)
        .width(380)
        .size(size::BODY)
        .padding([6, 10])
        .style(styles::field)
        .into(),
        (Value::Folder(folder), _) if folder.is_empty() => {
            text("None").size(size::SMALL).color(MUTED).into()
        }
        (Value::Folder(folder), _) => text(folder)
            .size(size::SMALL)
            .wrapping(Wrapping::None)
            .into(),
        (Value::Switch(on), _) => switch(on),
        (Value::Pick(words), _) => row![
            text(words).size(size::SMALL).color(INK),
            text("Enter").size(size::SMALL).font(BOLD).color(MUTED),
        ]
        .spacing(10)
        .into(),
        (Value::Hotkey(hotkey), _) => {
            let (label, color) = match hotkey {
                Some(hotkey) => (hotkey.to_string(), INK),
                None => ("Not set".to_owned(), MUTED),
            };
            text(label).size(size::SMALL).color(color).into()
        }
    };
    let content = row![
        marker(selected),
        column![
            text(name)
                .size(size::ITEM)
                .font(if selected { BOLD } else { FONT })
                .wrapping(Wrapping::None),
            text(about)
                .size(size::SMALL)
                .color(MUTED)
                .wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Fill)
        .clip(true),
        control,
    ]
    .spacing(25)
    .align_y(Center)
    .padding(Padding::ZERO.right(28));
    mouse_area(
        button(content)
            .on_press(Input::Change)
            .padding(0)
            .width(Fill)
            .height(53)
            .style(styles::row(selected)),
    )
    .on_enter(Input::Point(index))
    .into()
}

fn switch<'a>(on: bool) -> Element<'a, Input> {
    let knob = container(space())
        .width(16)
        .height(16)
        .style(styles::knob(on));
    row![
        text(if on { "On" } else { "Off" })
            .size(size::SMALL)
            .color(if on { INK } else { MUTED }),
        container(knob)
            .width(44)
            .height(22)
            .padding(3)
            .align_x(if on { End } else { Start })
            .style(styles::screen),
    ]
    .spacing(12)
    .align_y(Center)
    .into()
}

fn words(item: &Item) -> (&str, &str) {
    match item {
        Item::ScreenshotFolder => ("Folder", "Where screenshots are saved"),
        Item::RecordingFolder => ("Folder", "Where recordings are saved"),
        Item::SyncFolder => (
            "Shared folder",
            "One that Syncthing or Nextcloud syncs. Empty turns it off",
        ),
        Item::Switch(Switch::Save) => ("Save as a file", "Every screenshot"),
        Item::Switch(Switch::Copy) => ("Copy to the clipboard", "Every screenshot"),
        Item::Switch(Switch::Edit) => ("Open the editor", "After selecting a region"),
        Item::Switch(Switch::ComputerSound) => ("Computer sound", "Everything the computer plays"),
        Item::Switch(Switch::Microphone) => ("Microphone", "Also records your voice"),
        Item::Switch(Switch::Countdown) => ("Count down first", "Three seconds to get ready"),
        Item::Switch(Switch::Clipboard) => (
            "Clipboard history",
            "Only in memory. Turning it off forgets it",
        ),
        Item::Switch(Switch::Laser) => (
            "Show it now",
            "A bright dot follows your pointer; clicks still work",
        ),
        Item::Switch(Switch::LaserTrail) => ("Trail", "A short line that fades behind the dot"),
        Item::Pick(Pick::Screens) => ("Where", "The built-in screen, or every connected one"),
        Item::Pick(Pick::Color) => ("Colour", "Red, green, blue or yellow"),
        Item::Pick(Pick::Size) => ("Size", "Of the dot"),
        Item::Language(code) => (language(code), "Recognized when you copy text"),
        Item::Hotkey(target) => (target.name(), target.command()),
    }
}

/// The name of a language Tesseract can read, or its code for less common ones.
fn language(code: &str) -> &str {
    match code {
        "deu" => "German",
        "eng" => "English",
        "fra" => "French",
        "ita" => "Italian",
        "nld" => "Dutch",
        "pol" => "Polish",
        "por" => "Portuguese",
        "spa" => "Spanish",
        "tur" => "Turkish",
        _ => code,
    }
}

fn footer(settings: &Settings) -> Element<'_, Input> {
    let hints = if settings.typing.is_some() {
        row![hint("Enter", "save"), hint("Esc", "cancel")]
    } else {
        row![
            hint("↑↓", "choose"),
            hint("Enter", "change"),
            hint("Tab", "next group"),
            hint("Esc", "close"),
        ]
    };
    container(hints.spacing(22).align_y(Center))
        .padding([16, 28])
        .into()
}
