//! What hangs in the ask panel: `chats` and `new`, the questions to pick
//! from, the thread, and the field with the two buttons under it. `side.rs`
//! slides each of them and draws the frame over them; the lists that lie over
//! all of it are `ask_lists.rs`, an answer is `answer.rs`.

use crate::answer::{self, Follow, Inks};
use crate::face::Face;
use crate::icons;
use crate::lettering::{chip, faded, icon, ink, known_width, words};
use crate::passage::{Marker, Passage};
use crate::plate::Plate;
use hyprshell_core::Rgba;
use hyprshell_core::ask::md;
use hyprshell_core::ask::{Did, Hand, Icon, List, MenuView, QUESTIONS, Verdict};
use hyprshell_core::notify::fit;
use hyprshell_core::snip::Frame;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{AskView, ExchangeView, PermitView, SideView};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::scrollable::{self, Direction, Rail, Scrollbar, Scroller};
use iced::widget::text::LineHeight;
use iced::widget::{Column, Space, column, container, image, row, shader, stack, text_input};
use iced::{Background, Border, Color, Element, Font, Length, Padding};
use std::cell::RefCell;
use std::sync::{Arc, Weak};

/// The widget to focus as soon as the surface opens.
pub const FIELD: &str = "ask";
/// The thread, which the arrows scroll by this much.
pub const THREAD: &str = "thread";
pub const SCROLL: f32 = 2.0 * type_::BODY.1;
/// Page up and down: about half of what is in sight.
pub const PAGE: f32 = 8.0 * SCROLL;

/// What a hand does here.
#[derive(Clone, Debug)]
pub enum Touch {
    Hand(Hand),
    /// `copy`: an answer, or one of its blocks.
    Copy(usize, Option<usize>),
    /// A link in an answer.
    Link(String),
    /// A picture in an exchange, by the line it belongs to.
    Picture(usize, usize),
}

/// Everything starts right of the slits.
pub const LEFT: f32 = 32.0;
const TOP_H: f32 = 34.0;
/// The questions' plate and what it stands under.
const QUESTIONS_Y: f32 = 81.0;
const CAPTION_Y: f32 = 49.0;
const ROW: f32 = 32.0;
const PAD: f32 = 8.0;
/// The field's plate: the field, and under it the two buttons.
pub const FIELD_H: f32 = 86.0;
const INPUT_H: f32 = 44.0;
const CELL_H: f32 = 28.0;
/// Between two messages.
const GAP: f32 = 12.0;
/// As wide as an answer is.
const INNER: f32 = 340.0;
const RING: f32 = 3.0;
const SM: (f32, f32) = (20.0, 30.0);
/// Plate slots: the frame has 10 and 11, the lists have 50 to 69; every
/// message has one from 100, and what waits for a yes from 5000.
const CAPTION_SLOT: u32 = 20;
const ROW_SLOT: u32 = 21;
const WORD_SLOT: u32 = 30;
const RING_SLOT: u32 = 40;
const CELL_SLOT: u32 = 41;
const MESSAGE_SLOT: u32 = 100;
const PERMIT_SLOT: u32 = 5000;

/// Top and bottom of the thread in a body of this height.
pub fn thread(h: f32, talks: bool) -> (f32, f32) {
    let top = if talks { TOP_H } else { QUESTIONS_Y + 2.0 * PAD + ROW * QUESTIONS.len() as f32 };
    (top, h - FIELD_H)
}

