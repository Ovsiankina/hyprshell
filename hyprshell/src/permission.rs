//! The permission card: a program asks for more than you have. A frame with
//! the paint and the program's name hangs from the top edge, a plate with the
//! wish comes out from behind it, and one with the password from behind that,
//! each narrower than what holds it. The surface has the whole output: the
//! screen behind the card dims, and a press on it does nothing.
//!
//! `docs/design/reference/geometry/permission.txt` has the places.

use crate::face::Face;
use crate::lettering::{caption, chip, faded, faded_rgba, ink, known_width, words};
use crate::plate::Plate;
use crate::quads::{Quads, flare};
use crate::shapes::{self, slab};
use crate::sheet::{Type, fit, width};
use crate::swirl::Swirl;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::polkit::{AuthView, Hand};
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::advanced::text::{self, Paragraph as _};
use iced::font::Weight;
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Space, container, pin, shader, stack};
use iced::{Element, Font, Size};
use std::cell::RefCell;

type Paragraph = <iced::Renderer as text::Renderer>::Paragraph;

/// The frame, the plate with the wish and the one with the password. The
/// second is as high as its lines.
const FRAME: (f32, f32) = (680.0, 104.0);
const WISH: f32 = 632.0;
const ANSWER: (f32, f32) = (584.0, 78.0);
/// Between two of them, and the line in it: so far above the lower one.
const GAP: f32 = 9.0;
const LINE: (f32, f32) = (6.0, 3.0);
const PAINT: (f32, f32) = (656.0, 46.0);
const SEED: f32 = 33.0;
const UNITS: f32 = 54.0;
/// The captions, from the frame's sides and top.
const CAPTION: (f32, f32) = (26.0, 9.0);
/// The name, and what stands beside it.
const NAME: (f32, f32) = (26.0, 54.0);
const FROM: f32 = 65.0;
const TILE: f32 = 56.0;
const INSET: f32 = 18.0;
/// The words of the wish: where they start, and how wide they may be.
const WORDS: (f32, f32) = (92.0, 514.0);
/// The field, in its plate.
const FIELD: (f32, f32) = (14.0, 6.0);
/// The two words: their room left and right, their height, the gap before
/// each, and what is free behind the last.
const PAD: f32 = 8.0;
const WORD: (f32, f32) = (19.0, 38.0);
const BESIDE: f32 = 10.0;
const END: f32 = 22.0;
/// A control drops this far into place.
const DROP: f32 = 14.0;
/// Slate Grid at 30px sits 1px lower in iced than in the browser.
const RAISE: f32 = 1.0;

const WANT: Type = (Font::with_name(type_::TEXT), (26.0, 32.0));
const SMALL: Type = (Font::with_name(type_::TEXT), type_::SMALL);
const CAPS: Type = (Font::with_name(type_::TEXT), type_::CAPTION);

