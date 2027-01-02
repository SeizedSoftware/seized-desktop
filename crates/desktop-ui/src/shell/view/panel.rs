//! What opens from the bar: the calendar, the controls, the notices and the
//! menus of windows and tray icons.

use std::time::SystemTime;

use desktop_core::{
    ToolId,
    desk::{Leave, Network, TrayEntry, Volume, WindowAction},
    shell::{Edge, Part},
    timer::countdown,
};
use iced::{
    Alignment::{self, Center},
    Background, Element,
    Length::{Fill, Fixed, Shrink},
    Theme,
    widget::{
        button, column, container, mouse_area, responsive, row, scrollable, slider, space, text,
        text::Wrapping, text_input,
    },
};

use super::{cut, glyph_button, heading, plate, quiet, slider_style, toasts::notice};
use crate::{
    menu::Picked,
    shell::{
        icons::{self, Glyph, glyph},
        state::{Input, Panel, Shell, ago, month},
    },
    theme::{BOLD, FONT, INK, MUTED, PANEL, PENDING, signal, size, styles},
    widgets::{panel::rule, solid::solid},
};

/// The field for a password, to give it focus.
pub const PASSWORD: &str = "password";
/// Between a panel and the edges around it.
const AIR: f32 = 8.0;
const WEEK: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

/// The whole surface: the panel near where it was asked for, and nothing
/// beside it, where a click closes it.
pub fn panel(shell: &Shell) -> Element<'_, Input> {
    let Some((panel, _)) = &shell.panel else {
        return space().into();
    };
    let width: f32 = match panel {
        Panel::Calendar => 340.0,
        Panel::Controls => 400.0,
        Panel::Notices => 460.0,
        Panel::Tray(_) | Panel::Window(_) | Panel::Pinned(_) => 280.0,
    };
    let edge = shell.edge();
    responsive(move |room| {
        let content = match panel {
            Panel::Calendar => calendar(shell),
            Panel::Controls => controls(shell),
            Panel::Notices => notices(shell, room.height - 2.0 * AIR),
            Panel::Tray(id) => tray(shell, id),
            Panel::Window(id) => window(shell, *id),
            Panel::Pinned(id) => pinned(id),
        };
        let content = container(solid(container(content).style(plate).width(Fixed(width))));
        let along = shell.panel_at;
        let positioned: Element<_> = if edge.is_upright() {
            let x = if edge == Edge::Left {
                Alignment::Start
            } else {
                Alignment::End
            };
            // In the half of the screen it was asked for.
            let y = if along < room.height / 2.0 {
                Alignment::Start
            } else {
                Alignment::End
            };
            content
                .align_x(x)
                .align_y(y)
                .width(Fill)
                .height(Fill)
                .padding(AIR)
                .into()
        } else {
            let most = (room.width - width - AIR).max(AIR);
            let left = (along - width / 2.0).clamp(AIR, most);
            content
                .align_y(if edge == Edge::Top {
                    Alignment::Start
                } else {
                    Alignment::End
                })
                .width(Fill)
                .height(Fill)
                .padding(iced::Padding {
                    top: AIR,
                    right: 0.0,
                    bottom: AIR,
                    left,
                })
                .into()
        };
        mouse_area(positioned)
            .on_press(Input::ClosePanel)
            .on_right_press(Input::ClosePanel)
            .into()
    })
    .into()
}

