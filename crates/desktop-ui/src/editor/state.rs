//! What the editor remembers and how it reacts. Draws nothing, so it can be
//! tested without a screen.

use iced::keyboard::{Key, Modifiers, key::Named};
use std::sync::Arc;

use desktop_annotate::{
    Backdrop, Bounds, Drawing, History, Point, Shape, ShapeKind, Style, can_write, text_lines,
};
use desktop_core::{Area, Frame, Size};

use super::palette::{COLORS, DASHES, MARKER, Tool, WIDTHS};
use crate::Finish;

/// A crop smaller than this, in both directions, was a stray click.
const SMALLEST_CROP: f32 = 4.0;

/// How close to a line a click still hits it, in logical pixels.
const REACH: f32 = 6.0;

#[derive(Debug, Clone)]
pub enum Input {
    Press(Point),
    Drag {
        to: Point,
        straight: bool,
    },
    Release,
    Key {
        key: Key,
        modifiers: Modifiers,
        text: Option<String>,
    },
    Pick(Tool),
    Color(usize),
    Width(usize),
    Dash(usize),
    Fill,
    /// Remove the selected shape.
    Delete,
    /// Another background, or none.
    Backdrop,
    /// Put a copy of the selected shape beside it.
    Duplicate,
    /// Add the picture that is on the clipboard.
    AddPicture,
    /// That picture, or why there is none.
    Picture(Result<Arc<Frame>, String>),
    /// Look for private details.
    FindPrivate,
    /// Where they are, or why that is not known.
    Private(Result<Vec<Area>, String>),
    Undo,
    Redo,
    Finish(Finish),
    Discard,
}

/// What the window has to do after an [`Input`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Finish(Finish),
    Discard,
    /// Read the clipboard, and answer with [`Input::Picture`].
    ReadClipboard,
    /// Look for private details, and answer with [`Input::Private`].
    FindPrivate,
}

/// What the user is in the middle of.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Action {
    #[default]
    Nothing,
    Drawing(Shape),
    /// Writing a [`ShapeKind::Text`].
    Typing(Shape),
    Cropping(Point, Point),
    /// Moving the selected shape: where the pointer was, and the shape now.
    Moving(Point, Shape),
    /// Dragging a handle of the selected shape, and the shape now.
    Resizing(usize, Shape),
    /// Esc was pressed once with work that would be lost.
    ConfirmingDiscard,
}

pub struct Editor {
    frame: Arc<Frame>,
    scale: f32,
    history: History,
    action: Action,
    tool: Tool,
    color: usize,
    /// Markers have a color of their own.
    marker_color: usize,
    width: usize,
    dash: usize,
    filled: bool,
    selected: Option<usize>,
    is_searching: bool,
    /// What to tell the user, until they go on.
    notice: Option<String>,
    /// The first background to offer.
    favorite: Backdrop,
}

