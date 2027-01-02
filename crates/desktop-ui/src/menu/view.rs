//! Draws the menu: the home in pages of covers, or what a search found, over
//! the colors of the selected one. At the bottom what that is, and the ways to
//! leave.

mod arrange;

use desktop_core::{Hotkey, Target, desk::Leave, search::Entry};
use iced::{
    Alignment::Center,
    Color, ContentFit, Element,
    Length::{Fill, Fixed},
    Padding, color,
    widget::{
        button, column, container, image, responsive, row, space, stack, text, text::Wrapping,
        text_input,
    },
};

use super::{
    state::{Input, Menu},
    wall::{EDGE, wall},
};
use crate::{
    icons::{Glyph, glyph},
    theme::{BOLD, FONT, faded, fit, signal, text_width},
    widgets::{panel::framed, recorder},
};

/// The search field's id, to give it focus.
pub const PROMPT: &str = "prompt";

const WHITE: Color = Color::WHITE;
/// Words on a white pill.
const DARK: Color = color!(0x15_15_18);
/// The height of the tabs, the search field and the buttons at the bottom.
const PILL: f32 = 52.0;
const TAB: f32 = 20.0;
const TAB_EDGE: f32 = 20.0;

pub fn view(menu: &Menu) -> Element<'_, Input> {
    // Everything grows with the screen, as on a television: a large one
    // without scaling gets larger words, not only more room.
    let panel = responsive(move |space| {
        let zoom = (space.height / 1000.0).min(space.width / 1600.0);
        if menu.is_arranging {
            let arrange = arrange::view(menu, zoom.clamp(0.9, 2.5));
            return stack![backdrop(menu), arrange].into();
        }
        stack![backdrop(menu), home(menu, zoom.clamp(0.7, 2.5))].into()
    });
    framed(panel, Input::Close)
}

/// The colors of the selected cover, over the whole screen.
fn backdrop(menu: &Menu) -> Element<'_, Input> {
    let wash = |subject, opacity: f32| {
        image(menu.covers.wash(subject))
            .width(Fill)
            .height(Fill)
            .content_fit(ContentFit::Fill)
            .opacity(opacity)
    };
    let now = menu.backdrop.as_ref();
    let before = menu.motion.before.as_ref().or(now);
    let layers = [
        before.map(|subject| wash(subject, 1.0)),
        now.map(|subject| wash(subject, menu.motion.wash.value.clamp(0.0, 1.0))),
    ];
    let layers = layers.into_iter().flatten().map(Element::from);
    stack(layers).width(Fill).height(Fill).into()
}

fn home(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    column![
        top(menu, zoom),
        if menu.results.is_empty() {
            nothing(zoom)
        } else {
            wall(menu, zoom)
        },
        footer(menu, zoom),
    ]
    .into()
}

fn nothing<'a>(zoom: f32) -> Element<'a, Input> {
    column![
        text("Nothing found")
            .font(BOLD)
            .size(34.0 * zoom)
            .color(WHITE),
        text("Try a tool, a program, “sleep”, or a sum like 18% of 250.")
            .size(20.0 * zoom)
            .color(faded(WHITE, 0.8)),
    ]
    .spacing(10.0 * zoom)
    .padding([20.0 * zoom, EDGE * zoom])
    .width(Fill)
    .height(Fill)
    .into()
}

fn top(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let is_browsing = menu.is_browsing();
    let wide = !is_browsing || menu.recording.is_some();
    // The field keeps its place in the row whatever is beside it, so it keeps
    // the focus.
    let apart = Padding::ZERO.right(30.0 * zoom);
    let tabs = if wide {
        container(space())
    } else {
        container(tabs(menu, zoom)).width(Fill).padding(apart)
    };
    let field: Element<_> = match &menu.recording {
        Some(recording) => recorder(recording),
        None => row![
            glyph(Glyph::Search, 21.0 * zoom, faded(WHITE, 0.85)),
            text_input("Just start typing", &menu.query)
                .id(PROMPT)
                .on_input(Input::Search)
                .on_submit(Input::StartSelected)
                .size(if wide { 26.0 } else { 18.0 } * zoom)
                .padding(0)
                .style(|_, _| text_input::Style {
                    background: Color::TRANSPARENT.into(),
                    border: iced::Border::default(),
                    icon: WHITE,
                    placeholder: faded(WHITE, 0.75),
                    value: WHITE,
                    selection: faded(signal(), 0.5),
                }),
        ]
        .spacing(13.0 * zoom)
        .align_y(Center)
        .into(),
    };
    let field = container(field)
        .center_y(Fill)
        .width(if wide { Fill } else { Fixed(222.0 * zoom) })
        .padding([0.0, 22.0 * zoom])
        .style(pill(faded(WHITE, 0.13), zoom));
    let clock = column![
        text(format!("{}:{}", menu.clock.hour, menu.clock.minute))
            .font(BOLD)
            .size(30.0 * zoom)
            .line_height(1.1)
            .color(WHITE),
        text(menu.clock.long_date.as_str())
            .size(16.0 * zoom)
            .line_height(1.2)
            .color(faded(WHITE, 0.8))
            .wrapping(Wrapping::None),
    ]
    .align_x(iced::Alignment::End)
    .padding(Padding::ZERO.left(30.0 * zoom));
    container(row![tabs, field, clock].align_y(Center).height(PILL * zoom))
        .padding(
            Padding::from([0.0, EDGE * zoom])
                .top(44.0 * zoom)
                .bottom(38.0 * zoom),
        )
        .into()
}

