//! The controls under the screenshot.

use desktop_annotate::{Bounds, Dash, Point, Rgba, Shape, ShapeKind, Style};
use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Rectangle, Renderer, Theme, mouse,
    widget::{
        button, canvas,
        canvas::{Frame, Geometry},
        column, container, row, space, text,
    },
};

use super::{
    canvas::{color, paint},
    palette::{COLORS, DASHES, Tool, WIDTHS},
    state::{Action, Editor, Input},
};
use crate::Finish;
use crate::theme::{BOLD, INK, MUTED, PENDING, signal, size, styles};

pub fn toolbar(editor: &Editor) -> Element<'_, Input> {
    let tools = row(Tool::ALL.map(|tool| tool_button(tool, tool == editor.tool()))).spacing(4);
    let bar = column![tools, style_row(editor), action_row(editor), status(editor)]
        .spacing(12)
        .align_x(Center);
    container(crate::widgets::solid::solid(
        container(bar).padding([14, 18]).style(styles::panel),
    ))
    .center_x(Fill)
    .into()
}

fn tool_button(tool: Tool, selected: bool) -> Element<'static, Input> {
    let face = column![
        canvas(Icon { tool, selected }).width(26).height(26),
        row![
            text(tool.key()).size(size::SMALL).color(MUTED),
            text(tool.label()).size(size::SMALL),
        ]
        .spacing(6),
    ]
    .spacing(6)
    .align_x(Center)
    .width(Fill);
    button(face)
        .on_press(Input::Pick(tool))
        .width(76)
        .padding([8, 0])
        .style(styles::tool(selected))
        .into()
}

fn style_row(editor: &Editor) -> Element<'_, Input> {
    let colors = row(COLORS.into_iter().enumerate().map(|(index, value)| {
        button(space())
            .width(26)
            .height(26)
            .on_press(Input::Color(index))
            .style(styles::swatch(color(value), index == editor.color()))
            .into()
    }))
    .spacing(6);
    let widths = row(WIDTHS.into_iter().enumerate().map(|(index, width)| {
        let line = container(space())
            .width(20)
            .height(width)
            .style(styles::line);
        button(container(line).center(Fill))
            .width(34)
            .height(26)
            .padding(0)
            .on_press(Input::Width(index))
            .style(styles::tool(index == editor.width()))
            .into()
    }))
    .spacing(4);
    let dashes = row(DASHES.into_iter().enumerate().map(|(index, dash)| {
        let chosen = index == editor.dash();
        let sample = canvas(Sample { dash }).width(26).height(26);
        button(sample)
            .padding([0, 4])
            .on_press(Input::Dash(index))
            .style(styles::tool(chosen))
            .into()
    }))
    .spacing(4);
    let filled = button(text("Fill").size(size::SMALL))
        .on_press(Input::Fill)
        .padding([5, 8])
        .style(styles::tool(editor.is_filled()));
    row![
        hinted("Q", colors.into()),
        hinted("W", widths.into()),
        hinted("E", dashes.into()),
        hinted("R", filled.into()),
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}

fn action_row(editor: &Editor) -> Element<'_, Input> {
    let history = editor.history();
    row![
        action(
            "A  Hide private",
            (!editor.is_searching()).then_some(Input::FindPrivate),
        ),
        action("B  Background", Some(Input::Backdrop)),
        action("Add picture", Some(Input::AddPicture)),
        space().width(10),
        action("Undo", history.can_undo().then_some(Input::Undo)),
        action("Redo", history.can_redo().then_some(Input::Redo)),
        space().width(10),
        action("Discard", Some(Input::Discard)),
        action("Pin", Some(Input::Finish(Finish::Pin))),
        action("Copy and save", Some(Input::Finish(Finish::Both))),
        action("Save", Some(Input::Finish(Finish::Save))),
        button(text("Copy").font(BOLD).size(size::BODY))
            .on_press(Input::Finish(Finish::Copy))
            .padding([6, 20])
            .style(styles::run_button),
    ]
    .spacing(8)
    .align_y(Center)
    // On a narrow screen.
    .wrap()
    .vertical_spacing(8)
    .into()
}