/// The parts of the body in the order of `v.plates`, each with its top.
pub fn plates<'a, Message: Clone + 'a>(v: &SideView, a: &AskView, w: f32, h: f32, on: fn(Touch) -> Message) -> [(f32, Element<'a, Message>); 5] {
    let p = &v.palette;
    // How far control `i` of plate `n` still has to drop.
    let drop = |n: usize, i: usize| v.plates.get(n).and_then(|plate| plate.rows.get(i)).copied().unwrap_or(0.0);
    let hand = move |hand| on(Touch::Hand(hand));
    let talks = !a.thread.is_empty();

    let word = |i: usize, name, hand_: Hand| word(p, WORD_SLOT + i as u32, name, SM, [0.0, 4.0], hand(hand_)).drop(drop(0, i));
    let title = a.title.as_ref().map(|t| {
        let t: String = t.chars().take(60).collect();
        fit(&t, 156.0, 1, "…", |s| known_width(s, type_::TEXT, type_::SMALL.0)).pop().unwrap_or_default()
    });
    let title = container(words(title.unwrap_or_default(), type_::TEXT, type_::SMALL, ink(p.ink_2))).center_x(Length::Fill);
    let top = row![word(0, "chats", Hand::Open(List::Chats)), title, word(1, "new", Hand::New)].spacing(GAP).align_y(Vertical::Center);
    let top = container(top.padding(Padding { top: 0.0, right: PAD, bottom: 0.0, left: 30.0 }).width(w).height(TOP_H));

    let (from, to) = thread(h, talks);
    let caption: Element<'a, Message> = match talks {
        true => Space::new().into(),
        false => container(caption(p, CAPTION_SLOT, "pick a question").drop(drop(1, 0))).padding(Padding::ZERO.left(LEFT)).into(),
    };
    let questions: Element<'a, Message> = if talks { Space::new().into() } else {
        let questions = QUESTIONS.into_iter().enumerate().map(|(i, question)| {
            let row = container(words(question.into(), type_::TEXT, type_::OPTION, ink(p.ink))).padding(Padding::ZERO.left(12.0));
            let row = Face::new(row.width(w - LEFT - PAD).center_y(ROW)).hover(chip(ROW_SLOT + i as u32, p.plate_hi));
            row.on_press(Some(hand(Hand::Pick(i)))).drop(drop(2, i)).into()
        });
        let questions = container(Column::with_children(questions)).padding(Padding { top: PAD, right: PAD, bottom: PAD, left: LEFT });
        Face::new(questions.width(w).height(from - QUESTIONS_Y)).plate(hung(0, p)).into()
    };

    [
        (0.0, top.into()),
        (CAPTION_Y, caption),
        (QUESTIONS_Y, questions),
        (from, messages(p, a, w, to - from, on)),
        (to, field(p, a, drop(4, 0), w, on)),
    ]
}

/// Slate Grid sits 1px lower in iced than in the browser at most sizes: it is
/// raised by that. Measured against the reference.
pub fn raised<'a, Message: 'a>(said: &str, (size, height): (f32, f32), color: Color) -> iced::widget::Container<'a, Message> {
    let up = if (size, height) == type_::MENU_SM { 0.0 } else { 2.0 };
    container(words(said.into(), type_::LETTERING, (size, height - up), color)).height(height)
}

/// A word that acts and lights up under the pointer.
pub fn word<'a, Message: Clone + 'a>(p: &Palette, slot: u32, name: &str, size: (f32, f32), pad: [f32; 2], message: Message) -> Face<'a, Message> {
    let word = container(raised(name, size, ink(p.accent))).padding(pad);
    Face::new(word).hover(chip(slot, p.plate_hi)).on_press(Some(message))
}

fn caption<'a, Message: Clone + 'a>(p: &Palette, slot: u32, said: &str) -> Face<'a, Message> {
    // iced has no letter spacing: one widget per letter.
    let letters = said.to_uppercase().chars().map(|c| words(c.to_string(), type_::TEXT, type_::CAPTION, ink(p.on_swirl_3)).into()).collect::<Vec<_>>();
    let caption = container(iced::widget::Row::with_children(letters).spacing(0.6)).padding(Padding { top: 1.0, right: 12.6, bottom: 1.0, left: 12.0 });
    Face::new(caption).plate(chip(slot, p.swirl[2]))
}