pub fn view<'a, Message: Clone + 'a>(v: &AuthView, on: fn(Hand) -> Message) -> Element<'a, Message> {
    let (p, a, says) = (&v.palette, v.parts, &v.says);
    let (w, h) = (v.size.0 as f32, v.size.1 as f32);
    let left = |width: f32| ((w - width) / 2.0).round();
    let (room, lines) = balance(&says.want);
    // One line and the action under it are lower than the tile: what is left
    // is shared by both.
    let words_h = WANT.1.1 * lines + SMALL.1.1;
    let spare = (TILE - words_h).max(0.0);
    let wish_h = words_h + spare + 2.0 * INSET;
    // Where each part is home. Away, it is behind what it hangs from, and goes
    // where that goes: neither plate is ever seen hanging from nothing.
    let (wish_y, answer_y) = (FRAME.1 + GAP, FRAME.1 + GAP + wish_h + GAP);
    let top = -a.frame * FRAME.1;
    let wish_top = wish_y + top - a.wish * (wish_h + GAP);
    let answer_top = answer_y + wish_top - wish_y - a.answer * (ANSWER.1 + GAP);
    let (top, wish_top, answer_top) = (top.round(), wish_top.round(), answer_top.round());

    let answer = plate(2, ANSWER, p);
    let button = |text: &'static str, slot, away: f32, hand: Hand| {
        let width = known_width(text, type_::LETTERING, type_::MENU_SM.0) + 2.0 * PAD;
        let word = container(words(text.into(), type_::LETTERING, type_::MENU_SM, faded(p.accent, 1.0 - away))).center_x(width).center_y(WORD.1);
        (width, Face::new(word).hover(chip(slot, p.plate_hi)).on_press(Some(on(hand)).filter(|_| v.open)).drop(away))
    };
    let (allow_w, allow) = button("allow", 5, a.allow, Hand::Submit);
    let (cancel_w, cancel) = button("cancel", 4, a.cancel, Hand::Cancel);
    let allow_x = ANSWER.0 - END - allow_w;
    let cancel_x = allow_x - BESIDE - cancel_w;
    let field_w = cancel_x - BESIDE - FIELD.0;
    let fits = shapes::fit(field_w);
    // Cut 6px into the field, so a row that was shifted ends there. The caret
    // after a full row stands a little beyond its end.
    let (inner, inner_w) = (FIELD.0 + 6.0, field_w);
    let empty = v.shapes.is_empty() && v.broken.is_empty() && !says.checking;
    let placeholder = fit(&says.placeholder, (Font::with_name(type_::DOTS), type_::QUIET), inner_w - 30.0);
    let field = shapes::field(&v.shapes, fits, empty.then_some(placeholder.as_str()), v.open && !says.checking, inner_w, p, 1.0 - a.field);
    let answer = stack![
        Space::new().width(ANSWER.0).height(ANSWER.1),
        answer,
        pin(field).x(inner).y(FIELD.1 - DROP * a.field),
        pin(cancel).x(cancel_x).y(WORD.0),
        pin(allow).x(allow_x).y(WORD.0),
    ];
    // Shapes that break up do so where they stood: nothing here moves.
    let broken = shapes::broken(&v.broken, fits, inner_w, p);

    let letter = says.title.chars().next().map(String::from).unwrap_or_default();
    let bold = Font { weight: Weight::Semibold, ..WANT.0 };
    let letter = iced::widget::text(letter).font(bold).size(36.0).line_height(LineHeight::Absolute(TILE.into())).color(ink(p.ink));
    let tile = Face::new(container(letter).center_x(TILE).height(TILE)).plate(Plate { radii: [[4.0; 2]; 4], ..chip(3, p.slit) });
    let want = iced::widget::text(says.want.clone())
        .font(WANT.0)
        .size(WANT.1.0)
        .line_height(LineHeight::Absolute(WANT.1.1.into()))
        .wrapping(Wrapping::WordOrGlyph)
        .width(room)
        .color(ink(p.ink));
    // Whose password it is stays whole, whatever the action is called.
    let whose = format!(", as {}", says.user);
    let act = fit(&says.action, SMALL, WORDS.1 - width(&whose, SMALL)) + &whose;
    let mut act = Face::new(words(act, type_::TEXT, type_::SMALL, ink(p.ink_2)));
    if says.others {
        act = act.hover(chip(6, p.plate_hi)).on_press(Some(on(Hand::Next)).filter(|_| v.open));
    }
    let wish = stack![
        Space::new().width(WISH).height(wish_h),
        plate(1, (WISH, wish_h), p),
        pin(tile).x(INSET).y(((wish_h - TILE) / 2.0).round()),
        pin(want).x(WORDS.0).y(INSET + spare / 4.0),
        pin(act).x(WORDS.0).y(INSET + WANT.1.1 * lines + spare * 0.75),
    ];

    let screen = v.swirl == SwirlMode::Screen;
    let paint = Swirl {
        slot: 0,
        phase: v.phase + if screen { 31.0 } else { SEED },
        // The pattern belongs to the frame, or to the whole output.
        origin: if screen { [0.0; 2] } else { [-left(FRAME.0), -top] },
        eye: if screen { [w / 2.0, h / 2.0] } else { [FRAME.0 * 0.3, FRAME.1 * 0.3] },
        diagonal: w.hypot(h),
        units: UNITS,
        radii: [[0.0; 2]; 4],
        inset: [0.0, a.paint * PAINT.0, 0.0, a.over * PAINT.0],
        inks: p.swirl,
        dim: p.swirl_dim,
        half: screen,
    };
    let title = words(says.title.clone(), type_::LETTERING, type_::TITLE, faded(p.ink, 1.0 - a.title));
    let title_w = known_width(&says.title, type_::LETTERING, type_::TITLE.0);
    let from = words(says.from.clone(), type_::TEXT, type_::SMALL, ink(p.ink_2));
    let ears = flare(size::CORNER_X, size::CORNER_X + FRAME.0, size::CORNER_Y, ink(p.plate));
    let mut frame = stack![
        Space::new().width(FRAME.0 + 2.0 * size::CORNER_X).height(FRAME.1),
        Quads { size: Size::new(FRAME.0 + 2.0 * size::CORNER_X, size::CORNER_Y), shapes: ears },
        pin(plate(0, FRAME, p)).x(size::CORNER_X),
        pin(shader(paint.cut(Kind::Slash, End::Right)).width(PAINT.0).height(PAINT.1)).x(size::CORNER_X + 12.0),
        pin(title).x(size::CORNER_X + NAME.0).y(NAME.1 - RAISE),
        pin(from).x(size::CORNER_X + NAME.0 + title_w + 16.0).y(FROM),
    ];
    // The letters of a caption stand 0.6 further apart than they are measured.
    let caps = |text: &str| 24.0 + width(&text.to_uppercase(), CAPS) + 0.6 * text.chars().count() as f32;
    let mut free = FRAME.0 - 2.0 * CAPTION.0;
    if says.waiting > 0 {
        let more = format!("{} more waiting", says.waiting);
        let wide = caps(&more);
        frame = frame.push(pin(caption(&more, 8, p)).x(size::CORNER_X + FRAME.0 - CAPTION.0 - wide).y(CAPTION.1));
        free -= wide + 16.0;
    }
    if !says.warn.is_empty() {
        let warn = says.warn.to_uppercase();
        let warn = fit(&warn, CAPS, free - 24.0 - 0.6 * warn.chars().count() as f32);
        frame = frame.push(pin(caption(&warn, 7, p)).x(size::CORNER_X + CAPTION.0).y(CAPTION.1));
    }

    let line = |width: f32| slab(p.plate, width, LINE.1);
    // What hangs off a plate passes behind it: the frame is drawn last.
    stack![
        slab(faded_rgba(p.scrim, 1.0 - a.scrim), w, h),
        pin(line(ANSWER.0)).x(left(ANSWER.0)).y(answer_top - LINE.0),
        pin(answer).x(left(ANSWER.0)).y(answer_top),
        pin(broken).x(left(ANSWER.0) + inner).y(answer_y + FIELD.1),
        pin(line(WISH)).x(left(WISH)).y(wish_top - LINE.0),
        pin(wish).x(left(WISH)).y(wish_top),
        pin(frame).x(left(FRAME.0) - size::CORNER_X).y(top),
    ]
    .into()
}