impl Editor {
    /// `scale` is that of the monitor, so lines look equally thick on each.
    pub fn new(frame: Arc<Frame>, scale: f32, favorite: Backdrop) -> Self {
        Self {
            frame,
            scale,
            history: History::default(),
            action: Action::Nothing,
            tool: Tool::Arrow,
            color: 0,
            marker_color: MARKER,
            width: 1,
            dash: 0,
            filled: false,
            selected: None,
            is_searching: false,
            notice: None,
            favorite,
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        if self.action == Action::ConfirmingDiscard && !matches!(input, Input::Key { .. }) {
            let moved = matches!(input, Input::Drag { .. } | Input::Release);
            if !moved && !matches!(input, Input::Discard) {
                self.action = Action::Nothing;
            }
        }
        if !matches!(input, Input::Drag { .. } | Input::Release) {
            self.notice = None;
        }
        match input {
            Input::Press(at) => self.press(at),
            Input::Drag { to, straight } => match &mut self.action {
                Action::Drawing(shape) => {
                    shape.drag(to, straight);
                    self.find_text();
                    self.place_lens();
                }
                Action::Resizing(handle, shape) => shape.resize(*handle, to, straight),
                Action::Moving(from, shape) => {
                    shape.shift(to.x - from.x, to.y - from.y);
                    *from = to;
                }
                Action::Cropping(_, end) => *end = to,
                _ => {}
            },
            Input::Release => self.release(),
            Input::Key {
                key,
                modifiers,
                text,
            } => return self.key(&key, modifiers, text.as_deref()),
            Input::Pick(tool) => {
                self.finish_text();
                self.selected = None;
                self.tool = tool;
            }
            Input::Color(index) => {
                let index = index % COLORS.len();
                if self.uses_marker_color() {
                    self.marker_color = index;
                } else {
                    self.color = index;
                }
                self.restyle();
            }
            Input::Width(index) => {
                self.width = index % WIDTHS.len();
                self.restyle();
            }
            Input::Dash(index) => {
                self.dash = index % DASHES.len();
                self.restyle();
            }
            Input::Fill => {
                self.filled = !self.filled;
                self.restyle();
            }
            Input::Delete => {
                if let Some(index) = self.selected.take() {
                    self.action = Action::Nothing;
                    self.history.remove(index);
                }
            }
            Input::Backdrop => self.next_backdrop(),
            Input::Duplicate => self.duplicate(),
            Input::AddPicture => return Effect::ReadClipboard,
            Input::Picture(Ok(picture)) => self.add_picture(picture),
            Input::Picture(Err(reason)) => self.notice = Some(reason),
            Input::FindPrivate => {
                if !self.is_searching {
                    self.is_searching = true;
                    return Effect::FindPrivate;
                }
            }
            Input::Private(found) => self.hide(found),
            Input::Undo => {
                self.finish_text();
                self.selected = None;
                self.history.undo();
            }
            Input::Redo => {
                self.selected = None;
                self.history.redo();
            }
            Input::Finish(finish) => {
                self.finish_text();
                return Effect::Finish(finish);
            }
            Input::Discard => return self.discard(),
        }
        Effect::None
    }

    fn press(&mut self, at: Point) {
        self.finish_text();
        let style = self.style();
        self.action = match self.tool {
            Tool::Select => self.select(at),
            Tool::Crop => Action::Cropping(at, at),
            Tool::Text => {
                // The click marks the middle of the first line, not its top.
                let top = Point::new(at.x, at.y - style.text_size() * 0.65);
                Action::Typing(Shape {
                    kind: ShapeKind::Text(top, String::new()),
                    style,
                })
            }
            tool => tool
                .shape(at, self.drawing().next_number())
                .map_or(Action::Nothing, |kind| {
                    Action::Drawing(Shape { kind, style })
                }),
        };
    }

    /// Takes the topmost shape that is drawn here, or else the topmost one that
    /// goes around this place. Its style becomes the chosen one.
    fn select(&mut self, at: Point) -> Action {
        let shapes = &self.history.current().shapes;
        let reach = REACH * self.scale;
        // A handle of the selected shape goes before what is under it.
        if let Some(shape) = self.selected.and_then(|index| shapes.get(index)) {
            let is_hit = |handle: &Point| handle.distance(at) <= reach * 1.5;
            if let Some(handle) = shape.handles().iter().position(is_hit) {
                return Action::Resizing(handle, shape.clone());
            }
        }
        let around = |shape: &Shape| shape.bounds().is_some_and(|bounds| bounds.contains(at));
        self.selected = shapes
            .iter()
            .rposition(|shape| shape.is_near(at, reach))
            .or_else(|| shapes.iter().rposition(around));
        let Some(shape) = self.selected.and_then(|index| shapes.get(index)) else {
            return Action::Nothing;
        };
        let shape = shape.clone();
        let Style {
            color,
            width,
            dash,
            filled,
        } = shape.style;
        if let Some(index) = COLORS.iter().position(|one| *one == color) {
            if is_marked(&shape) {
                self.marker_color = index;
            } else {
                self.color = index;
            }
        }
        let same = |one: &f32| (one * self.scale - width).abs() < 0.01;
        self.width = WIDTHS.iter().position(same).unwrap_or(self.width);
        self.dash = DASHES.iter().position(|one| *one == dash).unwrap_or(0);
        self.filled = filled;
        Action::Moving(at, shape)
    }

    /// The favorite first, then the others, then none again.
    fn next_backdrop(&mut self) {
        let all = Backdrop::ALL;
        let first = all.iter().position(|one| *one == self.favorite);
        let mut order = all.iter().cycle().skip(first.unwrap_or(0)).take(all.len());
        let next = match self.drawing().backdrop {
            None => order.next(),
            Some(now) => order.skip_while(|one| **one != now).nth(1),
        };
        let next = next.copied();
        self.history.set_backdrop(next);
        self.notice = Some(match next {
            Some(backdrop) => {
                format!("Background: {}    B for the next one", backdrop.name())
            }
            None => "No background".to_owned(),
        });
    }

    /// How many pixels of background to show around the screenshot.
    pub fn margin(&self) -> u32 {
        let has = self.drawing().backdrop.is_some();
        if has {
            Backdrop::margin(self.size())
        } else {
            0
        }
    }

    fn duplicate(&mut self) {
        const ASIDE: f32 = 16.0;
        let Some(mut shape) = self.selected().cloned() else {
            return;
        };
        shape.shift(ASIDE * self.scale, ASIDE * self.scale);
        if let ShapeKind::Number(_, number) = &mut shape.kind {
            *number = self.drawing().next_number();
        }
        self.action = Action::Nothing;
        self.history.add(shape);
        self.selected = Some(self.drawing().shapes.len() - 1);
    }

    /// In the middle, at its own size or as large as fits well, and selected.
    fn add_picture(&mut self, picture: Arc<Frame>) {
        const PART: f32 = 0.6;
        self.finish_text();
        let room = |size: Size| (size.width.max(1) as f32, size.height.max(1) as f32);
        let ((width, height), (wide, high)) = (room(picture.size()), room(self.size()));
        let zoom = (wide * PART / width).min(high * PART / height).min(1.0);
        let (across, down) = (width * zoom / 2.0, height * zoom / 2.0);
        let (x, y) = (wide / 2.0, high / 2.0);
        let (from, to) = (
            Point::new(x - across, y - down),
            Point::new(x + across, y + down),
        );
        self.history.add(Shape {
            kind: ShapeKind::Picture(from, to, picture),
            style: self.style(),
        });
        self.tool = Tool::Select;
        self.selected = Some(self.drawing().shapes.len() - 1);
    }

    /// While the part to enlarge is being dragged, the lens follows.
    fn place_lens(&mut self) {
        let size = self.size();
        if let Action::Drawing(shape) = &mut self.action
            && let ShapeKind::Magnify { from, to, lens } = &mut shape.kind
        {
            *lens = desktop_annotate::lens(*from, *to, size);
        }
    }

    /// Text that is being marked is looked up in the screenshot.
    fn find_text(&mut self) {
        if let Action::Drawing(shape) = &mut self.action
            && let ShapeKind::Mark(from, to, lines) = &mut shape.kind
        {
            let mut bounds = Bounds::between(*from, *to);
            // A drag along a line of text has no height of its own.
            bounds.right = bounds.right.max(bounds.left + 1.0);
            bounds.bottom = bounds.bottom.max(bounds.top + 1.0);
            let area = bounds.pixels(self.frame.size());
            *lines = area.map_or_else(Vec::new, |area| text_lines(&self.frame, area));
        }
    }

    /// Erases the private details, in one step that can be undone.
    fn hide(&mut self, found: Result<Vec<Area>, String>) {
        self.is_searching = false;
        let style = self.style();
        self.notice = Some(match found {
            Err(reason) => format!("Could not look for private details: {reason}"),
            Ok(areas) if areas.is_empty() => {
                "No private details found. Check it yourself too".to_owned()
            }
            Ok(areas) => {
                let count = areas.len();
                let shapes = areas.into_iter().map(|area| {
                    let from = Point::new(area.x as f32, area.y as f32);
                    let to =
                        Point::new((area.x + area.width) as f32, (area.y + area.height) as f32);
                    let kind = ShapeKind::Redact(from, to);
                    Shape { kind, style }
                });
                self.history.add_all(shapes.collect());
                let details = if count == 1 { "detail" } else { "details" };
                format!("{count} private {details} erased. Check the rest yourself    Ctrl+Z undo")
            }
        });
    }

    fn release(&mut self) {
        match std::mem::take(&mut self.action) {
            Action::Drawing(shape) => {
                if shape.is_visible() {
                    self.history.add(shape);
                }
            }
            Action::Moving(_, shape) | Action::Resizing(_, shape) => {
                if let Some(index) = self.selected
                    && self.drawing().shapes.get(index) != Some(&shape)
                {
                    self.history.set(index, shape);
                }
            }
            Action::Cropping(from, to) => {
                let bounds = Bounds::between(from, to);
                let large = bounds.right - bounds.left >= SMALLEST_CROP
                    || bounds.bottom - bounds.top >= SMALLEST_CROP;
                if let Some(area) = bounds.pixels(self.frame.size()).filter(|_| large) {
                    self.history.crop(area);
                }
            }
            other => self.action = other,
        }
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers, text: Option<&str>) -> Effect {
        let escape = matches!(key, Key::Named(Named::Escape));
        if self.action == Action::ConfirmingDiscard && !escape {
            self.action = Action::Nothing;
        }
        let input = match key.as_ref() {
            Key::Named(Named::Enter) if modifiers.control() => Input::Finish(Finish::Both),
            Key::Character(key) if modifiers.control() => match key {
                "z" if modifiers.shift() => Input::Redo,
                "Z" | "y" => Input::Redo,
                "z" => Input::Undo,
                "c" => Input::Finish(Finish::Copy),
                "s" => Input::Finish(Finish::Save),
                "p" => Input::Finish(Finish::Pin),
                "d" => Input::Duplicate,
                "v" => Input::AddPicture,
                _ => return Effect::None,
            },
            _ if matches!(self.action, Action::Typing(_)) => {
                self.write(key, modifiers, text);
                return Effect::None;
            }
            Key::Named(Named::Escape) if self.selected.is_some() => {
                self.selected = None;
                self.action = Action::Nothing;
                return Effect::None;
            }
            Key::Named(Named::Escape) => return self.discard(),
            Key::Named(Named::Delete | Named::Backspace) => Input::Delete,
            Key::Named(Named::Enter) => Input::Finish(Finish::Copy),
            Key::Character("q") => Input::Color(self.color() + 1),
            Key::Character("w") => Input::Width(self.width + 1),
            Key::Character("e") => Input::Dash(self.dash + 1),
            Key::Character("r") => Input::Fill,
            Key::Character("b") => Input::Backdrop,
            Key::Character("a") => Input::FindPrivate,
            Key::Character(key) => match Tool::from_key(key) {
                Some(tool) => Input::Pick(tool),
                None => return Effect::None,
            },
            _ => return Effect::None,
        };
        self.update(input)
    }

    fn write(&mut self, key: &Key, modifiers: Modifiers, text: Option<&str>) {
        let Action::Typing(Shape {
            kind: ShapeKind::Text(_, content),
            ..
        }) = &mut self.action
        else {
            return;
        };
        match key {
            Key::Named(Named::Escape) => self.action = Action::Nothing,
            Key::Named(Named::Enter) if modifiers.shift() => content.push('\n'),
            Key::Named(Named::Enter) => self.finish_text(),
            Key::Named(Named::Backspace) => {
                content.pop();
            }
            // Only what the font has, so the file shows what was typed.
            _ => content.extend(text.unwrap_or_default().chars().filter(|c| can_write(*c))),
        }
    }

    fn finish_text(&mut self) {
        if let Action::Typing(shape) = &self.action {
            if shape.is_visible() {
                self.history.add(shape.clone());
            }
            self.action = Action::Nothing;
        }
    }

    /// Text that is still being written follows the chosen style, and so does
    /// the selected shape.
    fn restyle(&mut self) {
        let style = self.style();
        if let Some(index) = self.selected
            && let Some(shape) = self.drawing().shapes.get(index)
            && shape.style != style
        {
            let kind = shape.kind.clone();
            self.history.set(index, Shape { kind, style });
        }
        if let Action::Typing(shape) = &mut self.action {
            shape.style = style;
        }
    }

    /// Asks once more when there is work to lose.
    fn discard(&mut self) -> Effect {
        let untouched = !self.history.can_undo() && self.action == Action::Nothing;
        if untouched || self.action == Action::ConfirmingDiscard {
            return Effect::Discard;
        }
        self.action = Action::ConfirmingDiscard;
        Effect::None
    }

    fn style(&self) -> Style {
        Style {
            color: COLORS[self.color()],
            width: WIDTHS[self.width] * self.scale,
            dash: DASHES[self.dash],
            filled: self.filled,
        }
    }

    fn uses_marker_color(&self) -> bool {
        match self.selected() {
            Some(shape) => is_marked(shape),
            None => self.tool.is_marker(),
        }
    }

    /// The shape that can be changed, as it is now.
    pub fn selected(&self) -> Option<&Shape> {
        match &self.action {
            Action::Moving(_, shape) | Action::Resizing(_, shape) => Some(shape),
            _ => self.drawing().shapes.get(self.selected?),
        }
    }

    /// Everything to show, with what the user is in the middle of.
    pub fn shapes(&self) -> impl Iterator<Item = &Shape> {
        let moved = matches!(self.action, Action::Moving(..) | Action::Resizing(..));
        let done = self.drawing().shapes.iter().enumerate();
        let done = done.map(move |(index, shape)| {
            let is_moved = moved && self.selected == Some(index);
            self.selected().filter(|_| is_moved).unwrap_or(shape)
        });
        let new = match &self.action {
            Action::Drawing(shape) | Action::Typing(shape) => Some(shape),
            _ => None,
        };
        done.chain(new)
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    pub fn is_searching(&self) -> bool {
        self.is_searching
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn drawing(&self) -> &Drawing {
        self.history.current()
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn action(&self) -> &Action {
        &self.action
    }

    pub fn size(&self) -> Size {
        self.frame.size()
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn color(&self) -> usize {
        if self.uses_marker_color() {
            self.marker_color
        } else {
            self.color
        }
    }

    pub fn dash(&self) -> usize {
        self.dash
    }

    pub fn is_filled(&self) -> bool {
        self.filled
    }

    pub fn width(&self) -> usize {
        self.width
    }
}

fn is_marked(shape: &Shape) -> bool {
    matches!(shape.kind, ShapeKind::Highlight(_) | ShapeKind::Mark(..))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let frame = Frame::from_rgba(Size::new(200, 100), vec![200; 200 * 100 * 4]);
        Editor::new(Arc::new(frame.unwrap()), 1.0, Backdrop::Ocean)
    }

    fn drag(editor: &mut Editor, from: (f32, f32), to: (f32, f32)) {
        editor.update(Input::Press(Point::new(from.0, from.1)));
        editor.update(Input::Drag {
            to: Point::new(to.0, to.1),
            straight: false,
        });
        editor.update(Input::Release);
    }

    fn key(editor: &mut Editor, key: &str, modifiers: Modifiers) -> Effect {
        editor.update(Input::Key {
            key: Key::Character(key.into()),
            modifiers,
            text: Some(key.to_owned()),
        })
    }

    fn named(editor: &mut Editor, name: Named) -> Effect {
        editor.update(Input::Key {
            key: Key::Named(name),
            modifiers: Modifiers::empty(),
            text: None,
        })
    }

    #[test]
    fn drawing_adds_a_shape_and_a_click_does_not() {
        let mut editor = editor();
        drag(&mut editor, (10.0, 10.0), (50.0, 50.0));
        drag(&mut editor, (10.0, 10.0), (10.0, 10.0));
        assert_eq!(editor.drawing().shapes.len(), 1);
        key(&mut editor, "z", Modifiers::CTRL);
        assert!(editor.drawing().shapes.is_empty());
        key(&mut editor, "z", Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(editor.drawing().shapes.len(), 1);
    }

    #[test]
    fn typed_keys_become_text_instead_of_shortcuts() {
        let mut editor = editor();
        key(&mut editor, "5", Modifiers::empty());
        editor.update(Input::Press(Point::new(20.0, 50.0)));
        editor.update(Input::Release);
        for letter in ["q", "1", "x", "😀"] {
            key(&mut editor, letter, Modifiers::empty());
        }
        named(&mut editor, Named::Backspace);
        assert_eq!(named(&mut editor, Named::Enter), Effect::None);
        let [shape] = &editor.drawing().shapes[..] else {
            panic!("one text");
        };
        assert!(matches!(&shape.kind, ShapeKind::Text(_, text) if text == "q1"));
        assert_eq!(
            named(&mut editor, Named::Enter),
            Effect::Finish(Finish::Copy)
        );
    }

    #[test]
    fn finishing_keeps_text_that_is_still_being_typed() {
        let mut editor = editor();
        editor.update(Input::Pick(Tool::Text));
        editor.update(Input::Press(Point::new(20.0, 50.0)));
        key(&mut editor, "a", Modifiers::empty());
        key(&mut editor, "c", Modifiers::CTRL);
        assert_eq!(editor.drawing().shapes.len(), 1);
    }

    #[test]
    fn escape_asks_before_it_throws_work_away() {
        let mut untouched = editor();
        assert_eq!(named(&mut untouched, Named::Escape), Effect::Discard);

        let mut editor = editor();
        drag(&mut editor, (10.0, 10.0), (50.0, 50.0));
        assert_eq!(named(&mut editor, Named::Escape), Effect::None);
        // Anything else means no.
        key(&mut editor, "2", Modifiers::empty());
        assert_eq!(named(&mut editor, Named::Escape), Effect::None);
        assert_eq!(named(&mut editor, Named::Escape), Effect::Discard);
    }

    #[test]
    fn cropping_stays_inside_and_ignores_clicks() {
        let mut editor = editor();
        editor.update(Input::Pick(Tool::Crop));
        drag(&mut editor, (50.0, 50.0), (51.0, 51.0));
        assert_eq!(editor.drawing().crop, None);
        drag(&mut editor, (150.0, 50.0), (200.0, 100.0));
        let crop = editor.drawing().crop.unwrap();
        assert_eq!((crop.x, crop.width, crop.height), (150, 50, 50));
    }

    #[test]
    fn a_drawn_shape_can_be_moved_restyled_and_deleted() {
        let mut editor = editor();
        editor.update(Input::Pick(Tool::Box));
        drag(&mut editor, (10.0, 10.0), (60.0, 50.0));
        editor.update(Input::Pick(Tool::Select));
        drag(&mut editor, (30.0, 30.0), (40.0, 35.0));
        let expected = ShapeKind::Box(Point::new(20.0, 15.0), Point::new(70.0, 55.0));
        assert_eq!(editor.drawing().shapes[0].kind, expected);
        key(&mut editor, "e", Modifiers::empty());
        key(&mut editor, "r", Modifiers::empty());
        let style = editor.drawing().shapes[0].style;
        assert!(style.filled && style.dash == DASHES[1]);
        named(&mut editor, Named::Delete);
        assert!(editor.drawing().shapes.is_empty());
        for _ in 0..4 {
            key(&mut editor, "z", Modifiers::CTRL);
        }
        let before = ShapeKind::Box(Point::new(10.0, 10.0), Point::new(60.0, 50.0));
        assert_eq!(editor.drawing().shapes[0].kind, before);
        // A click only selects it, and beside it selects nothing.
        drag(&mut editor, (10.0, 30.0), (10.0, 30.0));
        assert!(editor.selected().is_some());
        drag(&mut editor, (150.0, 90.0), (150.0, 90.0));
        assert!(editor.selected().is_none());
        assert!(editor.history().can_redo());
    }

    #[test]
    fn a_selected_shape_is_resized_and_duplicated() {
        let mut editor = editor();
        editor.update(Input::Pick(Tool::Box));
        drag(&mut editor, (10.0, 10.0), (60.0, 50.0));
        editor.update(Input::Pick(Tool::Select));
        drag(&mut editor, (10.0, 30.0), (10.0, 30.0));
        drag(&mut editor, (61.0, 51.0), (90.0, 80.0));
        let expected = ShapeKind::Box(Point::new(10.0, 10.0), Point::new(90.0, 80.0));
        assert_eq!(editor.drawing().shapes[0].kind, expected);
        key(&mut editor, "d", Modifiers::CTRL);
        let expected = ShapeKind::Box(Point::new(26.0, 26.0), Point::new(106.0, 96.0));
        assert_eq!(editor.selected().unwrap().kind, expected);
    }

    #[test]
    fn a_picture_is_added_in_the_middle_and_fits() {
        let mut editor = editor();
        assert_eq!(editor.update(Input::AddPicture), Effect::ReadClipboard);
        let picture = Frame::from_rgba(Size::new(50, 500), vec![9; 50 * 500 * 4]).unwrap();
        editor.update(Input::Picture(Ok(Arc::new(picture))));
        let bounds = editor.selected().and_then(Shape::bounds).unwrap();
        assert!((bounds.bottom - bounds.top - 60.0).abs() < 0.01);
        assert!((bounds.left + bounds.right - 200.0).abs() < 0.01);
        assert_eq!(editor.tool(), Tool::Select);
    }

    #[test]
    fn backgrounds_start_with_the_favorite_and_end_with_none() {
        let mut editor = editor();
        let mut seen = Vec::new();
        for _ in 0..7 {
            key(&mut editor, "b", Modifiers::empty());
            seen.push(editor.drawing().backdrop);
        }
        assert_eq!(seen[0], Some(Backdrop::Ocean));
        assert_eq!((seen[4], seen[5]), (Some(Backdrop::Ember), None));
        assert_eq!(seen[6], seen[0]);
        assert!(editor.margin() > 0);
    }

    #[test]
    fn private_details_are_erased_and_undone_together() {
        let mut editor = editor();
        assert_eq!(editor.update(Input::FindPrivate), Effect::FindPrivate);
        // Not a second time while it is still looking.
        assert_eq!(editor.update(Input::FindPrivate), Effect::None);
        let area = |x| Area {
            x,
            y: 10,
            width: 20,
            height: 8,
        };
        editor.update(Input::Private(Ok(vec![area(10), area(50)])));
        assert!(!editor.is_searching());
        let expected = ShapeKind::Redact(Point::new(50.0, 10.0), Point::new(70.0, 18.0));
        assert_eq!(editor.drawing().shapes[1].kind, expected);
        assert!(
            editor
                .notice()
                .is_some_and(|text| text.starts_with("2 private details"))
        );
        editor.update(Input::Undo);
        assert!(editor.drawing().shapes.is_empty() && editor.notice().is_none());

        editor.update(Input::Private(Ok(Vec::new())));
        assert!(!editor.history().can_undo());
        editor.update(Input::Private(Err("no Tesseract".to_owned())));
        assert!(
            editor
                .notice()
                .is_some_and(|text| text.contains("no Tesseract"))
        );
    }

    #[test]
    fn markers_keep_their_own_color() {
        let mut editor = editor();
        let first = editor.color();
        editor.update(Input::Pick(Tool::MarkText));
        assert_eq!(editor.color(), MARKER);
        editor.update(Input::Color(5));
        drag(&mut editor, (10.0, 10.0), (60.0, 10.0));
        assert_eq!(editor.drawing().shapes[0].style.color, COLORS[5]);
        editor.update(Input::Pick(Tool::Arrow));
        assert_eq!(editor.color(), first);
    }

    #[test]
    fn numbers_count_up() {
        let mut editor = editor();
        editor.update(Input::Pick(Tool::Number));
        drag(&mut editor, (50.0, 50.0), (50.0, 50.0));
        drag(&mut editor, (90.0, 50.0), (90.0, 50.0));
        assert_eq!(editor.drawing().next_number(), 3);
    }
}