fn pill(color: Color, zoom: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::background(color).border(iced::border::rounded(PILL * zoom / 2.0))
}

/// The sections, with a pill that slides to the one in view.
fn tabs(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let size = TAB * zoom;
    let widths: Vec<f32> = menu
        .tabs
        .iter()
        .map(|tab| text_width(tab.name, size, FONT).ceil() + 2.0 * TAB_EDGE * zoom)
        .collect();
    let at = menu.motion.tab.value.max(0.0);
    let (left, width) = between(&widths, at);
    let names = menu.tabs.iter().zip(&widths).enumerate();
    let names = names.map(|(place, (tab, width))| {
        let near = 1.0 - (at - place as f32).abs().min(1.0);
        let name = text(tab.name)
            .size(size)
            .color(mix(faded(WHITE, 0.82), DARK, near))
            .wrapping(Wrapping::None);
        button(container(name).center(Fill))
            .on_press(Input::Open(tab.page))
            .padding(0)
            .width(Fixed(*width))
            .height(Fill)
            .style(button::text)
            .into()
    });
    let glider = row![
        space().width(Fixed(left)),
        container(space())
            .width(Fixed(width))
            .height(Fill)
            .style(pill(WHITE, zoom)),
    ]
    // The first layer decides how large all of them are.
    .width(Fixed(widths.iter().sum()));
    stack![glider, row(names)].height(Fill).into()
}

/// Where the pill starts and how wide it is, `at` a tab or between two.
fn between(widths: &[f32], at: f32) -> (f32, f32) {
    let last = widths.len().saturating_sub(1);
    let (from, part) = ((at as usize).min(last), at.fract());
    let to = (from + 1).min(last);
    let start = |tab: usize| widths[..tab].iter().sum::<f32>();
    let width = |tab: usize| widths.get(tab).copied().unwrap_or(0.0);
    let step = |a: f32, b: f32| a + (b - a) * part;
    (step(start(from), start(to)), step(width(from), width(to)))
}

/// From `from` to `to` by `amount`.
fn mix(from: Color, to: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let step = |a: f32, b: f32| a + (b - a) * amount;
    Color::from_rgba(
        step(from.r, to.r),
        step(from.g, to.g),
        step(from.b, to.b),
        step(from.a, to.a),
    )
}

pub fn leave_hint(how: Leave) -> &'static str {
    match how {
        Leave::Lock => "Asks for your password to go on",
        Leave::Suspend => "Keeps everything open and uses little power",
        Leave::LogOut => "Closes your programs and ends the session",
        Leave::Restart => "Closes your programs and starts again",
        Leave::PowerOff => "Closes your programs and turns the computer off",
    }
}

/// What is selected, in a sentence.
fn about(menu: &Menu) -> (String, String) {
    if let Some(how) = menu.sure {
        let question = format!("{}?", how.name());
        return (
            question,
            "This closes your programs. Press it again to go on.".to_owned(),
        );
    }
    if let Some(how) = menu.leaving.and_then(|at| Leave::ALL.get(at)) {
        return (how.name().to_owned(), leave_hint(*how).to_owned());
    }
    let (name, words) = match menu.current() {
        Some(Entry::Tool(tool)) => {
            // There is room for one sentence.
            let first = tool.summary.split_inclusive(". ").next();
            (tool.name, first.unwrap_or_default().trim_end())
        }
        Some(Entry::Window(window)) => (window.app.as_str(), window.title.as_str()),
        Some(Entry::App(app)) if app.comment.is_empty() => (app.name.as_str(), ""),
        Some(Entry::App(app)) => (app.name.as_str(), app.comment.as_str()),
        Some(Entry::Leave(how)) => (how.name(), leave_hint(*how)),
        Some(Entry::Answer(_)) => ("Answer", "It also knows units, such as 12 km in miles."),
        None => ("", ""),
    };
    (name.to_owned(), words.to_owned())
}