fn hinted<'a>(key: &'a str, content: Element<'a, Input>) -> Element<'a, Input> {
    row![text(key).size(size::SMALL).color(MUTED), content]
        .spacing(8)
        .align_y(Center)
        .padding([0, 6])
        .into()
}

fn action(label: &str, input: Option<Input>) -> Element<'_, Input> {
    button(text(label).size(size::SMALL))
        .on_press_maybe(input)
        .padding([6, 10])
        .style(styles::key)
        .into()
}

/// One line that says what the keys do right now.
fn status(editor: &Editor) -> Element<'_, Input> {
    if let Some(notice) = editor.notice() {
        return text(notice).size(size::SMALL).color(INK).into();
    }
    let (message, color) = match (editor.action(), editor.tool()) {
        (Action::ConfirmingDiscard, _) => {
            ("Press Esc again to throw this screenshot away", PENDING)
        }
        (Action::Typing(_), _) => (
            "Type your text    Shift+Enter new line    Enter place it    Esc cancel",
            INK,
        ),
        _ if editor.is_searching() => ("Looking for private details", INK),
        (_, Tool::Text) => ("Click where the text should start", MUTED),
        (_, Tool::Select) if editor.selected().is_some() => (
            "Drag to move or resize it    Q W E R change it    Ctrl+D copies it    Delete removes it    Esc lets go",
            MUTED,
        ),
        (_, Tool::Select) => ("Click something you drew", MUTED),
        (_, Tool::MarkText) => (
            "Drag along or across text. Whole words are marked    Q changes the color",
            MUTED,
        ),
        (_, Tool::Spotlight) => ("Drag around what matters. Everything else is dimmed", MUTED),
        (_, Tool::Magnify) => (
            "Drag around a detail to show it larger. Select it to move or resize it",
            MUTED,
        ),
        (_, Tool::Redact) => (
            "Drag over what nobody may read. It is erased, not covered",
            MUTED,
        ),
        (_, Tool::Crop) => ("Drag around the part to keep", MUTED),
        _ => (
            "Shift keeps it straight    Ctrl+Z undo    Enter copy    Ctrl+S save    Ctrl+Enter both    Ctrl+P pin    Esc discard",
            MUTED,
        ),
    };
    text(message).size(size::SMALL).color(color).into()
}

/// A short line, as it will be drawn.
struct Sample {
    dash: Dash,
}

impl<Message> canvas::Program<Message> for Sample {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let [red, green, blue, _] = INK.into_rgba8();
        let line = Shape {
            kind: ShapeKind::Line(Point::new(2.0, 13.0), Point::new(24.0, 13.0)),
            style: Style {
                color: Rgba(red, green, blue, 255),
                width: 2.0,
                dash: self.dash,
                filled: false,
            },
        };
        paint(
            &mut frame,
            &line.figures(),
            |p| iced::Point::new(p.x, p.y),
            1.0,
        );
        vec![frame.into_geometry()]
    }
}

/// A tool's icon, drawn with the tool itself.
struct Icon {
    tool: Tool,
    selected: bool,
}

impl<Message> canvas::Program<Message> for Icon {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let ink = if self.selected { signal() } else { INK };
        let [red, green, blue, _] = ink.into_rgba8();
        let style = Style {
            color: Rgba(red, green, blue, 255),
            width: 2.0,
            dash: Dash::Solid,
            filled: false,
        };
        for kind in self.shapes() {
            let mut figures = Shape { kind, style }.figures();
            if self.tool == Tool::Redact {
                // Black would not show on the toolbar.
                figures.iter_mut().for_each(|f| f.color = style.color);
            }
            paint(&mut frame, &figures, |p| iced::Point::new(p.x, p.y), 1.0);
        }
        vec![frame.into_geometry()]
    }
}

