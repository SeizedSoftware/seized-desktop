//! Draws the window to send files.

use desktop_core::{
    files,
    send::{Device, Progress},
};
use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, FillPortion},
    Padding, mouse,
    widget::{
        button, column, container, image, mouse_area, row, space, text, text::Wrapping, text_input,
    },
};

use super::{
    Window,
    state::{Input, Sender},
};
use crate::{
    theme::{BOLD, FONT, INK, MUTED, PENDING, faded, signal, size, styles},
    widgets::panel::{framed, header, hint, rule, vertical_rule},
};

/// The id of the field for the code, to give it focus.
pub const CODE: &str = "code";

pub fn view(window: &Window) -> Element<'_, Input> {
    let panel = column![
        header(),
        title(window),
        rule(),
        row![devices(&window.sender), vertical_rule(), link(window)].height(Fill),
        rule(),
        footer(&window.sender),
    ];
    framed(panel, Input::Close)
}

fn title(window: &Window) -> Element<'_, Input> {
    let files = &window.offer.files;
    let all = files::size(files.iter().map(|(_, size)| size).sum());
    let (what, names) = match files.as_slice() {
        [(name, _)] => (format!("Send {name}"), all),
        _ => {
            let names: Vec<_> = files.iter().map(|(name, _)| name.as_str()).collect();
            let what = format!("Send {} files", files.len());
            (what, format!("{all}   {}", names.join(", ")))
        }
    };
    row![
        container(
            text(what)
                .font(BOLD)
                .size(size::TITLE)
                .wrapping(Wrapping::None)
        )
        .max_width(700)
        .clip(true),
        container(text(names).color(MUTED).wrapping(Wrapping::None))
            .width(Fill)
            .clip(true),
    ]
    .spacing(20)
    .align_y(Center)
    .height(66)
    .padding([0, 28])
    .into()
}

fn devices(sender: &Sender) -> Element<'_, Input> {
    if sender.devices.is_empty() {
        let message = column![
            text("Looking for devices").font(BOLD),
            text("Open LocalSend on your phone.\nBoth have to be on the same network.")
                .color(MUTED)
                .center(),
        ]
        .spacing(10)
        .align_x(Center);
        return container(message).center(Fill).into();
    }
    let rows = sender.rows().enumerate();
    let rows = rows.map(|(place, (one, selected))| device(place, one, selected, sender));
    container(column(rows)).padding([8, 0]).width(Fill).into()
}

fn device<'a>(
    place: usize,
    device: &'a Device,
    selected: bool,
    sender: &Sender,
) -> Element<'a, Input> {
    let (state, color) = match sender.progress.as_ref().filter(|_| selected) {
        None => (String::new(), MUTED),
        Some(Progress::Asking) => ("Accept it on the device".to_owned(), INK),
        Some(Progress::NeedsCode(_)) => ("Wants a code".to_owned(), PENDING),
        Some(Progress::Sending(part)) => (format!("{:.0}%", part * 100.0), signal()),
        Some(Progress::Done) => ("Sent".to_owned(), signal()),
        Some(Progress::Failed(problem)) => (problem.clone(), PENDING),
    };
    let part = match sender.progress {
        Some(Progress::Sending(part)) if selected => part,
        Some(Progress::Done) if selected => 1.0,
        _ => 0.0,
    };
    let done = (part.clamp(0.0, 1.0) * 1000.0) as u16;
    let bar = row![
        container(space())
            .width(FillPortion(done))
            .height(2)
            .style(styles::marker(done > 0)),
        space().width(FillPortion(1000 - done)).height(2),
    ];
    let about = row![
        container(space())
            .width(3)
            .height(Fill)
            .style(styles::marker(selected)),
        column![
            container(
                text(&device.name)
                    .font(if selected { BOLD } else { FONT })
                    .wrapping(Wrapping::None)
            )
            .clip(true)
            .width(Fill),
            text(&device.kind).size(size::SMALL).color(MUTED),
        ]
        .spacing(2)
        .width(Fill),
        text(state).font(BOLD).size(size::SMALL).color(color),
    ]
    .spacing(17)
    .align_y(Center)
    .padding(Padding::ZERO.right(28).left(8))
    .height(54);
    let content = container(column![about, bar]).style(move |_| {
        if selected {
            container::background(faded(INK, 0.08))
        } else {
            container::Style::default()
        }
    });
    mouse_area(content)
        .on_press(Input::Click(place))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

fn link(window: &Window) -> Element<'_, Input> {
    let content: Element<_> = match (&window.code, &window.offer.link) {
        (Some(code), Some((link, _))) => {
            let count = window.sender.fetched.len();
            let about = match count {
                0 => "Scan this with the camera of your phone. Anyone with the link can get the \
                      files while this window is open."
                    .to_owned(),
                _ => format!("{count} of {} fetched", window.offer.files.len()),
            };
            column![
                text("Without an app").font(BOLD),
                image(code.clone())
                    .width(260)
                    .height(260)
                    .filter_method(image::FilterMethod::Nearest),
                text(link).size(size::SMALL).center(),
                text(about)
                    .size(size::SMALL)
                    .color(if count > 0 { signal() } else { MUTED })
                    .center(),
            ]
            .spacing(14)
            .align_x(Center)
            .into()
        }
        _ => text("This computer has no network now")
            .color(PENDING)
            .center()
            .into(),
    };
    container(content)
        .center_x(390)
        .center_y(Fill)
        .padding([0, 24])
        .into()
}

fn footer(sender: &Sender) -> Element<'_, Input> {
    let left: Element<_> = if let Some(Progress::NeedsCode(wrong)) = sender.progress {
        let question = if wrong {
            "That is not the code"
        } else {
            "The code of the device"
        };
        row![
            text(question).color(if wrong { PENDING } else { INK }),
            text_input("", &sender.code)
                .id(CODE)
                .on_input(Input::Code)
                .padding([5, 10])
                .width(160)
                .style(styles::field),
        ]
        .spacing(14)
        .align_y(Center)
        .into()
    } else if sender.is_busy() {
        hint("Esc", "stop")
    } else {
        row![
            hint("Up Down", "device"),
            hint("Enter", "send"),
            hint("Esc", "close")
        ]
        .spacing(22)
        .into()
    };
    let (label, input) = if sender.is_busy() {
        ("Stop", Some(Input::Cancel))
    } else if sender.progress == Some(Progress::Done) {
        ("Done", Some(Input::Close))
    } else {
        let can = !sender.devices.is_empty();
        ("Send", can.then_some(Input::Send))
    };
    row![
        left,
        space::horizontal(),
        button(text(label).font(BOLD).size(size::SMALL))
            .on_press_maybe(input)
            .padding([8, 18])
            .style(styles::run_button),
    ]
    .align_y(Center)
    .height(50)
    .padding([0, 28])
    .into()
}