/// What is selected on the left, and the ways to leave on the right, where
/// other desktops have them too.
fn footer(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let size = 19.0 * zoom;
    let left = responsive(move |space| {
        let (name, words) = about(menu);
        let hotkey = match menu.current() {
            Some(Entry::Tool(tool)) if menu.leaving.is_none() && tool.is_ready() => {
                let target = Target::Tool(tool.id);
                Some(hotkey_button(menu.hotkey(target), target, zoom))
            }
            _ => None,
        };
        let gap = 14.0 * zoom;
        let chip = if hotkey.is_some() { 150.0 * zoom } else { 0.0 };
        let room = space.width - text_width(&name, size, BOLD) - 2.0 * gap - chip;
        let words = fit(&words, room.max(0.0), size, FONT);
        row![
            text(name)
                .font(BOLD)
                .size(size)
                .color(WHITE)
                .wrapping(Wrapping::None),
            text(words)
                .size(size)
                .color(faded(WHITE, 0.85))
                .wrapping(Wrapping::None),
            hotkey,
        ]
        .spacing(gap)
        .align_y(Center)
        .height(Fill)
        .into()
    });
    let leave = Leave::ALL.into_iter().enumerate().map(|(place, how)| {
        let is_lit = menu.leaving == Some(place) || menu.sure == Some(how);
        let words = if menu.sure == Some(how) {
            "Press again"
        } else {
            how.name()
        };
        bottom_button(how.into(), words, is_lit, Input::Leave(how), zoom)
    });
    let arrange = bottom_button(Glyph::Arrange, "Arrange", false, Input::Arrange, zoom);
    let line = row![left, arrange, row(leave)]
        .align_y(Center)
        .height(PILL * zoom);
    container(line)
        .padding(Padding {
            top: 24.0 * zoom,
            bottom: 38.0 * zoom,
            left: EDGE * zoom,
            // The words of the last button end where the tiles end.
            right: (EDGE - 17.0) * zoom,
        })
        .into()
}

fn bottom_button<'a>(
    which: Glyph,
    words: &'a str,
    is_lit: bool,
    message: Input,
    zoom: f32,
) -> Element<'a, Input> {
    let color = if is_lit { DARK } else { faded(WHITE, 0.92) };
    let content = row![
        glyph(which, 21.0 * zoom, color),
        text(words)
            .size(17.0 * zoom)
            .color(color)
            .wrapping(Wrapping::None),
    ]
    .spacing(10.0 * zoom)
    .align_y(Center)
    .height(Fill);
    button(content)
        .on_press(message)
        .padding([0.0, 17.0 * zoom])
        .height(Fill)
        .style(move |_, status| {
            let light = match status {
                _ if is_lit => 1.0,
                button::Status::Hovered | button::Status::Pressed => 0.16,
                _ => 0.0,
            };
            button::Style {
                background: Some(faded(WHITE, light).into()),
                border: iced::border::rounded(PILL * zoom / 2.0),
                ..button::Style::default()
            }
        })
        .into()
}

fn hotkey_button<'a>(hotkey: Option<&Hotkey>, target: Target, zoom: f32) -> Element<'a, Input> {
    let words = hotkey.map_or_else(|| "Set a hotkey".to_owned(), Hotkey::to_string);
    button(
        text(words)
            .size(15.0 * zoom)
            .color(faded(WHITE, 0.9))
            .wrapping(Wrapping::None),
    )
    .on_press(Input::Record(target))
    .padding([5.0 * zoom, 13.0 * zoom])
    .style(move |_, status| {
        let is_over = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(faded(WHITE, if is_over { 0.22 } else { 0.12 }).into()),
            border: iced::border::rounded(8.0 * zoom),
            ..button::Style::default()
        }
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::between;

    #[test]
    fn the_pill_slides_from_tab_to_tab() {
        let widths = [80.0, 120.0, 100.0];
        assert_eq!(between(&widths, 0.0), (0.0, 80.0));
        assert_eq!(between(&widths, 1.5), (140.0, 110.0));
        assert_eq!(between(&widths, 2.0), (200.0, 100.0));
        assert_eq!(between(&[], 0.0), (0.0, 0.0));
    }
}
