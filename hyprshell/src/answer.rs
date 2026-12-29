//! An answer of the assistant as it is read: the blocks of `ask::md`, one
//! widget each, so that a piece that arrives shapes the last one only. And
//! [`Follow`], which keeps a thread at its end while it grows.

use crate::ask::Touch;
use crate::face::Face;
use crate::lettering::{faded_rgba, ink, words};
use crate::passage::{PAD, Passage};
use crate::quads::Rail;
use hyprshell_core::Rgba;
use hyprshell_core::ask::Hand;
use hyprshell_core::ask::md::{self, Block, Ink};
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::{Operation, Scrollable, scrollable::RelativeOffset};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, renderer};
use iced::font::Weight;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::{LineHeight, Span, Wrapping};
use iced::widget::{Column, Row, Space, column, container, row, scrollable};
use iced::{Border, Color, Element, Event, Font, Length, Padding, Rectangle, Renderer, Size, Theme, Vector, mouse};

/// Between two blocks, and between two items of a list.
pub const GAP: f32 = 8.0;
const ITEMS: f32 = 3.0;
const INDENT: f32 = 24.0;
const BULLET: f32 = 8.0;
const LARGE: (f32, f32) = (25.0, 30.0);
/// Code: a line of a block, the name of its language, its buttons.
const LINE: (f32, f32) = (type_::CODE.0, 21.0);
const LANG: (f32, f32) = (14.0, 20.0);
const ACT: (f32, f32) = (18.0, 24.0);
/// What stands on both sides of code inside a line. A span has no room of
/// its own: it is a space of the monospace, .6 of its size wide.
const BESIDE: f32 = 6.0;

/// The colors of an answer, made once for a view.
pub struct Inks {
    ink: Rgba,
    ink_2: Rgba,
    accent: Rgba,
    /// Over marked text.
    tint: Rgba,
    /// Under code inside a line, and the lines between the parts.
    plate: Rgba,
    slit: Rgba,
    well: Rgba,
    lang: Rgba,
    /// By `Ink`: the rest, a keyword, a name, a text, a comment.
    code: [Rgba; 5],
}

impl Inks {
    pub fn of(p: &Palette) -> Self {
        let on = |c: Rgba| c.readable(&[p.well], 5.0);
        let code = [p.on_well, on(p.accent_fill), on(p.swirl[1]), on(p.swirl[2]), on(p.on_well_2)];
        Self { ink: p.ink, ink_2: p.ink_2, accent: p.accent, tint: faded_rgba(p.accent_fill, 0.3), plate: p.plate, slit: p.slit, well: p.well, lang: p.on_well_2, code }
    }
}

/// `id` is the exchange, `copied` the block of it that was just copied.
pub fn blocks<'a, Message: Clone + 'a>(c: &Inks, blocks: &[Block], id: usize, copied: Option<usize>, on: fn(Touch) -> Message) -> Element<'a, Message> {
    let part = |(i, block): (usize, &Block)| match block {
        Block::Code { lang, code } => {
            let run = md::runs(lang).then(|| act(c.code[1], "run", on(Touch::Hand(Hand::Run(id, i)))));
            let copy = act(c.code[1], if copied == Some(i) { "copied" } else { "copy" }, on(Touch::Copy(id, Some(i))));
            let head = row![mono(lang.clone(), LANG, ink(c.lang)).width(Length::Fill), run, copy].spacing(14.0).align_y(iced::Alignment::Center);
            well(c, Some(head.padding(Padding { top: 6.0, right: 12.0, bottom: 0.0, left: 12.0 }).height(30.0).into()), code, false)
        }
        other => block_(c, other, c.ink, on),
    };
    Column::with_children(blocks.iter().enumerate().map(part)).spacing(GAP).width(Length::Fill).into()
}

