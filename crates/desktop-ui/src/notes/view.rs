//! Draws the notes.

use desktop_core::note::{Note, NoteKind};
use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, FillPortion},
    Padding,
    keyboard::{self, key},
    mouse,
    widget::{
        button, column, container, mouse_area, row, space, text, text::Wrapping, text_editor,
        text_editor::Binding, text_input,
    },
};

use super::state::{Input, Notes};
use crate::{
    theme::{BOLD, MUTED, PENDING, signal, size, styles},
    widgets::panel::{first_line, framed, header, hint, rule, vertical_rule},
};

pub const PROMPT: &str = "prompt";
pub const EDITOR: &str = "editor";

struct Words {
    search: &'static str,
    write: &'static str,
    none: &'static str,
    nothing_found: &'static str,
}

const NOTES: Words = Words {
    search: "Search your notes",
    write: "Write something. It is saved by itself.",
    none: "No notes yet. Just start typing.",
    nothing_found: "No note has that in it.",
};

const SNIPPETS: Words = Words {
    search: "Search your snippets",
    write: "Write text you need often. {date} and {time} are filled in when you copy it.",
    none: "No snippets yet. Press Tab and write one.",
    nothing_found: "No snippet has that in it.",
};

fn words(notes: &Notes) -> &'static Words {
    match notes.kind {
        NoteKind::Note => &NOTES,
        NoteKind::Snippet => &SNIPPETS,
    }
}

pub fn view(notes: &Notes) -> Element<'_, Input> {
    let prompt = row![
        text(">").font(BOLD).size(size::PROMPT).color(signal()),
        text_input(words(notes).search, &notes.query)
            .id(PROMPT)
            .on_input(Input::Search)
            .size(size::PROMPT)
            .padding(0)
            .style(styles::prompt),
        small_button("New", "Ctrl+N", Some(Input::New)),
    ]
    .spacing(16)
    .align_y(Center)
    .height(76)
    .padding([0, 28]);

    let editor = text_editor(&notes.content)
        .id(EDITOR)
        .placeholder(words(notes).write)
        .on_action(Input::Edit)
        .key_binding(binding)
        .size(size::BODY)
        .line_height(1.5)
        .padding(16)
        .height(Fill)
        .style(styles::page);

    let panel = column![
        header(),
        prompt,
        rule(),
        row![
            list(notes),
            vertical_rule(),
            container(editor)
                .padding(24)
                .width(FillPortion(13))
                .height(Fill),
        ]
        .height(Fill),
        rule(),
        footer(notes),
    ];
    framed(panel, Input::Close)
}

/// Leaves the window's own keys alone; the editor would type or forget them.
fn binding(press: text_editor::KeyPress) -> Option<Binding<Input>> {
    let is_ours = match press.key.as_ref() {
        keyboard::Key::Named(key::Named::Escape | key::Named::Tab) => true,
        keyboard::Key::Named(key::Named::ArrowUp | key::Named::ArrowDown) => press.modifiers.alt(),
        keyboard::Key::Named(key::Named::Enter) => press.modifiers.control(),
        keyboard::Key::Character("n" | "d" | "z" | "p" | "f") => press.modifiers.control(),
        _ => false,
    };
    if is_ours {
        None
    } else {
        Binding::from_key_press(press)
    }
}

fn footer(notes: &Notes) -> Element<'_, Input> {
    let message: Element<_> = match (&notes.problem, notes.last_deleted()) {
        (Some(problem), _) => text(problem).size(size::SMALL).color(PENDING).into(),
        (None, Some(note)) => row![
            container(
                text(format!("Deleted “{}”", first_line(&note.text)))
                    .size(size::SMALL)
                    .color(MUTED)
                    .wrapping(Wrapping::None),
            )
            .clip(true)
            .max_width(330),
            small_button("Undo", "Ctrl+Z", Some(Input::Undo)),
        ]
        .spacing(12)
        .align_y(Center)
        .into(),
        (None, None) => space().into(),
    };
    row![
        hint("Tab", "search or write"),
        hint("Alt+↑↓", "choose"),
        hint("Esc", "close"),
        space::horizontal(),
        message,
        match notes.kind {
            NoteKind::Note => small_button("Pin", "Ctrl+P", Some(Input::Pin)),
            NoteKind::Snippet => small_button("Copy", "Enter", Some(Input::Copy)),
        },
        small_button("Delete", "Ctrl+D", Some(Input::DeleteCurrent)),
    ]
    .spacing(16)
    .align_y(Center)
    .height(46)
    .padding([0, 28])
    .into()
}

fn small_button<'a>(label: &'a str, key: &'a str, input: Option<Input>) -> Element<'a, Input> {
    let content = row![
        text(label).size(size::SMALL),
        text(key).size(size::SMALL).color(MUTED),
    ];
    button(content.spacing(8))
        .on_press_maybe(input)
        .padding([5, 10])
        .style(styles::key)
        .into()
}

fn list(notes: &Notes) -> Element<'_, Input> {
    let list: Element<_> = if notes.count() == 0 {
        let message = if notes.is_empty() {
            words(notes).none
        } else {
            words(notes).nothing_found
        };
        container(text(message)).padding([16, 28]).into()
    } else {
        let rows = notes.rows().enumerate();
        column(rows.map(|(row, (note, is_open))| note_row(row, note, is_open))).into()
    };
    mouse_area(
        container(list)
            .padding([8, 0])
            .width(FillPortion(8))
            .height(Fill),
    )
    .on_scroll(|delta| {
        let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
        Input::Scroll(if y < 0.0 { 1 } else { -1 })
    })
    .into()
}

fn note_row(row: usize, note: &Note, is_open: bool) -> Element<'_, Input> {
    let title = text(first_line(&note.text))
        .size(size::BODY)
        .font(if is_open { BOLD } else { crate::theme::FONT })
        .wrapping(Wrapping::None);
    let content = row![
        container(space())
            .width(3)
            .height(Fill)
            .style(styles::marker(is_open)),
        container(title).clip(true).width(Fill),
        button(text("×").size(size::ITEM).line_height(1.0))
            .on_press(Input::Delete(row))
            .padding([6, 10])
            .style(styles::quiet),
    ]
    .spacing(25)
    .align_y(Center)
    .padding(Padding::ZERO.right(14));
    button(content)
        .on_press(Input::Open(row))
        .padding(0)
        .width(Fill)
        .height(50)
        .style(styles::row(is_open))
        .into()
}