fn plate<Message>(slot: u32, (w, h): (f32, f32), p: &Palette) -> iced::widget::Shader<Message, Plate> {
    let (none, big) = ([0.0; 2], [size::CORNER_X, size::CORNER_Y]);
    shader(Plate { slot, color: p.plate, radii: [none, none, big, big], inset: [0.0; 4], slits: [none; 2], ring: 0.0 }).width(w).height(h)
}

/// How wide the wish is set so that its lines are about as long as each
/// other, and how many there are. iced does not balance lines itself.
fn balance(want: &str) -> (f32, f32) {
    thread_local!(static LAST: RefCell<(String, (f32, f32))> = RefCell::default());
    let lines = |room: f32| {
        let laid = Paragraph::with_text(text::Text {
            content: want,
            bounds: Size::new(room, f32::INFINITY),
            size: WANT.1.0.into(),
            line_height: LineHeight::Absolute(WANT.1.1.into()),
            font: WANT.0,
            align_x: text::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::Auto,
            wrapping: Wrapping::WordOrGlyph,
        });
        (laid.min_height() / WANT.1.1).round().max(1.0)
    };
    LAST.with_borrow_mut(|(last, set)| {
        if last != want || set.1 == 0.0 {
            let most = lines(WORDS.1);
            let (mut short, mut room) = (0.0, WORDS.1);
            while most > 1.0 && room - short > 4.0 {
                let half = (short + room) / 2.0;
                if lines(half) > most { short = half } else { room = half }
            }
            (*last, *set) = (want.to_string(), (room, most));
        }
        *set
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_wish_is_set_in_lines_of_about_one_length() {
        assert_eq!(balance("wants to restart bluetooth.service"), (WORDS.1, 1.0));
        let (room, lines) = balance("authentication is needed to run `/usr/bin/true' as the super user");
        assert_eq!(lines, 2.0);
        assert!(room < WORDS.1 - 60.0, "{room}");
    }
}
