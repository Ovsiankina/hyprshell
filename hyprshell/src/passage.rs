//! Text that the mouse can take: a [`Passage`] shows it, and one [`Marker`]
//! around all of them turns a drag into what is marked in each, so that a
//! selection runs across paragraphs, code and bubbles.
//!
//! iced's `rich_text` keeps its shaped text to itself, and the crate
//! `iced_selection` marks within one paragraph only.
//!
//! No press is taken from anybody: the field gets its keyboard back as after
//! any click beside it, and the shell copies with [`marked`] when ctrl+c comes.

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::graphics::text::cosmic_text::{Affinity, Buffer, Cursor};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, Difference, Paragraph as _, Renderer as _, Shaping, Text};
use iced::advanced::widget::operation::{Operation, Outcome, Scrollable};
use iced::advanced::widget::{Tree, Widget, operate, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, renderer};
use iced::alignment::Vertical;
use iced::advanced::mouse::click::{Click, Kind};
use iced::widget::text::{LineHeight, Span, Wrapping};
use iced::{Color, Element, Event, Font, Length, Point, Rectangle, Renderer, Size, Task, Theme, Vector, mouse};
use std::any::Any;
use unicode_segmentation::UnicodeSegmentation;

/// Room beside code inside a line. It is shown and never copied.
pub const PAD: &str = "\u{a0}";
/// Text with less than this between it and the text above follows on the next
/// line of what is copied; with more there is an empty line in between.
const CLOSE: f32 = 6.0;

type OnLink<'a, Message> = Box<dyn Fn(String) -> Message + 'a>;

pub struct Passage<'a, Message> {
    pub spans: Vec<Span<'a, String>>,
    pub font: Font,
    /// The size of its letters and the height of a line.
    pub size: (f32, f32),
    pub wrapping: Wrapping,
    pub width: Length,
    /// Over what is marked, under the letters.
    pub tint: Color,
    /// It stands on a `Plate`, which lies over every quad of its own layer.
    pub on_plate: bool,
    pub on_link: Option<OnLink<'a, Message>>,
}

#[derive(Default)]
struct Shaped {
    spans: Vec<Span<'static, String>>,
    paragraph: Paragraph,
    marked: Option<(Cursor, Cursor)>,
    /// The span of the link that was pressed.
    pressed: Option<usize>,
}

fn at(line: usize, index: usize) -> Cursor {
    Cursor::new_with_affinity(line, index, Affinity::After)
}

fn end(buffer: &Buffer) -> Cursor {
    let last = buffer.lines.len().saturating_sub(1);
    at(last, buffer.lines.get(last).map_or(0, |line| line.text().len()))
}

/// The word at a cursor, or the sign or the space.
fn word(buffer: &Buffer, cursor: Cursor) -> (Cursor, Cursor) {
    let text = buffer.lines.get(cursor.line).map_or("", |line| line.text());
    let before = cursor.affinity == Affinity::Before;
    let has = |start: usize, end: usize| if before { start < cursor.index && cursor.index <= end } else { start <= cursor.index && cursor.index < end };
    let mut words = text.split_word_bound_indices().map(|(start, word)| (start, start + word.len()));
    words.find(|(start, end)| has(*start, *end)).map_or((cursor, cursor), |(start, end)| (at(cursor.line, start), at(cursor.line, end)))
}

