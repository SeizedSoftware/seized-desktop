//! The bar along an edge of a screen.

use desktop_core::{
    desk::{Window, Workspace},
    shell::{Density, Part, Place},
    timer::countdown,
};
use iced::{
    Alignment::Center,
    Background, Element, Font,
    Length::{Fill, Fixed, Shrink},
    Padding, Theme, mouse,
    widget::{
        button, column, container, mouse_area, progress_bar, row, space, stack, text,
        text::Wrapping,
    },
};

use super::{bar_style, cut, quiet};
use crate::{
    menu::Picked,
    shell::{
        icons::{self, Glyph, Picture, glyph},
        state::{Input, Panel, Shell},
    },
    theme::{BOLD, FONT, INK, MUTED, PANEL, PENDING, faded, signal, size},
};

/// What everything on one bar needs to know.
struct Bar<'a> {
    shell: &'a Shell,
    monitor: &'a str,
    /// On the left or the right edge: everything stands under each other.
    upright: bool,
    thickness: f32,
    icon: f32,
    /// Beside the content of a button.
    air: f32,
}

pub fn bar<'a>(shell: &'a Shell, monitor: &'a str) -> Element<'a, Input> {
    let thickness = shell.config.bar.thickness() as f32;
    let bar = Bar {
        shell,
        monitor,
        upright: shell.edge().is_upright(),
        thickness,
        icon: (thickness * 0.5).clamp(16.0, 32.0),
        air: match shell.config.look.density {
            Density::Roomy => 11.0,
            Density::Compact => 6.0,
        },
    };
    let [start, center, end] =
        [Place::Start, Place::Center, Place::End].map(|place| bar.stretch(place));
    // The middle is laid over the rest, so it stays in the middle.
    let sides: Element<_> = if bar.upright {
        column![start, space().height(Fill), end].into()
    } else {
        // The start gives way, so a long list of windows never covers the end.
        row![container(start).width(Fill).clip(true), end].into()
    };
    let content: Element<_> = if shell.config.bar.center.is_empty() {
        sides
    } else {
        stack![sides, container(center).center(Fill)].into()
    };
    let content = container(content)
        .width(Fill)
        .height(Fill)
        .padding(if bar.upright { [4, 0] } else { [0, 4] })
        .style(|_: &Theme| container::background(faded(PANEL, 0.96)));
    let line = || container(space()).style(|_: &Theme| container::background(faded(INK, 0.16)));
    use desktop_core::shell::Edge;
    let content: Element<_> = match shell.edge() {
        Edge::Top => column![content, line().width(Fill).height(1)].into(),
        Edge::Bottom => column![line().width(Fill).height(1), content].into(),
        Edge::Left => row![content, line().width(1).height(Fill)].into(),
        Edge::Right => row![line().width(1).height(Fill), content].into(),
    };
    mouse_area(content)
        .on_move(move |at| Input::OnBar(monitor.to_owned(), at))
        .on_exit(Input::OffBar(monitor.to_owned()))
        .into()
}

