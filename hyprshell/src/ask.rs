//! What hangs in the ask panel: the questions to pick from, the thread and
//! the field. `side.rs` slides each of them and draws the frame over them.

use crate::face::Face;
use crate::lettering::{chip, faded, ink, words};
use crate::plate::Plate;
use hyprshell_core::Rgba;
use hyprshell_core::ask::{Exchange, QUESTIONS, Status};
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{AskView, SideView};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::scrollable::{self, Direction, Rail, Scrollbar, Scroller};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Column, Space, container, row, shader, stack, text, text_input};
use iced::{Background, Border, Color, Element, Font, Length, Padding};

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
    Type(String),
    Pick(&'static str),
    Send,
}

/// Everything starts right of the slits.
const LEFT: f32 = 32.0;
const CAPTION: (f32, f32) = (136.0, 24.0);
/// The questions' plate and what it stands under.
const QUESTIONS_Y: f32 = 33.0;
const ROW: f32 = 32.0;
const PAD: f32 = 8.0;
const FIELD_H: f32 = 52.0;
const INPUT_H: f32 = 44.0;
/// Between two messages.
const GAP: f32 = 12.0;
const RING: f32 = 3.0;
/// Plate slots: the frame has 10; every message has one from 40.
const CAPTION_SLOT: u32 = 20;
const ROW_SLOT: u32 = 21;
const SEND_SLOT: u32 = 30;
const RING_SLOT: u32 = 31;
const MESSAGE_SLOT: u32 = 40;

/// Top and bottom of the thread in a body of this height.
pub fn thread(h: f32) -> (f32, f32) {
    (QUESTIONS_Y + 2.0 * PAD + ROW * QUESTIONS.len() as f32, h - FIELD_H)
}

/// The parts of the body in the order of `v.plates`, each with its top.
pub fn plates<'a, Message: Clone + 'a>(v: &SideView, a: &AskView, w: f32, h: f32, on: fn(Touch) -> Message) -> [(f32, Element<'a, Message>); 4] {
    let p = &v.palette;
    // How far control `i` of plate `n` still has to drop.
    let drop = |n: usize, i: usize| v.plates.get(n).and_then(|plate| plate.rows.get(i)).copied().unwrap_or(0.0);

    // iced has no letter spacing: one widget per letter.
    let letters = "PICK A QUESTION".chars().map(|c| words(c.to_string(), type_::TEXT, type_::CAPTION, ink(p.on_swirl_3)).into());
    let caption = container(iced::widget::Row::with_children(letters).spacing(0.6)).padding(Padding::ZERO.left(12.0).top(1.0));
    let caption = Face::new(caption.width(CAPTION.0).height(CAPTION.1)).plate(chip(CAPTION_SLOT, p.swirl[2])).drop(drop(0, 0));

    let (top, bottom) = thread(h);
    let questions = QUESTIONS.into_iter().enumerate().map(|(i, question)| {
        let row = container(words(question.into(), type_::TEXT, type_::OPTION, ink(p.ink))).padding(Padding::ZERO.left(12.0));
        let row = Face::new(row.width(w - LEFT - PAD).center_y(ROW)).hover(chip(ROW_SLOT + i as u32, p.plate_hi));
        row.on_press(Some(on(Touch::Pick(question)))).drop(drop(1, i)).into()
    });
    let questions = container(Column::with_children(questions)).padding(Padding { top: PAD, right: PAD, bottom: PAD, left: LEFT });
    let questions = Face::new(questions.width(w).height(top - QUESTIONS_Y)).plate(hung(0, p));

    [
        (0.0, container(caption).padding(Padding::ZERO.left(LEFT).top(1.0)).into()),
        (QUESTIONS_Y, questions.into()),
        (top, messages(p, &a.thread, w, bottom - top)),
        (bottom, field(p, a, drop(3, 0), w, on)),
    ]
}

fn messages<'a, Message: Clone + 'a>(p: &Palette, thread: &[Exchange], w: f32, h: f32) -> Element<'a, Message> {
    let inner = w - 20.0;
    let mut column = Column::new().spacing(GAP).padding(Padding { top: 14.0, right: 4.0, bottom: 14.0, left: 16.0 }).width(w);
    for (i, e) in thread.iter().enumerate() {
        let asked = wrapped(e.question.clone(), type_::BODY, p.on_swirl_2);
        let asked = container(asked).padding(Padding { top: 6.0, right: 16.0, bottom: 7.0, left: 16.0 }).max_width(inner * 0.88);
        let asked = Face::new(asked).plate(chip(MESSAGE_SLOT + i as u32, p.swirl[1]));
        column = column.push(container(asked).width(Length::Fill).align_x(Horizontal::Right));
        if e.loading() {
            column = column.push(words("loading".into(), type_::DOTS, type_::QUIET, ink(p.ink_2)));
        }
        if !e.answer.is_empty() {
            column = column.push(container(wrapped(e.answer.clone(), type_::BODY, p.ink)).max_width(inner * 0.96));
        }
        if let Status::Failed(error) = &e.status {
            column = column.push(wrapped(error.to_string(), type_::SMALL, p.ink_2));
        }
    }
    let slit = ink(p.slit);
    let none = Background::Color(Color::TRANSPARENT);
    let rail = move |background| Rail { background: None, border: Border::default(), scroller: Scroller { background, border: Border::default() } };
    // Held to its end: a piece that arrives is in sight.
    iced::widget::scrollable(column)
        .direction(Direction::Vertical(Scrollbar::new().width(4).scroller_width(4)))
        .anchor_bottom()
        .id(THREAD)
        .width(w)
        .height(h.max(0.0))
        .style(move |theme, status| scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail(Background::Color(slit)),
            horizontal_rail: rail(none),
            gap: None,
            ..scrollable::default(theme, status)
        })
        .into()
}