/// A word that acts, without anything behind it.
pub fn act<'a, Message: Clone + 'a>(color: Rgba, word: &'static str, message: Message) -> Element<'a, Message> {
    Face::new(words(word.into(), type_::LETTERING, ACT, ink(color))).on_press(Some(message)).into()
}

fn block_<'a, Message: Clone + 'a>(c: &Inks, block: &Block, color: Rgba, on: fn(Touch) -> Message) -> Element<'a, Message> {
    let inner = |blocks: &[Block], color| Column::with_children(blocks.iter().map(|b| block_(c, b, color, on))).spacing(GAP).width(Length::Fill);
    match block {
        Block::Heading(level, words) => {
            let (size, height) = if *level == 1 { LARGE } else { type_::HEAD };
            let head = Span::new(words.clone()).color(ink(c.ink));
            container(passage(c, vec![head], Font::with_name(type_::LETTERING), (size, height), Wrapping::WordOrGlyph)).padding(Padding::ZERO.top(4.0)).into()
        }
        Block::Text(spans) => line(c, spans, type_::BODY, (color, color), on).into(),
        // Inside another block it has no buttons: they are found by their place.
        Block::Code { code, .. } => well(c, None, code, false),
        Block::List { start, items } => {
            let item = |(i, blocks): (usize, &Vec<Block>)| {
                let mark: Element<'a, Message> = match start {
                    Some(first) => {
                        let bold = Font { weight: Weight::Semibold, ..Font::with_name(type_::TEXT) };
                        let number = words((first + i as u64).to_string(), type_::TEXT, type_::BODY, ink(c.accent)).font(bold);
                        container(number).padding(Padding::ZERO.left(3.0)).into()
                    }
                    None => container(filled(c.accent, BULLET / 2.0).width(BULLET).height(BULLET)).padding(Padding::ZERO.left(4.0).top(8.0)).into(),
                };
                row![container(mark).width(INDENT), inner(blocks, color)].into()
            };
            Column::with_children(items.iter().enumerate().map(item)).spacing(ITEMS).into()
        }
        Block::Quote(blocks) => {
            let words = container(inner(blocks, c.ink_2)).padding(Padding { top: 2.0, right: 0.0, bottom: 2.0, left: 16.0 });
            row![Rail(ink(c.accent)), words].into()
        }
        Block::Table { head, rows } => {
            let cells = |cells: &[md::Line], size, color| {
                let cell = |spans: &md::Line| container(line(c, spans, size, (color, color), on)).padding(Padding { top: 3.0, right: 8.0, bottom: 5.0, left: 0.0 }).width(Length::FillPortion(1)).into();
                Row::with_children(cells.iter().map(cell)).into()
            };
            let head = cells(head, (type_::SMALL.0, type_::BODY.1), c.ink_2);
            Column::with_children(std::iter::once(head).chain(rows.iter().map(|row| cells(row, type_::BODY, color)))).into()
        }
        Block::Rule => container(filled(c.slit, 0.0).width(Length::Fill).height(2.0)).padding([6.0, 0.0]).into(),
    }
}

fn filled<'a, Message: 'a>(color: Rgba, radius: f32) -> iced::widget::Container<'a, Message> {
    let (color, border) = (ink(color), Border { radius: radius.into(), ..Border::default() });
    container(Space::new()).style(move |_| container::Style { background: Some(color.into()), border, ..Default::default() })
}

/// `code`: of the letters of code, which stand on the plate's color.
pub fn line<'a, Message: 'a>(c: &Inks, spans: &[md::Span], at: (f32, f32), (color, code): (Rgba, Rgba), on: fn(Touch) -> Message) -> Passage<'a, Message> {
    let mut out: Vec<Span<'a, String>> = Vec::with_capacity(spans.len());
    for s in spans {
        let color = ink(if s.link.is_some() { c.accent } else if s.code { code } else { color });
        let span = Span::new(s.text.clone()).color(color).link_maybe(s.link.clone()).underline(s.link.is_some());
        if s.code {
            // Two pixels of its line are left free above and below.
            let round = Border { radius: size::CELL.into(), ..Border::default() };
            let beside = || Span::new(PAD).font(Font::MONOSPACE).size(BESIDE / 0.6);
            let code = span.font(Font::MONOSPACE).size(type_::CODE.0).background(ink(c.plate)).border(round).padding(Padding { top: -1.0, right: BESIDE, bottom: -1.0, left: BESIDE });
            out.extend([beside(), code, beside()]);
        } else if s.strong {
            out.push(span.font(Font { weight: Weight::Semibold, ..Font::with_name(type_::TEXT) }));
        } else {
            out.push(span);
        }
    }
    let on_link = Box::new(move |url| on(Touch::Link(url)));
    Passage { width: Length::Fill, on_link: Some(on_link), ..passage(c, out, Font::with_name(type_::TEXT), at, Wrapping::WordOrGlyph) }
}