impl Shaped {
    fn set(&mut self, spans: &[Span<'_, String>], text: Text<(), Font>) {
        // Text that grew at its end keeps its mark.
        self.marked = self.marked.filter(|(_, hi)| {
            let new: String = spans.iter().filter(|s| s.text != PAD).map(|s| &*s.text).collect();
            new.starts_with(&self.text(Cursor::default(), *hi))
        });
        self.paragraph = Paragraph::with_spans(text.with_content(spans));
        self.spans = spans.iter().cloned().map(Span::to_static).collect();
    }

    fn text(&self, lo: Cursor, hi: Cursor) -> String {
        let offset = |c: Cursor| self.paragraph.buffer().lines.iter().take(c.line).map(|l| l.text().len() + l.ending().as_str().len()).sum::<usize>() + c.index;
        let (lo, hi) = (offset(lo), offset(hi));
        let mut out = String::new();
        let mut start = 0;
        for span in &self.spans {
            let end = start + span.text.len();
            if span.text != PAD {
                out.push_str(span.text.get(lo.clamp(start, end) - start..hi.clamp(start, end) - start).unwrap_or_default());
            }
            start = end;
        }
        out
    }

    fn is_empty(&self) -> bool {
        self.spans.iter().all(|s| s.text.is_empty())
    }

    fn link(&self, spans: &[Span<'_, String>], at: Option<Point>) -> Option<usize> {
        self.paragraph.hit_span(at?).filter(|i| spans.get(*i).is_some_and(|s| s.link.is_some()))
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Passage<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Shaped>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Shaped::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let shaped = tree.state.downcast_mut::<Shaped>();
        layout::sized(limits, self.width, Length::Shrink, |limits| {
            let text = Text {
                content: (),
                bounds: limits.max(),
                size: self.size.0.into(),
                line_height: LineHeight::Absolute(self.size.1.into()),
                font: self.font,
                align_x: Alignment::Default,
                align_y: Vertical::Top,
                shaping: Shaping::Advanced,
                wrapping: self.wrapping,
            };
            if shaped.spans != self.spans {
                shaped.set(&self.spans, text);
            } else {
                match shaped.paragraph.compare(text) {
                    Difference::None => {}
                    Difference::Bounds => shaped.paragraph.resize(text.bounds),
                    Difference::Shape => shaped.set(&self.spans, text),
                }
            }
            shaped.paragraph.min_bounds()
        })
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, _: &Renderer, operation: &mut dyn Operation) {
        operation.custom(None, layout.bounds(), tree.state.downcast_mut::<Shaped>());
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _: &Rectangle) {
        let Some(on_link) = &self.on_link else { return };
        let shaped = tree.state.downcast_mut::<Shaped>();
        let over = || shaped.link(&self.spans, cursor.position_in(layout.bounds()));
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => shaped.pressed = over(),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let over = over();
                let link = shaped.pressed.take().filter(|i| Some(*i) == over).and_then(|i| self.spans.get(i)?.link.clone());
                // A drag that ends on it marks its words.
                if let Some(url) = link.filter(|_| shaped.marked.is_none_or(|(lo, hi)| lo == hi)) {
                    shell.publish(on_link(url));
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        match cursor.position_in(layout.bounds()) {
            None => mouse::Interaction::None,
            at if tree.state.downcast_ref::<Shaped>().link(&self.spans, at).is_some() => mouse::Interaction::Pointer,
            Some(_) => mouse::Interaction::Text,
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, style: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let bounds = layout.bounds();
        if !bounds.intersects(viewport) {
            return;
        }
        let shaped = tree.state.downcast_ref::<Shaped>();
        let marked = shaped.marked.filter(|(lo, hi)| lo < hi);
        let origin = Vector::new(bounds.x, bounds.y);
        let draw = |renderer: &mut Renderer| {
            for (i, span) in self.spans.iter().enumerate().filter(|(_, s)| s.highlight.is_some() || s.underline) {
                for part in shaped.paragraph.span_bounds(i) {
                    if let Some(light) = span.highlight {
                        let part = part.expand(span.padding) + origin;
                        renderer.fill_quad(renderer::Quad { bounds: part, border: light.border, ..Default::default() }, light.background);
                    }
                    if span.underline {
                        let (size, height) = self.size;
                        let line = Rectangle { x: part.x, y: part.y + size + (height - size) / 2.0 - size * 0.08, width: part.width, height: 1.0 };
                        renderer.fill_quad(renderer::Quad { bounds: line + origin, ..Default::default() }, span.color.unwrap_or(style.text_color));
                    }
                }
            }
            if let Some((lo, hi)) = marked {
                for run in shaped.paragraph.buffer().layout_runs() {
                    if let Some((x, width)) = run.highlight(lo, hi).filter(|(_, width)| *width > 0.0) {
                        let part = Rectangle { x, y: run.line_top, width, height: run.line_height };
                        renderer.fill_quad(renderer::Quad { bounds: part + origin, ..Default::default() }, self.tint);
                    }
                }
            }
            renderer.fill_paragraph(&shaped.paragraph, bounds.position(), style.text_color, *viewport);
        };
        match self.on_plate && (marked.is_some() || self.spans.iter().any(|s| s.highlight.is_some())) {
            true => renderer.with_layer(*viewport, draw),
            false => draw(renderer),
        }
    }
}

impl<'a, Message: 'a> From<Passage<'a, Message>> for Element<'a, Message> {
    fn from(passage: Passage<'a, Message>) -> Self {
        Element::new(passage)
    }
}

/// Marks what lies between two points, and nothing else.
struct Mark {
    /// `None` marks nothing anywhere. `true`: whole words.
    between: Option<(Point, Point, bool)>,
    /// How far the content around has been scrolled, and what the one about to
    /// be entered adds.
    shift: Vector,
    next: Vector,
    changed: bool,
}

impl Mark {
    fn new(between: Option<(Point, Point, bool)>) -> Self {
        Self { between, shift: Vector::ZERO, next: Vector::ZERO, changed: false }
    }

    fn mark(&self, bounds: Rectangle, buffer: &Buffer) -> Option<(Cursor, Cursor)> {
        let (a, b, words) = self.between?;
        let (a, b) = (a + self.shift, b + self.shift);
        let bottom = bounds.y + bounds.height;
        if a.y.max(b.y) < bounds.y || a.y.min(b.y) >= bottom {
            return None;
        }
        let place = |p: Point| match p.y {
            y if y < bounds.y => Cursor::default(),
            y if y >= bottom => end(buffer),
            _ => buffer.hit(p.x - bounds.x, p.y - bounds.y).unwrap_or_default(),
        };
        let (a, b) = (place(a), place(b));
        let (lo, hi) = (a.min(b), a.max(b));
        Some(if words { (word(buffer, lo).0, word(buffer, hi).1) } else { (lo, hi) })
    }
}

impl<T> Operation<T> for Mark {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        let shift = self.shift;
        self.shift = shift + std::mem::replace(&mut self.next, Vector::ZERO);
        operate(self);
        self.shift = shift;
    }

    fn scrollable(&mut self, _: Option<&iced::widget::Id>, _: Rectangle, _: Rectangle, translation: Vector, _: &mut dyn Scrollable) {
        self.next = translation;
    }

    fn custom(&mut self, _: Option<&iced::widget::Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(shaped) = state.downcast_mut::<Shaped>() {
            let marked = self.mark(bounds, shaped.paragraph.buffer());
            self.changed |= std::mem::replace(&mut shaped.marked, marked) != marked;
        }
    }
}

/// Puts what is marked together.
#[derive(Default)]
struct Take {
    text: String,
    last: Option<Rectangle>,
    /// The last one stood beside the one before: a table.
    beside: bool,
}

impl Operation<String> for Take {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<String>)) {
        operate(self);
    }

    fn custom(&mut self, _: Option<&iced::widget::Id>, bounds: Rectangle, state: &mut dyn Any) {
        let Some(shaped) = state.downcast_ref::<Shaped>() else { return };
        let Some((lo, hi)) = shaped.marked else { return };
        let taken = shaped.text(lo, hi);
        // Only touched at its edge. An empty line of code is one.
        if taken.is_empty() && !shaped.is_empty() {
            return;
        }
        if let Some(last) = self.last.replace(bounds) {
            let gap = bounds.y - (last.y + last.height);
            let row = std::mem::replace(&mut self.beside, gap < 0.0);
            self.text.push_str(if gap < 0.0 { "\t" } else if row || gap < CLOSE { "\n" } else { "\n\n" });
        }
        self.text.push_str(&taken);
    }

    fn finish(&self) -> Outcome<String> {
        Outcome::Some(self.text.clone())
    }
}

/// The marked text; empty without a mark.
pub fn marked() -> Task<String> {
    operate(Take::default())
}

/// The widgets are not drawn again by this.
pub fn unmark<T: Send + 'static>() -> Task<T> {
    operate(Mark::new(None))
}