fn field<'a, Message: Clone + 'a>(p: &Palette, a: &AskView, drop: f32, w: f32, on: fn(Touch) -> Message) -> Element<'a, Message> {
    let (value, selection) = (ink(p.ink), faded(p.accent_fill, 0.3));
    let input = text_input("", &a.field)
        .id(FIELD)
        .on_input(move |typed| on(Touch::Type(typed)))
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
    let quiet = a.field.is_empty().then(|| {
        // The dots sit 1px higher here than in the browser.
        container(words("ask anything".into(), type_::DOTS, (type_::QUIET.0, INPUT_H), ink(p.ink_2))).padding(Padding::ZERO.left(12.0).top(1.0))
    });
    // The field has the keyboard for as long as the panel is open.
    let ring = shader(Plate { ring: RING, ..chip(RING_SLOT, p.accent) });
    let whole = stack![
        Space::new().width(Length::Fill).height(INPUT_H),
        held(quiet),
        input,
        ring.width(Length::Fill).height(INPUT_H),
    ];
    let send = a.send.then(|| {
        let send = words("send".into(), type_::LETTERING, type_::MENU_SM, ink(p.accent));
        container(Face::new(send).hover(chip(SEND_SLOT, p.plate_hi)).on_press(Some(on(Touch::Send)))).padding(Padding::ZERO.left(GAP))
    });
    let line = Face::new(row![whole, held(send)].align_y(Vertical::Center)).drop(drop);
    let line = container(line).padding(Padding { top: 0.0, right: 16.0, bottom: 0.0, left: LEFT }).width(w).center_y(FIELD_H);
    Face::new(line).plate(hung(1, p)).into()
}

/// A plate that hangs off the frame on its left.
fn hung(slot: u32, p: &Palette) -> Plate {
    let (big, none, s) = ([size::CORNER_X, size::CORNER_Y], [0.0; 2], size::SPACE_1);
    Plate { radii: [none, big, big, none], slits: [[10.0, s], [22.0, s]], ..chip(slot, p.plate) }
}

fn wrapped<'a>(words: String, (size, height): (f32, f32), color: Rgba) -> iced::widget::Text<'a> {
    text(words)
        .font(Font::with_name(type_::TEXT))
        .size(size)
        .line_height(LineHeight::Absolute(height.into()))
        .wrapping(Wrapping::WordOrGlyph)
        .color(ink(color))
}

/// A part that may be absent, keeping its place among its siblings: the
/// field must not lose its focus when something before it comes or goes.
fn held<'a, Message: 'a>(part: Option<impl Into<Element<'a, Message>>>) -> Element<'a, Message> {
    part.map_or_else(|| Space::new().into(), Into::into)
}
