//! What hangs in the ask panel: the questions to pick from, the thread and
//! the field. `side.rs` slides each of them and draws the frame over them.

use crate::plate::{Hover, Plate};
use hyprshell_core::Rgba;
use hyprshell_core::ask::{Exchange, QUESTIONS, Status};
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{AskView, SideView};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::scrollable::{self, Direction, Rail, Scrollbar, Scroller};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Column, Space, container, mouse_area, pin, row, shader, stack, text, text_input};
use iced::{Background, Border, Color, Element, Font, Length, Padding};

/// The widget to focus as soon as the surface opens.
pub const FIELD: &str = "ask";
/// The thread, which the arrows scroll by this much.
pub const THREAD: &str = "thread";
pub const SCROLL: f32 = 2.0 * type_::BODY.1;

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
const DROP: f32 = 14.0;
const CHIP: [[f32; 2]; 4] = [[size::CORNER_SM_X, size::CORNER_SM_Y]; 4];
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
    // How far control `i` of plate `n` still has to drop. One whose turn has
    // not come is not there.
    let drop = |n: usize, i: usize| v.plates.get(n).and_then(|plate| plate.rows.get(i)).copied().unwrap_or(0.0);

    let caption = held((drop(0, 0) < 1.0).then(|| {
        // iced has no letter spacing: one widget per letter.
        let letters = "PICK A QUESTION".chars().map(|c| line(c.to_string(), type_::TEXT, type_::CAPTION, p.on_swirl_3).into());
        let words = iced::widget::Row::with_children(letters).spacing(0.6);
        let chip = stack![
            shader(plate(CAPTION_SLOT, p.swirl[2], CHIP)).width(CAPTION.0).height(CAPTION.1),
            container(words).padding(Padding::ZERO.left(12.0).top(1.0)),
        ];
        pin(chip).x(LEFT).y(1.0 - DROP * drop(0, 0))
    }));

    let (top, bottom) = thread(h);
    let mut questions = stack![hung(0, p, w, top - QUESTIONS_Y)];
    for (i, question) in QUESTIONS.into_iter().enumerate() {
        let words = container(line(question, type_::TEXT, type_::OPTION, p.ink)).padding(Padding::ZERO.left(12.0)).center_y(ROW);
        let row = stack![shader(Hover(plate(ROW_SLOT + i as u32, p.plate_hi, CHIP))).width(w - LEFT - PAD).height(ROW), words];
        questions = questions.push(held((drop(1, i) < 1.0).then(|| {
            pin(mouse_area(row).on_press(on(Touch::Pick(question)))).x(LEFT).y(PAD + i as f32 * ROW - DROP * drop(1, i))
        })));
    }

    [
        (0.0, caption),
        (QUESTIONS_Y, questions.into()),
        (top, messages(p, &a.thread, w, bottom - top)),
        (bottom, field(p, a, drop(3, 0), w, on)),
    ]
}

fn messages<'a, Message: 'a>(p: &Palette, thread: &[Exchange], w: f32, h: f32) -> Element<'a, Message> {
    let inner = w - 20.0;
    let mut column = Column::new().spacing(GAP).padding(Padding { top: 14.0, right: 4.0, bottom: 14.0, left: 16.0 }).width(w);
    for (i, e) in thread.iter().enumerate() {
        let words = body(e.question.clone(), p.on_swirl_2);
        let words = container(words).padding(Padding { top: 6.0, right: 16.0, bottom: 7.0, left: 16.0 }).max_width(inner * 0.88);
        let chip = shader(plate(MESSAGE_SLOT + i as u32, p.swirl[1], CHIP)).width(Length::Fill).height(Length::Fill);
        column = column.push(container(stack![words].push_under(chip)).width(Length::Fill).align_x(Horizontal::Right));
        if e.loading() {
            column = column.push(line("loading", type_::DOTS, type_::QUIET, p.ink_2));
        }
        if !e.answer.is_empty() {
            column = column.push(container(body(e.answer.clone(), p.ink)).max_width(inner * 0.96));
        }
        if let Status::Failed(error) = &e.status {
            column = column.push(line(error.to_string(), type_::TEXT, type_::SMALL, p.ink_2).wrapping(Wrapping::WordOrGlyph));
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
    let there = if drop < 1.0 { 1.0 } else { 0.0 };
    let clear = |c: Rgba, alpha: f32| ink(Rgba { a: c.a * alpha, ..c });
    let (value, selection) = (clear(p.ink, there), clear(p.accent_fill, 0.3 * there));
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
        let words = line("ask anything", type_::DOTS, (type_::QUIET.0, INPUT_H), Rgba { a: p.ink_2.a * there, ..p.ink_2 });
        // The dots sit 1px higher here than in the browser.
        container(words.wrapping(Wrapping::None)).padding(Padding::ZERO.left(12.0).top(1.0))
    });
    // The field has the keyboard for as long as the panel is open.
    let ring = shader(Plate { ring: RING, ..plate(RING_SLOT, Rgba { a: p.accent.a * there, ..p.accent }, CHIP) });
    let whole = stack![
        Space::new().width(Length::Fill).height(INPUT_H),
        held(quiet),
        input,
        ring.width(Length::Fill).height(INPUT_H),
    ];
    let send = a.send.then(|| {
        let words = line("send", type_::LETTERING, type_::MENU_SM, p.accent).wrapping(Wrapping::None);
        let hover = shader(Hover(plate(SEND_SLOT, p.plate_hi, CHIP))).width(Length::Fill).height(Length::Fill);
        container(mouse_area(stack![words].push_under(hover)).on_press(on(Touch::Send))).padding(Padding::ZERO.left(GAP))
    });
    stack![
        hung(1, p, w, FIELD_H),
        pin(row![whole, held(send)].width(w - LEFT - 16.0).align_y(Vertical::Center)).x(LEFT).y((FIELD_H - INPUT_H) / 2.0 - DROP * drop),
    ]
    .into()
}

/// A plate that hangs off the frame on its left.
fn hung<'a, Message: 'a>(slot: u32, p: &Palette, w: f32, h: f32) -> Element<'a, Message> {
    let (big, none, s) = ([size::CORNER_X, size::CORNER_Y], [0.0; 2], size::SPACE_1);
    shader(Plate { slits: [[10.0, s], [22.0, s]], ..plate(slot, p.plate, [none, big, big, none]) }).width(w).height(h).into()
}

fn plate(slot: u32, color: Rgba, radii: [[f32; 2]; 4]) -> Plate {
    Plate { slot, color, radii, inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 }
}

fn body<'a>(words: String, color: Rgba) -> iced::widget::Text<'a> {
    line(words, type_::TEXT, type_::BODY, color).wrapping(Wrapping::WordOrGlyph)
}

fn line<'a>(words: impl text::IntoFragment<'a>, font: &'static str, (size, height): (f32, f32), color: Rgba) -> iced::widget::Text<'a> {
    text(words).font(Font::with_name(font)).size(size).line_height(LineHeight::Absolute(height.into())).color(ink(color))
}

/// A part that may be absent, keeping its place among its siblings: the
/// field must not lose its focus when something before it comes or goes.
fn held<'a, Message: 'a>(part: Option<impl Into<Element<'a, Message>>>) -> Element<'a, Message> {
    part.map_or_else(|| Space::new().into(), Into::into)
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}