fn messages<'a, Message: Clone + 'a>(p: &Palette, a: &AskView, w: f32, h: f32, on: fn(Touch) -> Message) -> Element<'a, Message> {
    let inks = Inks::of(p);
    HANDLES.with_borrow_mut(|known| known.retain(|(of, _)| of.strong_count() > 0));
    let said = a.thread.iter().enumerate().map(|(i, e)| exchange(p, &inks, i as u32, e, a.copied, on));
    let column = Column::with_children(said).spacing(GAP).padding(Padding { top: 14.0, right: 4.0, bottom: 14.0, left: 16.0 }).width(w);
    let slit = ink(p.slit);
    let none = Background::Color(Color::TRANSPARENT);
    let rail = move |background| Rail { background: None, border: Border::default(), scroller: Scroller { background, border: Border::default() } };
    let list = iced::widget::scrollable(Marker(column.into()))
        .direction(Direction::Vertical(Scrollbar::new().width(4).scroller_width(4)))
        .id(THREAD)
        .width(w)
        .height(h.max(0.0))
        .style(move |theme, status| scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail(Background::Color(slit)),
            horizontal_rail: rail(none),
            gap: None,
            ..scrollable::default(theme, status)
        });
    // A piece that arrives is in sight, unless somebody reads further up.
    Follow(list.into()).into()
}

fn exchange<'a, Message: Clone + 'a>(p: &Palette, inks: &Inks, nth: u32, e: &ExchangeView, copied: Option<(usize, Option<usize>)>, on: fn(Touch) -> Message) -> Element<'a, Message> {
    let hand = move |hand| on(Touch::Hand(hand));
    let copied = copied.filter(|(id, _)| *id == e.id).map(|(_, block)| block);
    let asked = answer::line(inks, &md::typed(&e.question), type_::BODY, (p.on_swirl_2, p.ink), on);
    let asked = container(Passage { width: Length::Shrink, on_plate: true, ..asked }).padding(Padding { top: 6.0, right: 16.0, bottom: 7.0, left: 16.0 });
    let asked = Face::new(asked.max_width(INNER * 0.88)).plate(chip(MESSAGE_SLOT + nth, p.swirl[1]));
    let mut column = Column::new().spacing(GAP).width(INNER).push(container(asked).width(Length::Fill).align_x(Horizontal::Right));
    if !e.did.is_empty() {
        let lines = e.did.iter().enumerate().map(|(i, d)| did(p, inks, d, hand(Hand::Unfold(e.id, i)), on(Touch::Picture(e.id, i))));
        column = column.push(Column::with_children(lines).spacing(GAP / 2.0));
    }
    if e.loading {
        column = column.push(words("loading".into(), type_::DOTS, type_::QUIET, ink(p.ink_2)));
    }
    if !e.blocks.is_empty() {
        let acts = e.last.then(|| {
            let copy = if copied == Some(None) { "copied" } else { "copy" };
            row![answer::act(p.accent, copy, on(Touch::Copy(e.id, None))), answer::act(p.accent, "again", hand(Hand::Again))].spacing(22.0)
        });
        column = column.push(column![answer::blocks(inks, &e.blocks, e.id, copied.flatten(), on), acts].spacing(answer::GAP));
    }
    if let Some(error) = &e.error {
        let error = [md::Span { text: error.clone(), ..Default::default() }];
        column = column.push(answer::line(inks, &error, type_::SMALL, (p.ink_2, p.ink_2), on));
    }
    for permit_ in &e.permits {
        column = column.push(permit(p, inks, permit_, hand));
    }
    column.into()
}

