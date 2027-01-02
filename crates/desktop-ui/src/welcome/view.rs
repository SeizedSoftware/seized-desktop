//! Draws the welcome screen.

use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, FillPortion},
    widget::{button, column, container, row, scrollable, space, text},
};

use super::state::{Check, Choice, Input, Welcome};
use crate::{
    theme::{BOLD, INK, MUTED, PENDING, faded, signal, size, styles},
    widgets::panel::{framed, header, hint, rule, vertical_rule},
};

pub fn view(welcome: &Welcome) -> Element<'_, Input> {
    let total = welcome.checks.len();
    let intro = column![
        text("Welcome").font(BOLD).size(size::SMALL).color(signal()),
        text("Your toolbox is ready.").font(BOLD).size(40),
        text(
            "Seized Desktop replaces the small programs you reach for every day: screenshots, recording, \
             notes, colours, text from pictures and more. Everything runs on this computer."
        )
        .color(MUTED)
        .line_height(1.5),
        text(format!("{} of {total} parts are here.", welcome.ready())).size(size::ITEM),
    ]
    .spacing(16);

    let hotkey: Element<_> = match (&welcome.hotkey, welcome.can_bind) {
        (Some(hotkey), _) => column![
            text("Open Seized Desktop with")
                .font(BOLD)
                .size(size::SMALL)
                .color(MUTED),
            text(hotkey.clone()).font(BOLD).size(28),
        ]
        .spacing(8)
        .into(),
        (None, true) => column![
            text("Open Seized Desktop with one key")
                .font(BOLD)
                .size(size::SMALL)
                .color(MUTED),
            text("Super+D sits under your left hand.").color(MUTED),
            action("Use Super+D", Choice::Hotkey),
        ]
        .spacing(12)
        .into(),
        (None, false) => column![
            text("Open Seized Desktop with one key")
                .font(BOLD)
                .size(size::SMALL)
                .color(MUTED),
            text(
                "Your desktop sets its own shortcuts. Bind the command `seized-desktop` to Super+D in \
                 its keyboard settings."
            )
            .color(MUTED)
            .line_height(1.5),
        ]
        .spacing(12)
        .into(),
    };

    let mut buttons = row![action("Open the menu", Choice::OpenMenu)].spacing(12);
    if let Some(all) = welcome.install_all() {
        buttons = buttons.push(
            button(text("Copy the install command").size(size::SMALL))
                .on_press(Input::Pick(Choice::Copy(all)))
                .padding([12, 16])
                .style(styles::key),
        );
    }
    let left = column![intro, space::vertical(), hotkey, space::vertical(), buttons]
        .padding(40)
        .width(FillPortion(4))
        .height(Fill);

    let list = welcome
        .checks
        .iter()
        .fold(column![].spacing(10), |list, check| {
            list.push(row_of(welcome, check))
        });
    let right = column![
        text("What this computer has")
            .font(BOLD)
            .size(size::SMALL)
            .color(MUTED),
        scrollable(list).height(Fill),
    ]
    .spacing(18)
    .padding(40)
    .width(FillPortion(6));

    let mut footer = row![hint("Enter", "open the menu")].spacing(22);
    if welcome.offers_hotkey() {
        footer = footer.push(hint("D", "use Super+D"));
    }
    if welcome.install_all().is_some() {
        footer = footer.push(hint("C", "copy the install command"));
    }
    let footer = footer
        .push(hint("Esc", "close"))
        .push(space::horizontal())
        .push(
            text("`seized-desktop welcome` shows this again")
                .size(size::SMALL)
                .color(MUTED),
        )
        .align_y(Center)
        .height(46)
        .padding([0, 28]);

    framed(
        column![
            header(),
            row![left, vertical_rule(), right].height(Fill),
            rule(),
            footer
        ],
        Input::Pick(Choice::Close),
    )
}

fn action(label: &str, choice: Choice) -> Element<'_, Input> {
    button(text(label).font(BOLD).center().width(Fill))
        .on_press(Input::Pick(choice))
        .padding([12, 18])
        .width(220)
        .style(styles::run_button)
        .into()
}

fn row_of<'a>(welcome: &Welcome, check: &'a Check) -> Element<'a, Input> {
    let (mark, color) = if check.present {
        ("✓", INK)
    } else {
        ("○", PENDING)
    };
    let mut words = column![
        row![
            text(&check.name).font(BOLD).size(size::ITEM),
            space::horizontal(),
            text(&check.found)
                .size(size::SMALL)
                .color(if check.present { MUTED } else { PENDING }),
        ]
        .align_y(Center)
    ]
    .spacing(6);
    if !check.present {
        words = words.push(text(&check.adds).size(size::SMALL).color(MUTED));
        let packages: Vec<_> = check.packages.iter().collect();
        if let Some(install) = welcome.install(&packages) {
            words = words.push(text(install).size(size::SMALL).color(faded(INK, 0.6)));
        }
    }
    container(
        row![
            text(mark)
                .font(BOLD)
                .size(size::ITEM)
                .color(color)
                .width(28),
            words
        ]
        .align_y(Center)
        .spacing(8),
    )
    .padding([14, 18])
    .width(Fill)
    .style(styles::card(!check.present))
    .into()
}
