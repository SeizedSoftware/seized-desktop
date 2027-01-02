//! Draws the "Your desktop" window.

use std::path::Path;

use desktop_core::shell::{Accent, Part, WidgetKind};
use iced::{
    Alignment::Center,
    Color, ContentFit, Element,
    Length::{Fill, FillPortion},
    Padding, Size,
    widget::{
        button, canvas, column, container, image, mouse_area, responsive, row, space, stack, text,
        text::Wrapping, text_input,
    },
};

use super::{
    preview::Preview,
    state::{Input, Page, Row, Tab},
};
use crate::{
    theme::{BOLD, FONT, INK, MUTED, PANEL, PENDING, faded, signal, size, styles},
    widgets::panel::{framed, hint, rule, vertical_rule},
};

/// The field for the name of a setup, to give it focus.
pub const NAME: &str = "setup-name";

/// How many wallpapers show beside each other.
const WALLPAPERS: usize = 4;

pub fn view(page: &Page) -> Element<'_, Input> {
    let panel = column![
        title(page),
        rule(),
        row![
            container(column![tabs(page), list(page)])
                .width(FillPortion(7))
                .height(Fill),
            vertical_rule(),
            container(preview(page))
                .width(FillPortion(5))
                .height(Fill)
                .padding(24),
        ]
        .height(Fill),
        rule(),
        footer(page),
    ];
    framed(panel, Input::Close)
}

fn title(page: &Page) -> Element<'_, Input> {
    let (message, color) = match &page.problem {
        Some(problem) => (problem.as_str(), PENDING),
        None if page.facts.has_cosmic => ("Changes what you see right away", MUTED),
        None => ("COSMIC is not here, so only what is ours can change", MUTED),
    };
    let current = page.setups.iter().find(|(_, one)| one == page.config());
    let setup = current.map(|(name, _)| {
        row![
            text("Setup").size(size::SMALL).color(MUTED),
            text(name.as_str())
                .size(size::BODY)
                .font(BOLD)
                .color(signal()),
        ]
        .spacing(10)
        .align_y(Center)
    });
    row![
        text("Your desktop").size(size::TITLE).line_height(1.0),
        text(message).size(size::SMALL).color(color),
        space::horizontal(),
    ]
    .push(setup)
    .spacing(20)
    .align_y(Center)
    .height(64)
    .padding([0, 28])
    .into()
}

fn tabs(page: &Page) -> Element<'_, Input> {
    let tabs = Tab::ALL.map(|tab| {
        let is_open = tab == page.tab;
        let name = text(tab.name()).size(size::BODY);
        let name = name.font(if is_open { BOLD } else { FONT });
        button(name)
            .on_press(Input::Open(tab))
            .padding([7, 14])
            .style(styles::tool(is_open))
            .into()
    });
    container(row(tabs).spacing(6))
        .padding(Padding::from([14, 24]).bottom(6))
        .into()
}

fn list(page: &Page) -> Element<'_, Input> {
    responsive(move |space: Size| {
        let rows = page.rows();
        // Twelve rows fit on a small laptop, and six do not look lost on a
        // large screen.
        let height = ((space.height - 16.0) / rows.len() as f32).clamp(36.0, 68.0);
        let rows = rows.into_iter().enumerate();
        column(rows.map(|(at, row)| line(page, at, row, height)))
            .padding([8, 0])
            .into()
    })
    .into()
}

fn line(page: &Page, at: usize, what: Row, height: f32) -> Element<'_, Input> {
    let is_selected = at == page.selected;
    let (name, about) = words(&what);
    let control = control(page, at, &what, height);
    let mut words = column![
        text(name)
            .size(if height < 46.0 {
                size::BODY
            } else {
                size::ITEM
            })
            .font(if is_selected { BOLD } else { FONT })
            .wrapping(Wrapping::None),
    ];
    if height >= 52.0 && !about.is_empty() {
        words = words.push(
            text(about)
                .size(size::SMALL)
                .color(MUTED)
                .wrapping(Wrapping::None),
        );
    }
    let marker = container(space())
        .width(3)
        .height(Fill)
        .style(styles::marker(is_selected));
    let content = row![
        marker,
        container(words.spacing(1)).width(Fill).clip(true),
        control,
    ]
    .spacing(21)
    .align_y(Center)
    .height(height)
    .padding(Padding::ZERO.right(24));
    let light = if is_selected { 0.05 } else { 0.0 };
    let content = container(content).style(move |_: &_| container::background(faded(INK, light)));
    // Moving, and not being there: a page that opens under a resting pointer
    // keeps the first row.
    mouse_area(content)
        .on_move(move |_| Input::Point(at))
        .into()
}