/// Every passage inside it can be marked, in one go.
pub struct Marker<'a, Message>(pub Element<'a, Message>);

#[derive(Default)]
struct Drag {
    last: Option<Click>,
    /// Where it began in the content, while the button is down; `true`: with a
    /// second click, so it goes by words.
    from: Option<(Point, bool)>,
}

impl<Message> Marker<'_, Message> {
    fn mark(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, shell: &mut Shell<'_, Message>, between: Option<(Point, Point, bool)>) {
        let mut mark = Mark::new(between);
        self.0.as_widget_mut().operate(&mut tree.children[0], layout, renderer, &mut mark);
        if mark.changed {
            shell.request_redraw();
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Marker<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Drag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Drag::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.0)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.0));
    }

    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.0.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.0.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    // shortcut: a drag past the edge does not scroll the thread, the wheel does meanwhile; scroll here if David misses it.
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.0.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        let drag = tree.state.downcast_mut::<Drag>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if !shell.is_event_captured() => {
                let begun = cursor.position_over(layout.bounds()).map(|at| {
                    let click = Click::new(at, mouse::Button::Left, drag.last);
                    drag.last = Some(click);
                    (at, click.kind() != Kind::Single)
                });
                drag.from = begun;
                self.mark(tree, layout, renderer, shell, begun.map(|(at, words)| (at, at, words)));
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => drag.from = None,
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                // Also beside the thread, where the cursor counts as over something else.
                if let (Some((from, words)), Some(to)) = (drag.from, cursor.land().position()) {
                    self.mark(tree, layout, renderer, shell, Some((from, to, words)));
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.0.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.0.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }
}

