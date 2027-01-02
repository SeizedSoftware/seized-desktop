//! Draws the image converter.

use desktop_core::files;
use iced::{
    Alignment::Center,
    ContentFit, Element,
    Length::Fill,
    Padding, mouse,
    widget::{button, column, container, image, mouse_area, row, space, text, text::Wrapping},
};

use super::state::{Converter, Format, Input, Phase, Quality, Row, Scale};
use crate::{
    theme::{BOLD, INK, MUTED, PENDING, signal, size, styles},
    widgets::panel::{framed, header, hint, rule, vertical_rule},
};

pub fn view(converter: &Converter) -> Element<'_, Input> {
    let title = match converter.count() {
        1 => "Convert 1 picture".to_owned(),
        count => format!("Convert {count} pictures"),
    };
    let panel = column![
        header(),
        container(text(title).font(BOLD).size(size::TITLE))
            .padding([0, 28])
            .center_y(66),
        rule(),
        row![pictures(converter), vertical_rule(), options(converter)].height(Fill),
        rule(),
        footer(converter),
    ];
    framed(panel, Input::Close)
}

fn pictures(converter: &Converter) -> Element<'_, Input> {
    let rows = converter.visible().map(picture);
    mouse_area(
        container(column(rows).spacing(2))
            .padding([10, 0])
            .width(Fill)
            .height(Fill),
    )
    .on_scroll(|delta| {
        let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
        Input::Scroll(if y < 0.0 { 1 } else { -1 })
    })
    .into()
}

fn picture(one: &Row) -> Element<'_, Input> {
    let small: Element<_> = match one.look.as_ref().and_then(|look| look.picture.clone()) {
        Some(picture) => image(picture)
            .content_fit(ContentFit::Contain)
            .width(Fill)
            .height(Fill)
            .into(),
        None => space().into(),
    };
    let about = match &one.look {
        Some(look) => format!(
            "{} × {}   {}",
            look.width,
            look.height,
            files::size(look.bytes)
        ),
        None => String::new(),
    };
    let (result, color) = match &one.result {
        None => (String::new(), MUTED),
        Some(Ok(bytes)) => (files::size(*bytes), signal()),
        Some(Err(problem)) => (problem.clone(), PENDING),
    };
    row![
        container(small).width(64).height(42).style(styles::screen),
        column![
            container(text(&one.name).wrapping(Wrapping::None))
                .clip(true)
                .width(Fill),
            text(about).size(size::SMALL).color(MUTED),
        ]
        .spacing(2)
        .width(Fill),
        text(result).font(BOLD).color(color),
    ]
    .spacing(16)
    .align_y(Center)
    .height(48)
    .padding([0, 28])
    .into()
}

fn options(converter: &Converter) -> Element<'_, Input> {
    let now = converter.options;
    let can_change = converter.phase == Phase::Choosing;
    let choice = |label: &'static str, chosen: bool, input: Input| -> Element<'_, Input> {
        button(text(label).size(size::SMALL).center().width(Fill))
            .on_press_maybe(can_change.then_some(input))
            .padding([8, 4])
            .width(Fill)
            .style(styles::tool(chosen))
            .into()
    };
    let formats = Format::ALL.map(|format| {
        let label = match format {
            Format::Keep => "Same",
            Format::Jpeg => "JPG",
            Format::Webp => "WebP",
            Format::Png => "PNG",
        };
        choice(label, format == now.format, Input::Format(format))
    });
    let scales = Scale::ALL.map(|scale| {
        let label = match scale {
            Scale::Original => "Same",
            Scale::Longest(1920) => "1920",
            Scale::Longest(1280) => "1280",
            Scale::Longest(_) => "800",
            Scale::Half => "Half",
        };
        choice(label, scale == now.scale, Input::Scale(scale))
    });
    let qualities = Quality::ALL.map(|quality| {
        let label = match quality {
            Quality::Best => "Best",
            Quality::Good => "Good",
            Quality::Small => "Smallest",
        };
        choice(label, quality == now.quality, Input::Quality(quality))
    });
    let group = |key, name, about, choices| {
        column![
            row![
                text(key).size(size::SMALL).color(MUTED),
                text(name).font(BOLD)
            ]
            .spacing(10),
            row(choices).spacing(4),
            text(about).size(size::SMALL).color(MUTED),
        ]
        .spacing(8)
    };
    column![
        group("F", "Kind of file", "JPG is for photos", Vec::from(formats)),
        group(
            "S",
            "Longest side, in pixels",
            "Never made larger",
            Vec::from(scales)
        ),
        group("Q", "Quality", "For JPG and WebP", Vec::from(qualities)),
        space::vertical(),
        text("The originals stay. Hidden details, such as where a photo was taken, are left out.")
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(26)
    .padding(Padding::from([22, 26]))
    .width(400)
    .into()
}

fn footer(converter: &Converter) -> Element<'_, Input> {
    let (tried, failed) = converter.tried();
    let count = converter.count();
    let message: Element<_> = match converter.phase {
        Phase::Choosing => row![hint("Enter", "convert"), hint("Esc", "close")]
            .spacing(22)
            .into(),
        Phase::Working => text(format!("{tried} of {count}")).color(MUTED).into(),
        Phase::Done => {
            let (before, after) = converter.saved();
            let mut message =
                format!("{before} became {after}. Closing this copies the new files.");
            if failed > 0 {
                message = format!("{failed} of {count} failed. {message}");
            }
            text(message).color(INK).into()
        }
    };
    let (label, input) = match converter.phase {
        Phase::Choosing => ("Convert", Some(Input::Start)),
        Phase::Working => ("Working", None),
        Phase::Done => ("Done", Some(Input::Close)),
    };
    row![
        message,
        space::horizontal(),
        button(text(label).font(BOLD).size(size::SMALL))
            .on_press_maybe(input)
            .padding([7, 18])
            .style(styles::run_button),
    ]
    .align_y(Center)
    .height(50)
    .padding([0, 28])
    .into()
}