/// One quiet line for each thing that was done. A press shows all that came
/// back, on the ground of code, or the picture; a press on that opens it.
fn did<'a, Message: Clone + 'a>(p: &Palette, inks: &Inks, d: &Did, unfold: Message, open: Message) -> Element<'a, Message> {
    let sign = match d.icon {
        Icon::Tool => icons::TOOL,
        Icon::Bell => include_bytes!("../assets/icons/bell.svg"),
        Icon::Folder => icons::FOLDER,
        Icon::Keys => icons::KEYS,
        Icon::Look => icons::LOOK,
    };
    let cut = |words: &str, room: f32| {
        let words: String = words.chars().take(80).collect();
        fit(&words, room, 1, "…", |s| known_width(s, type_::TEXT, type_::SMALL.0)).pop().unwrap_or_default()
    };
    let came = cut(&d.came, INNER / 2.0);
    let what = cut(&d.what, INNER - 26.0 - GAP - known_width(&came, type_::TEXT, type_::SMALL.0));
    let quiet = |said: String| words(said, type_::TEXT, type_::SMALL, ink(p.ink_2));
    let line = row![container(icon(sign, 16.0, ink(p.accent))).width(26.0), quiet(what), Space::new().width(Length::Fill), quiet(came)].width(INNER).align_y(Vertical::Center);
    let line = Face::new(line).on_press((!d.full.is_empty() || d.picture.is_some()).then_some(unfold));
    match (d.open, &d.picture) {
        (true, Some(shown)) => {
            let frame = &shown.small.0;
            let (w, h) = (frame.width as f32, frame.height as f32);
            let scale = (INNER / w).min(INNER / h).min(1.0);
            let picture = image(handle(frame)).width(w * scale).height(h * scale).border_radius(size::CELL);
            column![line, Face::new(picture).on_press(Some(open))].spacing(PAD).into()
        }
        (true, None) if !d.full.is_empty() => column![line, answer::printed(inks, &d.full)].spacing(PAD).into(),
        // Folded, or its picture went with a restart.
        _ => line.into(),
    }
}

/// The one handle of a picture: made anew it would be uploaded anew with
/// every view. It goes with the first view after its picture has gone.
fn handle(frame: &Arc<Frame>) -> image::Handle {
    HANDLES.with_borrow_mut(|known| {
        if let Some((_, handle)) = known.iter().find(|(of, _)| std::ptr::eq(of.as_ptr(), Arc::as_ptr(frame))) {
            return handle.clone();
        }
        let handle = image::Handle::from_rgba(frame.width, frame.height, frame.rgba());
        known.push((Arc::downgrade(frame), handle.clone()));
        handle
    })
}

thread_local!(static HANDLES: RefCell<Vec<(Weak<Frame>, image::Handle)>> = const { RefCell::new(Vec::new()) });

/// What waits for a yes, in full, and the words that decide.
fn permit<'a, Message: Clone + 'a>(p: &Palette, inks: &Inks, v: &PermitView, hand: impl Fn(Hand) -> Message) -> Element<'a, Message> {
    let n = v.number as u32;
    let act = |i: u32, name, verdict| word(p, WORD_SLOT + 3 + i, name, (22.0, 30.0), [1.0, 4.0], hand(Hand::Permit(v.number, verdict)));
    let always = v.always.then(|| act(1, "always", Verdict::Always));
    let acts = row![act(0, v.yes, Verdict::Yes), always, act(2, "no", Verdict::No)].spacing(14.0);
    column![
        caption(p, PERMIT_SLOT + n, v.caption),
        // A name or a sentence is no command, and has none of its colors.
        if matches!(v.yes, "read" | "search" | "look") { answer::printed(inks, &v.shown) } else { answer::well(inks, None, &v.shown, true) },
        // The words start where the text above them does, not their light.
        container(iced::widget::pin(acts).x(-4.0)).padding(Padding::ZERO.top(3.0)).height(35.0),
    ]
    .spacing(6.0)
    .into()
}