fn calendar(shell: &Shell) -> Element<'_, Input> {
    let clock = &shell.clock;
    if clock.month == 0 {
        // The time has not come in yet.
        return space().into();
    }
    let (year, shown, starts, days) = month(clock.year, clock.month, shell.month);
    let today = (shell.month == 0).then_some(clock.day);
    let cell = |words: String, color, font, is_today: bool| {
        let day = text(words).size(size::SMALL).color(color).font(font);
        container(day)
            .center_x(Fill)
            .center_y(32)
            .style(move |_: &Theme| {
                if is_today {
                    container::background(signal())
                } else {
                    container::Style::default()
                }
            })
            .into()
    };
    let names = WEEK.map(|day| cell(day.to_owned(), MUTED, FONT, false));
    let mut weeks = column![row(names)].spacing(2);
    let weeks_needed = (starts + days).div_ceil(7);
    for week in 0..weeks_needed {
        let cells = (0..7).map(|weekday| {
            let day = (week * 7 + weekday + 1).checked_sub(starts);
            let day = day.filter(|day| (1..=days).contains(day));
            let is_today = day.is_some() && day == today;
            let (color, font) = match (is_today, weekday) {
                (true, _) => (PANEL, BOLD),
                (_, 5 | 6) => (MUTED, FONT),
                _ => (INK, FONT),
            };
            cell(
                day.map_or_else(String::new, |day| day.to_string()),
                color,
                font,
                is_today,
            )
        });
        weeks = weeks.push(row(cells));
    }
    let title = button(
        text(format!("{} {year}", MONTHS[shown as usize - 1]))
            .font(BOLD)
            .size(size::BODY),
    )
    .on_press(Input::Month(0))
    .padding([6, 8])
    .style(quiet(false));
    let mut content = column![
        column![
            text(format!("{}:{}", clock.hour, clock.minute))
                .font(BOLD)
                .size(44)
                .line_height(1.1),
            text(clock.long_date.clone()).size(size::SMALL).color(MUTED),
        ]
        .padding([0, 8]),
        rule(),
        row![
            title,
            space::horizontal(),
            glyph_button(Glyph::Back, Input::Month(-1), false),
            glyph_button(Glyph::Forward, Input::Month(1), false),
        ]
        .align_y(Center),
        weeks,
    ]
    .spacing(10);
    content = content.push(rule());
    let now = SystemTime::now();
    for timer in shell.timers.iter().take(5) {
        let left = countdown(timer.due.duration_since(now).unwrap_or_default());
        let name = if timer.text.is_empty() {
            "Timer"
        } else {
            &timer.text
        };
        content = content.push(
            row![
                text(left)
                    .font(BOLD)
                    .size(size::BODY)
                    .color(signal())
                    .width(80),
                text(cut(name, 20)).size(size::SMALL),
                space::horizontal(),
                glyph_button(Glyph::Close, Input::StopTimer(timer.id.clone()), false),
            ]
            .align_y(Center)
            .padding([0, 8]),
        );
    }
    content = content.push(wide(
        "Set a timer",
        Input::Start(Picked::Tool(ToolId::Timer)),
    ));
    content.padding(14).into()
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A button over the whole width.
fn wide<'a>(words: &'a str, message: Input) -> Element<'a, Input> {
    button(text(words).size(size::SMALL).center().width(Fill))
        .on_press(message)
        .padding([9, 12])
        .width(Fill)
        .style(styles::key)
        .into()
}

fn controls(shell: &Shell) -> Element<'_, Input> {
    let vitals = &shell.vitals;
    let mut content = column![].spacing(12);
    if let Some(problem) = &shell.problem {
        content = content.push(text(problem).size(size::SMALL).color(PENDING));
    }
    let tint = |volume: Volume| if volume.is_muted { MUTED } else { INK };
    content = content.extend(
        [
            vitals.speaker.map(|one| {
                let picture = icons::speaker(one, 18.0, tint(one));
                level(picture, Some(Input::MuteSpeaker), one.level, Input::Speaker)
            }),
            vitals.microphone.map(|one| {
                let picture = glyph(Glyph::Microphone, 18.0, tint(one));
                level(
                    picture,
                    Some(Input::MuteMicrophone),
                    one.level,
                    Input::Microphone,
                )
            }),
            vitals.brightness.map(|one| {
                let picture = glyph(Glyph::Sun, 18.0, INK);
                level(picture, None, one, Input::Brightness)
            }),
        ]
        .into_iter()
        .flatten(),
    );
    if let Some(battery) = vitals.battery {
        let left = battery.left.map(|left| {
            let minutes = left.as_secs() / 60;
            let until = if battery.is_charging {
                "until full"
            } else {
                "left"
            };
            format!("{}:{:02} {until}", minutes / 60, minutes % 60)
        });
        content = content.push(
            row![
                container(icons::battery(battery, 20.0, INK)).center(34),
                text(format!("{:.0}%", battery.level * 100.0)).size(size::BODY),
                space::horizontal(),
                left.map(|left| text(left).size(size::SMALL).color(MUTED)),
            ]
            .spacing(10)
            .align_y(Center),
        );
    }
    content = content.push(rule());
    content = content.push(network(shell));
    content = content.push(rule());
    let tool = |words, tool| wide(words, Input::Start(Picked::Tool(tool)));
    content = content.push(
        row![
            tool("Your desktop", ToolId::Settings),
            tool("Settings", ToolId::Settings)
        ]
        .spacing(8),
    );
    content = content.push(leave(shell));
    content.padding(16).into()
}

/// A slider behind its picture. A click on the picture mutes.
fn level(
    picture: Element<'_, Input>,
    mute: Option<Input>,
    now: f32,
    set: fn(f32) -> Input,
) -> Element<'_, Input> {
    let picture = button(container(picture).center(Fill))
        .on_press_maybe(mute)
        .padding(0)
        .width(34)
        .height(34)
        .style(quiet(false));
    row![
        picture,
        slider(0.0..=1.0, now.clamp(0.0, 1.0), set)
            .step(0.01_f32)
            .height(22)
            .style(slider_style),
        text(format!("{:.0}", now * 100.0))
            .size(size::SMALL)
            .width(32)
            .align_x(Alignment::End),
    ]
    .spacing(10)
    .align_y(Center)
    .into()
}