fn control<'a>(page: &'a Page, at: usize, what: &Row, height: f32) -> Element<'a, Input> {
    let (choices, now) = page.choices(what);
    match what {
        Row::Wallpaper => wallpapers(page, at, now.unwrap_or(0), height),
        Row::Accent => {
            let swatches = Accent::ALL.iter().enumerate().map(|(choice, (_, accent))| {
                let [red, green, blue] = accent.0;
                button(space())
                    .on_press(Input::Choose(at, choice))
                    .width(30)
                    .height(26)
                    .style(styles::swatch(
                        Color::from_rgb8(red, green, blue),
                        now == Some(choice),
                    ))
                    .into()
            });
            row(swatches).spacing(8).into()
        }
        Row::Keep => keep(page),
        Row::Setup(name) => {
            let is_doubted = page.doubted.as_ref() == Some(name);
            let remove = if is_doubted { "Delete it?" } else { "Delete" };
            row![
                action("Use", Input::Use(name.clone()), true),
                action(remove, Input::Remove(name.clone()), is_doubted),
            ]
            .spacing(8)
            .into()
        }
        Row::PutBack => action("Put back", Input::PutBack, true),
        _ => segments(at, choices, now),
    }
}

/// The choices beside each other, and the one that is taken filled in.
fn segments<'a>(at: usize, choices: Vec<&'static str>, now: Option<usize>) -> Element<'a, Input> {
    let segments = choices.into_iter().enumerate().map(|(choice, name)| {
        let is_taken = now == Some(choice);
        button(
            text(name)
                .size(size::SMALL)
                .font(if is_taken { BOLD } else { FONT })
                .wrapping(Wrapping::None),
        )
        .on_press(Input::Choose(at, choice))
        .padding([5, 11])
        .style(move |_, status| {
            let is_hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let light = if is_hovered { 0.1 } else { 0.0 };
            button::Style {
                background: Some(
                    if is_taken {
                        signal()
                    } else {
                        faded(INK, light)
                    }
                    .into(),
                ),
                text_color: if is_taken { PANEL } else { MUTED },
                border: iced::border::rounded(5),
                ..button::Style::default()
            }
        })
        .into()
    });
    container(row(segments))
        .padding(1)
        .style(styles::chip)
        .into()
}

fn action<'a>(name: &'a str, input: Input, is_strong: bool) -> Element<'a, Input> {
    let color = if is_strong { signal() } else { MUTED };
    button(text(name).size(size::SMALL))
        .on_press(input)
        .padding([6, 14])
        .style(move |_, status| {
            let is_hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: is_hovered.then_some(color.into()),
                text_color: if is_hovered { PANEL } else { color },
                border: iced::Border {
                    color: faded(color, 0.6),
                    width: 1.0,
                    radius: crate::theme::ROUND.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

fn keep(page: &Page) -> Element<'_, Input> {
    let Some(name) = &page.typing else {
        return action("Keep as a setup", Input::Keep, true);
    };
    row![
        text_input("A name, such as Work", name)
            .id(NAME)
            .on_input(Input::Type)
            .width(240)
            .size(size::BODY)
            .padding([5, 10])
            .style(styles::field),
        action("Keep", Input::Keep, true),
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}

/// The wallpapers around the one that is taken.
fn wallpapers(page: &Page, at: usize, now: usize, height: f32) -> Element<'_, Input> {
    let count = page.facts.wallpapers.len() + 1;
    // One that is not in the list, such as from a setup, is before the first.
    let first = if now >= count { 0 } else { now };
    let first = first
        .saturating_sub(WALLPAPERS / 2)
        .min(count.saturating_sub(WALLPAPERS));
    let tall = (height - 12.0).min(46.0);
    let shown = (first..count).take(WALLPAPERS).map(|choice| {
        let inside: Element<_> =
            match choice.checked_sub(1) {
                None => container(text("As it is").size(11.0).color(if now == 0 {
                    PANEL
                } else {
                    MUTED
                }))
                .center(Fill)
                .into(),
                Some(one) => match picture(page, &page.facts.wallpapers[one]) {
                    Some(picture) => image(picture.clone())
                        .content_fit(ContentFit::Cover)
                        .width(Fill)
                        .height(Fill)
                        .into(),
                    None => space().into(),
                },
            };
        button(inside)
            .on_press(Input::Choose(at, choice))
            .padding(if choice == now { 3 } else { 1 })
            .width(tall * 1.6)
            .height(tall)
            .style(styles::swatch(
                if choice == now { signal() } else { PANEL },
                false,
            ))
            .into()
    });
    row![
        row(shown).spacing(6),
        text(format!("{}/{}", (now + 1).min(count), count))
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(12)
    .align_y(Center)
    .into()
}

fn picture<'a>(page: &'a Page, path: &Path) -> Option<&'a image::Handle> {
    let mut pictures = page.pictures.iter();
    pictures.find_map(|(one, picture)| (one == path).then_some(picture))
}

fn preview(page: &Page) -> Element<'_, Input> {
    let wallpaper = page.config().desktop.wallpaper.as_ref();
    let wallpaper = wallpaper.or(page.behind.as_ref());
    let wallpaper = wallpaper.and_then(|path| picture(page, path));
    let screen = responsive(move |space: Size| {
        let drawn = canvas(Preview {
            config: page.config(),
            is_on: page.facts.is_on,
        });
        let drawn = drawn.width(Fill).height(Fill);
        let screen = stack![wallpaper_frame(wallpaper), drawn];
        container(screen)
            .width(space.width)
            .height((space.width * 0.625).min(space.height))
            .style(styles::screen)
            .into()
    });
    let about = if page.facts.is_on {
        "Seized Desktop's bar is on, and COSMIC's own panel and dock are away. If ours ever stops twice in a row, COSMIC's come back by themselves."
    } else {
        "Seized Desktop's bar is off, so COSMIC's own panel and dock are there. Choose a side for it under Bar to turn it on."
    };
    column![
        row![
            text("Preview").size(size::SMALL).font(BOLD),
            space::horizontal(),
            text("as you change it").size(size::SMALL).color(MUTED),
        ],
        container(screen).height(Fill),
        text(about).size(size::SMALL).color(MUTED),
    ]
    .spacing(14)
    .into()
}