fn passage<'a, Message>(c: &Inks, spans: Vec<Span<'a, String>>, font: Font, size: (f32, f32), wrapping: Wrapping) -> Passage<'a, Message> {
    Passage { spans, font, size, wrapping, width: Length::Shrink, tint: ink(c.tint), on_plate: false, on_link: None }
}

/// Text on the dark ground of code.
fn on_dark<'a, Message>(c: &Inks, spans: Vec<Span<'a, String>>, wrapping: Wrapping) -> Passage<'a, Message> {
    Passage { tint: ink(faded_rgba(c.code[Ink::Word as usize], 0.4)), ..passage(c, spans, Font::MONOSPACE, LINE, wrapping) }
}

fn mono<'a>(words: String, (size, height): (f32, f32), color: Color) -> iced::widget::Text<'a> {
    iced::widget::text(words).font(Font::MONOSPACE).size(size).line_height(LineHeight::Absolute(height.into())).wrapping(Wrapping::None).color(color)
}

/// Code on its dark ground, a widget for each line. `whole`: a long line
/// breaks, so that all of it is in sight.
pub fn well<'a, Message: 'a>(c: &Inks, head: Option<Element<'a, Message>>, code: &str, whole: bool) -> Element<'a, Message> {
    let line = |words: &str| {
        let spans = md::lights(words).into_iter().map(|(ink_, part)| Span::new(part.to_string()).color(ink(c.code[ink_ as usize]))).collect();
        let wrap = if whole { Wrapping::Glyph } else { Wrapping::None };
        container(on_dark(c, spans, wrap)).height(if whole && !words.is_empty() { Length::Shrink } else { LINE.1.into() }).into()
    };
    // The monospace sits 1px lower here than in the browser.
    let lines = container(Column::with_children(code.lines().map(line))).padding(Padding { top: 7.0, right: 12.0, bottom: 11.0, left: 12.0 });
    let lines: Element<'a, Message> = match whole {
        true => lines.into(),
        false => scrollable(lines).direction(Direction::Horizontal(Scrollbar::hidden())).width(Length::Fill).into(),
    };
    on_well(c, column![head, lines])
}

/// What a program printed: one text, however long.
pub fn printed<'a, Message: 'a>(c: &Inks, said: &str) -> Element<'a, Message> {
    let said = Span::new(said.to_string()).color(ink(c.code[Ink::Plain as usize]));
    let said = on_dark(c, vec![said], Wrapping::WordOrGlyph);
    on_well(c, container(said).padding(Padding { top: 8.0, right: 12.0, bottom: 10.0, left: 12.0 }))
}

fn on_well<'a, Message: 'a>(c: &Inks, what: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let (well, border) = (ink(c.well), Border { radius: size::CELL.into(), ..Border::default() });
    container(what).width(Length::Fill).style(move |_| container::Style { background: Some(well.into()), border, ..Default::default() }).into()
}

/// A scrollable that is held to its end while it grows, until somebody
/// scrolls up; back at the end it is held again.
pub struct Follow<'a, Message>(pub Element<'a, Message>);

struct Probe {
    to_end: bool,
    at_end: bool,
}

impl Operation for Probe {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(&mut self, _id: Option<&iced::widget::Id>, bounds: Rectangle, content: Rectangle, translation: Vector, state: &mut dyn Scrollable) {
        if self.to_end {
            state.snap_to(RelativeOffset { x: None, y: Some(1.0) });
        }
        self.at_end = content.height - bounds.height - translation.y < 1.0;
    }
}

impl<Message> Follow<'_, Message> {
    fn probe(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, to_end: bool) -> bool {
        let mut probe = Probe { to_end, at_end: true };
        self.0.as_widget_mut().operate(&mut tree.children[0], layout, renderer, &mut probe);
        probe.at_end
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Follow<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<bool>()
    }

    /// Whether it is at its end.
    fn state(&self) -> tree::State {
        tree::State::new(true)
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
        let node = self.0.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        if *tree.state.downcast_ref::<bool>() {
            self.probe(tree, Layout::new(&node), renderer, true);
        }
        node
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.0.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
        *tree.state.downcast_mut::<bool>() = self.probe(tree, layout, renderer, false);
    }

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
        *tree.state.downcast_mut::<bool>() = self.probe(tree, layout, renderer, false);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.0.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.0.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }
}

impl<'a, Message: 'a> From<Follow<'a, Message>> for Element<'a, Message> {
    fn from(follow: Follow<'a, Message>) -> Self {
        Element::new(follow)
    }
}