fn network(shell: &Shell) -> Element<'_, Input> {
    let now = match &shell.vitals.network {
        Network::Offline => "Not connected".to_owned(),
        Network::Wired => "Wired".to_owned(),
        Network::Wireless { name, .. } => cut(name, 26),
    };
    let toggle = shell.wireless.map(|on| {
        button(text(if on { "Wi-Fi on" } else { "Wi-Fi off" }).size(size::SMALL))
            .on_press(Input::Wireless)
            .padding([6, 12])
            .style(styles::tool(on))
    });
    let mut content = column![
        row![
            container(icons::network(&shell.vitals.network, 18.0, INK)).center(34),
            text(now).size(size::BODY),
            space::horizontal(),
            toggle,
        ]
        .spacing(10)
        .align_y(Center)
    ]
    .spacing(8);
    if let Some((name, password)) = &shell.joining {
        let field = text_input("Password", password)
            .id(PASSWORD)
            .secure(true)
            .on_input(Input::Password)
            .on_submit(Input::Join)
            .size(size::BODY)
            .padding([8, 10])
            .style(styles::field);
        let join = button(text("Join").font(BOLD).size(size::SMALL))
            .on_press(Input::Join)
            .padding([10, 16])
            .style(styles::run_button);
        content = content.push(text(format!("Password of {}", cut(name, 26))).size(size::SMALL));
        content = content.push(row![field, join].spacing(8).align_y(Center));
        return content.into();
    }
    if shell.wireless == Some(true) {
        let rows = shell.networks.iter().map(|one| {
            let color = if one.is_connected { signal() } else { INK };
            button(
                row![
                    icons::strength(one.strength, 16.0, color),
                    text(cut(&one.name, 30)).size(size::SMALL).color(color),
                    space::horizontal(),
                    (!one.is_open).then(|| glyph(Glyph::Lock, 13.0, MUTED)),
                ]
                .spacing(12)
                .align_y(Center),
            )
            .on_press(Input::Network(one.name.clone()))
            .padding([7, 9])
            .width(Fill)
            .style(quiet(false))
            .into()
        });
        let list = scrollable(column(rows));
        // Room for about five, and the rest by scrolling.
        let height = (shell.networks.len() as f32 * 33.0).min(170.0);
        content = content.push(container(list).height(Fixed(height)));
    }
    content.into()
}

fn leave(shell: &Shell) -> Element<'_, Input> {
    let buttons = Leave::ALL.map(|how| {
        let which = match how {
            Leave::Lock => Glyph::Lock,
            Leave::Suspend => Glyph::Moon,
            Leave::LogOut => Glyph::LogOut,
            Leave::Restart => Glyph::Restart,
            Leave::PowerOff => Glyph::Power,
        };
        let is_sure = shell.sure == Some(how);
        let (color, words) = if is_sure {
            (PANEL, "Sure?")
        } else {
            (INK, how.name())
        };
        button(
            column![
                glyph(which, 18.0, color),
                text(words)
                    .size(11)
                    .color(if is_sure { PANEL } else { MUTED })
                    .wrapping(Wrapping::None),
            ]
            .spacing(6)
            .width(Fill)
            .align_x(Center),
        )
        .on_press(Input::Leave(how))
        .padding([10, 2])
        .width(Fill)
        .style(move |theme, status| {
            let style = quiet(true)(theme, status);
            button::Style {
                background: if is_sure {
                    Some(Background::Color(signal()))
                } else {
                    style.background
                },
                ..style
            }
        })
        .into()
    });
    row(buttons).spacing(6).into()
}

fn notices(shell: &Shell, most: f32) -> Element<'_, Input> {
    let quiet_words = if shell.config.notices.quiet {
        "Quiet"
    } else {
        "All shown"
    };
    let count = shell.notices().len();
    let top = row![
        text("Notifications").font(BOLD).size(size::ITEM),
        space::horizontal(),
        button(text(quiet_words).size(size::SMALL))
            .on_press(Input::Quiet)
            .padding([6, 12])
            .style(styles::tool(shell.config.notices.quiet)),
        (count > 0).then(|| {
            button(text("Clear").size(size::SMALL))
                .on_press(Input::DismissAll)
                .padding([6, 12])
                .style(styles::key)
        }),
    ]
    .spacing(8)
    .align_y(Center);
    if count == 0 {
        let empty = text("Nothing new").size(size::SMALL).color(MUTED);
        let content = column![top, rule(), container(empty).center_x(Fill).padding(28)];
        return content.spacing(12).padding(16).into();
    }
    const ROW: f32 = 118.0;
    let now = SystemTime::now();
    let rows = shell.notices().iter().map(|kept| {
        column![
            text(ago(kept.notice.came, now)).size(11).color(MUTED),
            container(notice(kept, 42)).height(Fixed(ROW - 28.0)),
        ]
        .spacing(3)
        .height(ROW)
        .into()
    });
    let height = (count as f32 * ROW).min(most - 90.0);
    column![
        top,
        rule(),
        container(scrollable(column(rows)).width(Fill)).height(Fixed(height)),
    ]
    .spacing(12)
    .padding(16)
    .into()
}