fn field<'a, Message: Clone + 'a>(p: &Palette, a: &AskView, drop: f32, w: f32, on: fn(Touch) -> Message) -> Element<'a, Message> {
    let hand = move |hand| on(Touch::Hand(hand));
    let (value, selection) = (ink(p.ink), faded(p.accent_fill, 0.3));
    let input = text_input("", &a.field)
        .id(FIELD)
        .on_input(move |typed| hand(Hand::Type(typed)))
        .font(Font::with_name(type_::TEXT))
        .size(type_::OPTION.0)
        .line_height(LineHeight::Absolute(type_::OPTION.1.into()))
        .padding(Padding::from([(INPUT_H - type_::OPTION.1) / 2.0, 12.0]))
        .width(Length::Fill)
        // As in run: the plate shows through, and the selection is a tint.
        .style(move |_, _| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: value,
            placeholder: value,
            value,
            selection,
        });
    let quiet = (a.field.is_empty() && a.send.is_none()).then(|| {
        // The dots sit 1px higher here than in the browser.
        container(words("ask anything".into(), type_::DOTS, (type_::QUIET.0, INPUT_H), ink(p.ink_2))).padding(Padding::ZERO.left(12.0).top(1.0))
    });
    // The field has the keyboard for as long as no list does.
    let list = a.menu.as_ref().and_then(|(menu, _)| match menu {
        MenuView::Drop { list, .. } => Some(*list),
        MenuView::Chats { .. } => None,
    });
    let ring = (a.menu.is_none() || list == Some(List::Commands)).then(|| shader(ring(RING_SLOT, p)).width(Length::Fill).height(INPUT_H));
    let whole = stack![Space::new().width(Length::Fill).height(INPUT_H), held(quiet), input, held(ring)];
    let send = a.send.map(|name| container(word(p, WORD_SLOT + 2, name, type_::MENU_SM, [0.0, 0.0], hand(Hand::Send))).padding(Padding::ZERO.left(GAP)));
    let line = Face::new(row![whole, held(send)].align_y(Vertical::Center)).drop(drop);
    let line = container(line).padding(Padding::ZERO.right(PAD)).height(INPUT_H);

    let (name, effort) = &a.model;
    let name = fit(name, 160.0, 1, "…", |s| known_width(s, type_::TEXT, CELL.0)).pop().unwrap_or_default();
    let name = words(name, type_::TEXT, CELL, ink(p.ink));
    let effort = (!effort.is_empty()).then(|| words((*effort).into(), type_::TEXT, CELL, ink(p.ink_2)));
    let model = row![name, effort, icon(icons::UP, 14.0, ink(p.ink))];
    let tools = row![icon(icons::TOOL, 14.0, ink(p.ink)), words(a.tools.clone(), type_::TEXT, CELL, ink(p.ink))];
    let cell = |i: u32, what: iced::widget::Row<'a, Message>, open: bool, list: List| {
        let what = what.spacing(7.0).padding([0.0, 10.0]).height(CELL_H).align_y(Vertical::Center);
        let lit = cell_plate(CELL_SLOT + 2 * i + 1, p.plate_hi);
        Face::new(what).plate(cell_plate(CELL_SLOT + 2 * i, if open { p.plate_hi } else { p.ground })).hover(lit).on_press(Some(hand(Hand::Open(list))))
    };
    let low = row![cell(0, model, matches!(list, Some(List::Models | List::Efforts | List::More)), List::Models), cell(1, tools, list == Some(List::Tools), List::Tools)];
    let low = low.spacing(6.0).padding(Padding::ZERO.left(4.0).top(2.0));

    let all = column![line, low].padding(Padding { top: 4.0, right: PAD, bottom: PAD, left: LEFT }).width(w).height(FIELD_H);
    Face::new(all).plate(hung(1, p)).into()
}

pub const CELL: (f32, f32) = (16.0, 24.0);

/// The small square family.
pub fn cell_plate(slot: u32, color: Rgba) -> Plate {
    Plate { radii: [[size::CELL; 2]; 4], ..chip(slot, color) }
}

/// Around what has the keyboard.
pub fn ring(slot: u32, p: &Palette) -> Plate {
    Plate { ring: RING, ..chip(slot, p.accent) }
}

/// A plate that hangs off the frame on its left.
pub fn hung(slot: u32, p: &Palette) -> Plate {
    let (big, none, s) = ([size::CORNER_X, size::CORNER_Y], [0.0; 2], size::SPACE_1);
    Plate { radii: [none, big, big, none], slits: [[10.0, s], [22.0, s]], ..chip(slot, p.plate) }
}

/// A part that may be absent, keeping its place among its siblings: the
/// field must not lose its focus when something before it comes or goes.
pub fn held<'a, Message: 'a>(part: Option<impl Into<Element<'a, Message>>>) -> Element<'a, Message> {
    part.map_or_else(|| Space::new().into(), Into::into)
}