impl Icon {
    /// On a surface of 26 by 26.
    fn shapes(&self) -> Vec<ShapeKind> {
        let p = Point::new;
        let (low, high) = (p(4.0, 21.0), p(22.0, 5.0));
        match self.tool {
            Tool::Select => vec![
                ShapeKind::Line(p(7.0, 3.0), p(7.0, 20.0)),
                ShapeKind::Line(p(7.0, 3.0), p(19.0, 15.0)),
                ShapeKind::Line(p(7.0, 20.0), p(11.5, 15.5)),
                ShapeKind::Line(p(11.5, 15.5), p(19.0, 15.0)),
            ],
            Tool::MarkText => vec![
                ShapeKind::Mark(
                    p(0.0, 0.0),
                    p(0.0, 0.0),
                    vec![
                        Bounds::between(p(3.0, 4.0), p(23.0, 12.0)),
                        Bounds::between(p(3.0, 14.0), p(16.0, 22.0)),
                    ],
                ),
                ShapeKind::Line(p(6.0, 8.0), p(20.0, 8.0)),
                ShapeKind::Line(p(6.0, 18.0), p(13.0, 18.0)),
            ],
            Tool::Spotlight => vec![
                ShapeKind::Mark(
                    p(0.0, 0.0),
                    p(0.0, 0.0),
                    vec![
                        Bounds::between(p(2.0, 3.0), p(24.0, 8.0)),
                        Bounds::between(p(2.0, 18.0), p(24.0, 23.0)),
                        Bounds::between(p(2.0, 8.0), p(7.0, 18.0)),
                        Bounds::between(p(19.0, 8.0), p(24.0, 18.0)),
                    ],
                ),
                ShapeKind::Box(p(7.0, 8.0), p(19.0, 18.0)),
            ],
            Tool::Magnify => vec![
                ShapeKind::Oval(p(3.0, 3.0), p(17.0, 17.0)),
                ShapeKind::Line(p(15.5, 15.5), p(23.0, 23.0)),
                ShapeKind::Line(p(10.0, 7.0), p(10.0, 13.0)),
                ShapeKind::Line(p(7.0, 10.0), p(13.0, 10.0)),
            ],
            Tool::Arrow => vec![ShapeKind::Arrow(low, high)],
            Tool::Box => vec![ShapeKind::Box(p(4.0, 6.0), p(22.0, 20.0))],
            Tool::Pen => vec![ShapeKind::Pen(vec![
                p(3.0, 18.0),
                p(7.0, 8.0),
                p(11.0, 8.0),
                p(13.0, 17.0),
                p(17.0, 18.0),
                p(23.0, 7.0),
            ])],
            Tool::Line => vec![ShapeKind::Line(low, high)],
            Tool::Text => vec![ShapeKind::Text(p(7.0, 0.0), "T".into())],
            Tool::Highlight => vec![
                ShapeKind::Highlight(vec![p(3.0, 13.0), p(23.0, 13.0)]),
                ShapeKind::Line(p(6.0, 13.0), p(20.0, 13.0)),
            ],
            Tool::Number => vec![ShapeKind::Number(p(13.0, 13.0), 1)],
            Tool::Oval => vec![ShapeKind::Oval(p(3.0, 6.0), p(23.0, 20.0))],
            Tool::Redact => vec![ShapeKind::Redact(p(3.0, 8.0), p(23.0, 18.0))],
            Tool::Crop => vec![
                ShapeKind::Line(p(7.0, 3.0), p(7.0, 19.0)),
                ShapeKind::Line(p(7.0, 19.0), p(23.0, 19.0)),
                ShapeKind::Line(p(3.0, 7.0), p(19.0, 7.0)),
                ShapeKind::Line(p(19.0, 7.0), p(19.0, 23.0)),
            ],
        }
    }
}