fn line<'a>(
    which: Option<Glyph>,
    words: impl Into<String>,
    message: Option<Input>,
) -> Element<'a, Input> {
    let color = if message.is_some() { INK } else { MUTED };
    button(
        row![
            container(which.map(|which| glyph(which, 15.0, color))).center_x(20),
            text(words.into())
                .size(size::SMALL)
                .color(color)
                .wrapping(Wrapping::None),
        ]
        .spacing(10)
        .align_y(Center),
    )
    .on_press_maybe(message)
    .padding([8, 12])
    .width(Fill)
    .style(quiet(false))
    .into()
}

fn tray<'a>(shell: &'a Shell, id: &'a str) -> Element<'a, Input> {
    let item = shell.tray.iter().find(|(item, _)| item.id == id);
    let title = item.map_or("", |(item, _)| item.title.as_str());
    let mut content = column![container(heading(cut(title, 30))).padding([8, 12])];
    if shell.tray_menu.is_empty() {
        content = content.push(line(None, "No menu", None));
    }
    content = content.extend(shell.tray_menu.iter().map(|entry| tray_line(id, entry)));
    scrollable(content.padding(6)).height(Shrink).into()
}

fn tray_line<'a>(id: &str, entry: &TrayEntry) -> Element<'a, Input> {
    if entry.label.is_empty() {
        return container(rule()).padding([5, 12]).into();
    }
    let mark = match entry.is_checked {
        Some(true) => "✓ ",
        Some(false) => "  ",
        None => "",
    };
    let deep = "  ".repeat(entry.depth.into());
    let words = format!("{deep}{mark}{}", cut(&entry.label, 32));
    let choose = Input::TrayChoose(id.to_owned(), entry.id);
    line(None, words, entry.is_enabled.then_some(choose))
}

fn window(shell: &Shell, id: u64) -> Element<'_, Input> {
    let Some(window) = shell.window(id) else {
        return space().into();
    };
    let act = |action| Some(Input::WindowDo(id, action));
    let program = shell.program(&window.app);
    let is_pinned = program.is_some_and(|one| shell.config.bar.pinned.contains(&one.id));
    let minimize = if window.is_minimized {
        ("Show", WindowAction::Activate)
    } else {
        ("Minimise", WindowAction::Minimize)
    };
    let maximize = if window.is_maximized {
        "Restore size"
    } else {
        "Maximise"
    };
    let mut content = column![
        container(heading(cut(&window.title, 30))).padding([8, 12]),
        line(Some(Glyph::Minimize), minimize.0, act(minimize.1)),
        line(
            Some(Glyph::Maximize),
            maximize,
            act(WindowAction::Maximize(!window.is_maximized))
        ),
    ];
    if program.is_some() && shell.config.bar.place(Part::Pinned).is_some() {
        let words = if is_pinned {
            "Unpin from the bar"
        } else {
            "Pin to the bar"
        };
        content = content.push(line(Some(Glyph::Pin), words, Some(Input::PinWindow(id))));
    }
    let monitor = window.monitors.first().map_or("", String::as_str);
    let others = shell.desk.workspaces_on(monitor);
    let others = others.filter(|one| !window.workspaces.contains(&one.id));
    content = content.extend(others.take(8).map(|one| {
        let words = format!("Move to workspace {}", cut(&one.name, 12));
        line(Some(Glyph::Move), words, act(WindowAction::Move(one.id)))
    }));
    content = content.push(container(rule()).padding([5, 12]));
    content = content.push(line(Some(Glyph::Close), "Close", act(WindowAction::Close)));
    content.padding(6).into()
}

fn pinned(id: &str) -> Element<'_, Input> {
    column![
        line(None, "Open", Some(Input::Pinned(id.to_owned()))),
        line(
            Some(Glyph::Pin),
            "Unpin from the bar",
            Some(Input::Unpin(id.to_owned()))
        ),
    ]
    .padding(6)
    .into()
}