impl<'a> Bar<'a> {
    fn stretch(&self, place: Place) -> Element<'a, Input> {
        let parts = self.shell.config.bar.parts(place).iter();
        let shown = parts.filter(|part| self.shell.shows(**part));
        self.line(shown.map(|part| self.part(*part)), 0.0)
    }

    /// Beside each other, or under each other on an upright bar.
    fn line(
        &self,
        parts: impl IntoIterator<Item = Element<'a, Input>>,
        gap: f32,
    ) -> Element<'a, Input> {
        if self.upright {
            column(parts)
                .spacing(gap)
                .width(Fill)
                .align_x(Center)
                .into()
        } else {
            row(parts).spacing(gap).height(Fill).align_y(Center).into()
        }
    }

    fn part(&self, part: Part) -> Element<'a, Input> {
        let vitals = &self.shell.vitals;
        match part {
            Part::Home => self.open_home(),
            Part::Workspaces => self.workspaces(),
            Part::Pinned => self.pinned(),
            Part::Windows => self.windows(),
            Part::Clock => self.clock(),
            Part::Timers => self.timers(),
            Part::Load => self.load(),
            Part::Tray => self.tray(),
            Part::Sound => {
                let volume = vitals.speaker.unwrap_or_default();
                let color = if volume.is_muted { MUTED } else { INK };
                let step = move |by: f32| Input::Speaker((volume.level + by).clamp(0.0, 1.0));
                let button = self.button(
                    icons::speaker(volume, 18.0, color),
                    self.opens(&Panel::Controls),
                    false,
                );
                mouse_area(button)
                    .on_right_press(Input::MuteSpeaker)
                    .on_scroll(move |delta| step(if up(delta) { 0.05 } else { -0.05 }))
                    .into()
            }
            Part::Network => self.button(
                icons::network(&vitals.network, 18.0, INK),
                self.opens(&Panel::Controls),
                false,
            ),
            Part::Battery => self.battery(),
            Part::Notices => self.notices(),
        }
    }

    fn opens(&self, panel: &Panel) -> Input {
        Input::Open(panel.clone(), self.monitor.to_owned())
    }

    fn is_open(&self, panel: &Panel) -> bool {
        let open = self.shell.panel.as_ref();
        open.is_some_and(|(open, monitor)| open == panel && monitor == self.monitor)
    }

    fn button(
        &self,
        content: impl Into<Element<'a, Input>>,
        message: Input,
        lit: bool,
    ) -> Element<'a, Input> {
        let (width, height, padding) = if self.upright {
            (Fill, Fixed(self.thickness - 6.0), [0.0, 0.0])
        } else {
            (Shrink, Fill, [0.0, self.air])
        };
        let content = container(content);
        let content = if self.upright {
            content.center(Fill)
        } else {
            content.center_y(Fill)
        };
        button(content)
            .on_press(message)
            .padding(padding)
            .width(width)
            .height(height)
            .style(quiet(lit))
            .into()
    }

    fn open_home(&self) -> Element<'a, Input> {
        let mark = glyph(Glyph::Home, self.icon * 0.9, signal());
        self.button(mark, Input::OpenMenu, self.shell.is_menu_open())
    }

    fn workspaces(&self) -> Element<'a, Input> {
        let all = self.shell.desk.workspaces_on(self.monitor);
        let monitor = self.monitor.to_owned();
        let line = self.line(all.map(|one| self.workspace(one)), 2.0);
        let air = if self.upright { [6.0, 0.0] } else { [0.0, 6.0] };
        mouse_area(container(line).padding(air))
            .on_scroll(move |delta| {
                Input::NextWorkspace(monitor.clone(), if up(delta) { -1 } else { 1 })
            })
            .into()
    }

    fn workspace(&self, one: &'a Workspace) -> Element<'a, Input> {
        let color = match (one.is_active, one.is_urgent) {
            (true, _) => PANEL,
            (_, true) => signal(),
            _ => MUTED,
        };
        let active = one.is_active;
        let side = (self.thickness * 0.56).clamp(20.0, 30.0);
        let name = text(cut(&one.name, 8))
            .size(size::SMALL)
            .font(if active { BOLD } else { FONT })
            .color(color);
        button(container(name).center_y(Fill).padding([0.0, side * 0.34]))
            .on_press(Input::Workspace(one.id))
            .padding(0)
            .height(side)
            .style(move |theme, status| {
                let style = quiet(false)(theme, status);
                button::Style {
                    background: if active {
                        Some(Background::Color(signal()))
                    } else {
                        style.background
                    },
                    ..style
                }
            })
            .into()
    }

    fn pinned(&self) -> Element<'a, Input> {
        let pinned = self.shell.config.bar.pinned.iter().filter_map(|id| {
            let picture: Element<_> = match id.strip_prefix("tool:") {
                Some(slug) => {
                    let mut tools = desktop_core::tools::ALL.iter();
                    let tool = tools.find(|tool| tool.slug() == slug)?;
                    Picture::Letter(tool.name.chars().take(1).collect()).view(self.icon)
                }
                None => {
                    // One that was removed from the computer has no picture.
                    self.shell.program_by_id(id)?;
                    self.shell.picture_of(id)?.view(self.icon)
                }
            };
            let button = self.button(picture, Input::Pinned(id.clone()), false);
            let menu = self.opens(&Panel::Pinned(id.clone()));
            Some(mouse_area(button).on_right_press(menu).into())
        });
        self.line(pinned, 0.0)
    }

    fn windows(&self) -> Element<'a, Input> {
        let windows: Vec<_> = self.shell.desk.windows_on(self.monitor).collect();
        let count = windows.len();
        let buttons = windows.into_iter().map(|one| self.window(one, count));
        self.line(buttons, 2.0)
    }

    fn window(&self, window: &'a Window, count: usize) -> Element<'a, Input> {
        let picture = self.shell.picture(window).view(self.icon);
        let titles = self.shell.config.bar.titles && !self.upright;
        let active = window.is_active && !window.is_minimized;
        // Shorter when there are many, and only icons when there are a lot.
        let letters = match count {
            0..=4 => 24,
            5..=7 => 14,
            8..=10 => 8,
            _ => 0,
        };
        let title = (titles && letters > 0).then(|| {
            text(cut(&window.title, letters))
                .size(size::SMALL)
                .wrapping(Wrapping::None)
                .color(if window.is_minimized { MUTED } else { INK })
        });
        let button = self.button(
            row![picture, title].spacing(9).align_y(Center),
            Input::Window(window.id),
            active,
        );
        let edge = if active {
            signal()
        } else if window.is_minimized {
            faded(INK, 0.0)
        } else {
            faded(INK, 0.3)
        };
        let mark = container(space()).style(move |_: &Theme| container::background(edge));
        let marked: Element<_> = if self.upright {
            stack![button, mark.width(2).height(Fixed(self.thickness - 6.0))].into()
        } else {
            // Shrinks to the button, as the first of a stack sets its size.
            stack![
                button,
                column![space().height(Fill), mark.width(Fill).height(2)]
            ]
            .into()
        };
        mouse_area(marked)
            .on_right_press(self.opens(&Panel::Window(window.id)))
            .on_middle_press(Input::WindowDo(
                window.id,
                desktop_core::desk::WindowAction::Close,
            ))
            .into()
    }

    fn clock(&self) -> Element<'a, Input> {
        let clock = &self.shell.clock;
        let small = |words: &str, font: Font| text(words.to_owned()).size(size::SMALL).font(font);
        let content: Element<_> = if self.upright {
            column![
                text(clock.hour.clone()).size(size::BODY).font(BOLD),
                text(clock.minute.clone()).size(size::BODY).font(BOLD),
            ]
            .align_x(Center)
            .into()
        } else {
            let mut time = format!("{}:{}", clock.hour, clock.minute);
            if self.shell.config.bar.seconds {
                time = format!("{time}:{}", clock.second);
            }
            row![
                small(&clock.date, FONT).color(MUTED),
                text(time).size(size::BODY).font(BOLD)
            ]
            .spacing(10)
            .align_y(Center)
            .into()
        };
        let panel = Panel::Calendar;
        self.button(content, self.opens(&panel), self.is_open(&panel))
    }

    fn timers(&self) -> Element<'a, Input> {
        let first = self.shell.timers.first();
        let left = first.map(|timer| {
            let left = timer.due.duration_since(std::time::SystemTime::now());
            countdown(left.unwrap_or_default())
        });
        let content = text(left.unwrap_or_default())
            .size(size::SMALL)
            .font(BOLD)
            .color(signal());
        self.button(content, self.opens(&Panel::Calendar), false)
    }

    fn load(&self) -> Element<'a, Input> {
        let vitals = &self.shell.vitals;
        let meter = |name: &'static str, part: f32| {
            let color = if part > 0.9 { signal() } else { INK };
            let level = progress_bar(0.0..=1.0, part)
                .length(28)
                .girth(4)
                .style(bar_style(color));
            // An upright bar has no room for words beside them.
            let name = (!self.upright).then(|| text(name).size(10).color(MUTED));
            row![].push(name).push(level).spacing(6).align_y(Center)
        };
        let content = column![
            meter("CPU", vitals.processor),
            meter("MEM", vitals.memory.part())
        ]
        .spacing(1);
        let monitor = Picked::Tool(desktop_core::ToolId::SystemMonitor);
        self.button(content, Input::Start(monitor), false)
    }

    fn tray(&self) -> Element<'a, Input> {
        let items = self.shell.tray.iter().map(|(item, picture)| {
            let icon = picture.view(18.0);
            let icon: Element<_> = if item.needs_attention {
                stack![icon, dot()].into()
            } else {
                icon
            };
            let panel = Panel::Tray(item.id.clone());
            let click = Input::TrayClick(item.id.clone(), self.monitor.to_owned());
            let button = self.button(icon, click, self.is_open(&panel));
            mouse_area(button)
                .on_right_press(self.opens(&panel))
                .on_middle_press(Input::TraySecond(item.id.clone()))
                .into()
        });
        self.line(items, 0.0)
    }

    fn battery(&self) -> Element<'a, Input> {
        let Some(battery) = self.shell.vitals.battery else {
            return space().into();
        };
        let is_low = battery.level < 0.15 && !battery.is_charging;
        let color = if is_low { PENDING } else { INK };
        let level = (!self.upright).then(|| {
            text(format!("{:.0}%", battery.level * 100.0))
                .size(size::SMALL)
                .color(color)
        });
        let content = row![icons::battery(battery, 20.0, color), level]
            .spacing(7)
            .align_y(Center);
        self.button(content, self.opens(&Panel::Controls), false)
    }

    fn notices(&self) -> Element<'a, Input> {
        let quiet = self.shell.config.notices.quiet;
        let which = if quiet { Glyph::BellOff } else { Glyph::Bell };
        let bell = glyph(which, 18.0, if quiet { MUTED } else { INK });
        let content: Element<_> = if self.shell.unread > 0 {
            stack![bell, dot()].into()
        } else {
            bell
        };
        let panel = Panel::Notices;
        let button = self.button(content, self.opens(&panel), self.is_open(&panel));
        mouse_area(button).on_right_press(Input::Quiet).into()
    }
}

/// In the top right corner of an icon.
fn dot<'a>() -> Element<'a, Input> {
    let dot = container(space())
        .width(7)
        .height(7)
        .style(|_: &Theme| container::background(signal()).border(iced::border::rounded(4)));
    container(dot).padding(Padding::ZERO.left(11)).into()
}

fn up(delta: mouse::ScrollDelta) -> bool {
    let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
    y > 0.0
}