fn wallpaper_frame<'a>(picture: Option<&image::Handle>) -> Element<'a, Input> {
    match picture {
        Some(picture) => image(picture.clone())
            .content_fit(ContentFit::Cover)
            .width(Fill)
            .height(Fill)
            .into(),
        None => space().width(Fill).height(Fill).into(),
    }
}

fn words(row: &Row) -> (String, &'static str) {
    let (name, about) = match row {
        Row::Wallpaper => ("Wallpaper", "←→ goes through your pictures"),
        Row::Rotate => (
            "Change it by itself",
            "Through the pictures in the same folder",
        ),
        Row::Theme => ("Theme", "Of COSMIC and its programs"),
        Row::Accent => ("Accent", "What is selected or live"),
        Row::CosmicAccent => ("Accent in COSMIC too", "For the theme that is in use"),
        Row::Tiles => ("Windows", "On every workspace"),
        Row::SuperKey => ("Super opens the home", "While our bar is on"),
        Row::Lock => ("Our lock screen", "When you lock the screen yourself"),
        Row::Motion => ("Movement", "Off shows everything at once"),
        Row::Density => ("Density", "How much room the home takes"),
        Row::Edge => ("Bar", "Instead of COSMIC's panel and dock"),
        Row::Hides => ("Hide it", "Until the pointer reaches the edge"),
        Row::Size => ("Size", "How thick it is"),
        Row::Screens => ("Screens", "Which ones have the bar"),
        Row::Titles => ("Names of windows", "Or only their icons"),
        Row::Seconds => ("Seconds", "In the clock"),
        Row::Part(part) => (part.name(), about_part(*part)),
        Row::Widget(kind) => (kind.name(), about_widget(*kind)),
        Row::Keep => ("What you have now", "Bar, home, look and widgets together"),
        Row::Setup(name) => return (name.clone(), ""),
        Row::PutBack => (
            "COSMIC as it was",
            "Theme, accent, wallpaper, tiling and lock",
        ),
    };
    (name.to_owned(), about)
}

fn about_part(part: Part) -> &'static str {
    match part {
        Part::Home => "Opens every tool and program",
        Part::Workspaces => "Click one to go there",
        Part::Pinned => "Right-click a window on the bar to pin it",
        Part::Windows => "Click to open, middle-click to close",
        Part::Clock => "Opens the calendar",
        Part::Timers => "Those that are running",
        Part::Load => "Opens the system monitor",
        Part::Tray => "Programs that stay in the background",
        Part::Sound => "Scroll to change it",
        Part::Network => "Wi-Fi and cable",
        Part::Battery => "Only on a laptop",
        Part::Notices => "What you missed",
    }
}

fn about_widget(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Clock => "Large, with the date",
        WidgetKind::Timers => "How long is left",
        WidgetKind::Load => "How busy the computer is",
        WidgetKind::Notes => "The last ones you wrote",
    }
}

fn footer(page: &Page) -> Element<'_, Input> {
    let hints = if page.typing.is_some() {
        row![hint("Enter", "keep"), hint("Esc", "cancel")]
    } else {
        let special = match page.tab {
            Tab::Parts => Some(hint("Shift+↑↓", "move along the bar")),
            Tab::Setups => Some(hint("Delete", "delete a setup")),
            _ => None,
        };
        row![
            hint("↑↓", "choose"),
            hint("←→", "change"),
            hint("Tab", "next page"),
        ]
        .push(special)
        .push(page.can_undo().then(|| hint("Ctrl+Z", "undo")))
        .push(space::horizontal())
        .push(hint("Esc", "close"))
    };
    container(hints.spacing(22).align_y(Center))
        .padding([14, 28])
        .into()
}