impl<'a, Message: 'a> From<Marker<'a, Message>> for Element<'a, Message> {
    fn from(marker: Marker<'a, Message>) -> Self {
        Element::new(marker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f32 = 300.0;

    /// A part of a thread and where it lies.
    fn part(spans: &[Span<'_, String>], (x, y): (f32, f32)) -> (Rectangle, Shaped) {
        let mut shaped = Shaped::default();
        shaped.set(spans, text(WIDE));
        let height = shaped.paragraph.min_bounds().height.max(20.0);
        (Rectangle { x, y, width: WIDE, height }, shaped)
    }

    fn text(width: f32) -> Text<(), Font> {
        let bounds = Size::new(width, f32::INFINITY);
        Text { content: (), bounds, size: 16.0.into(), line_height: LineHeight::Absolute(20.0.into()), font: Font::MONOSPACE, align_x: Alignment::Default, align_y: Vertical::Top, shaping: Shaping::Advanced, wrapping: Wrapping::Word }
    }

    fn drag(parts: &mut [(Rectangle, Shaped)], from: (f32, f32), to: (f32, f32), words: bool) -> String {
        let mut mark = Mark::new(Some((from.into(), to.into(), words)));
        for (bounds, shaped) in parts.iter_mut() {
            Operation::<()>::custom(&mut mark, None, *bounds, shaped);
        }
        take(parts)
    }

    fn take(parts: &mut [(Rectangle, Shaped)]) -> String {
        let mut take = Take::default();
        for (bounds, shaped) in parts {
            take.custom(None, *bounds, shaped);
        }
        take.text
    }

    fn plain(text: &str) -> [Span<'_, String>; 1] {
        [Span::new(text)]
    }

    #[test]
    fn a_drag_takes_the_text_between_its_ends_whichever_way_it_goes() {
        let mut parts = [
            part(&plain("one two"), (0.0, 0.0)),
            part(&plain("three"), (0.0, 28.0)),
            part(&plain("let a;"), (12.0, 80.0)),
            part(&plain(""), (12.0, 100.0)),
            part(&plain("  b"), (12.0, 120.0)),
        ];
        // From the start of a letter: 16px of a monospace are 9.6 wide.
        let two = 4.0 * 9.6 + 1.0;
        assert_eq!(drag(&mut parts, (two, 10.0), (500.0, 130.0), false), "two\n\nthree\n\nlet a;\n\n  b");
        assert_eq!(drag(&mut parts, (500.0, 130.0), (two, 10.0), false), "two\n\nthree\n\nlet a;\n\n  b");
        assert_eq!(drag(&mut parts, (two, 10.0), (two, 10.0), false), "", "a click");
        assert_eq!(drag(&mut parts, (500.0, 10.0), (500.0, 30.0), false), "three", "not the end of the line it began behind");
        assert_eq!(drag(&mut parts, (-50.0, 24.0), (500.0, 200.0), false), "three\n\nlet a;\n\n  b", "from between two");
    }

    #[test]
    fn a_second_click_takes_the_word_and_a_drag_from_it_whole_words() {
        let mut parts = [part(&plain("you can't copy ~/.config"), (0.0, 0.0))];
        let at = |n: f32| (n * 9.6 + 5.0, 10.0);
        assert_eq!(drag(&mut parts, at(5.0), at(5.0), true), "can't");
        assert_eq!(drag(&mut parts, at(8.3), at(8.3), true), "can't", "its last letter");
        assert_eq!(drag(&mut parts, at(5.0), at(11.0), true), "can't copy");
        assert_eq!(drag(&mut parts, at(11.0), at(5.0), true), "can't copy");
    }

    #[test]
    fn code_in_a_line_is_copied_without_its_room_and_a_table_with_tabs() {
        let line = [Span::new("see "), Span::new(PAD), Span::new("pwd"), Span::new(PAD), Span::new(" now")];
        let mut parts = [part(&line, (0.0, 0.0))];
        assert_eq!(drag(&mut parts, (0.0, 1.0), (500.0, 19.0), false), "see pwd now");
        let mut parts = [("part", 0.0, 0.0), ("load", 400.0, 0.0), ("cpu", 0.0, 28.0), ("36%", 400.0, 28.0)].map(|(t, x, y)| part(&plain(t), (x, y)));
        assert_eq!(drag(&mut parts, (0.0, 1.0), (900.0, 45.0), false), "part\tload\ncpu\t36%");
    }

    #[test]
    fn a_long_line_is_taken_whole_and_a_mark_stays_while_its_text_grows() {
        let long = "word ".repeat(20);
        let mut parts = [part(&plain(&long), (0.0, 0.0))];
        assert_eq!(drag(&mut parts, (0.0, 1.0), (90.0, 30.0), true).split_whitespace().count(), 8);
        let had = take(&mut parts);
        parts[0].1.set(&plain(&format!("{long} and more")), text(WIDE));
        assert_eq!(take(&mut parts), had);
        parts[0].1.set(&plain("another answer"), text(WIDE));
        assert_eq!(take(&mut parts), "");
    }
}
