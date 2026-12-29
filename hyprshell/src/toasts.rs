//! The notifications as they arrive: cards at the top right, each on its own
//! sliver of swirl at the screen edge. The text slides out from under that
//! frame and can be clicked at once; the swirl follows.
//!
//! The surface is as high as the screen. Only the cards take the pointer.

use crate::control::{count, count_width};
use crate::hit::Hit;
use crate::lettering::{self, CROSS_SIZE, faded, faded_rgba, icon, ink, known_width, small, width_of, words};
use crate::plate::{Hover, Plate};
use crate::quads::Quads;
use crate::swirl::Swirl;
use hyprshell_core::battery::TRACE;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::notify::{Alarm, CardText, DOTS, Note, card, fit};
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{ToastView, ToastsView};
use iced::widget::{Row, Space, Stack, container, mouse_area, pin, row, shader, stack};
use iced::{Element, Length, Point, Rectangle, Size};

pub const WIDTH: f32 = 404.0;
/// The plate with the text reaches a corner's width under the frame.
const TEXT_W: f32 = 380.0;
const FRAME_X: f32 = 350.0;
const FRAME_W: f32 = 54.0;
/// The sheet left of the swirl, and above and below it.
const SWIRL_X: f32 = 12.0;
const SWIRL_Y: f32 = 9.0;
/// Where the texts start, and how wide a line can be.
const LEFT: f32 = 20.0;
const LINE: f32 = 298.0;
/// The time sits lower than the name; a pixel of it is iced's.
const WHEN_LOW: f32 = 3.0;
/// The app's name ends before the time, and the time before the cross.
const APP_MAX: f32 = 160.0;
const COUNT_LOW: f32 = 4.0;
/// The chip with it.
const COUNT: f32 = 16.0;
/// What a title on ink and an action have around them.
const PILL: f32 = 12.0;
const ACTION_PAD: f32 = 4.0;
/// Between two actions.
const ACTIONS_GAP: f32 = 14.0;
/// More buttons than this fit on no card.
const ACTIONS: usize = 6;
/// Plates of one card: its two, the title's, the cross's, the count's, the
/// buttons'.
const SLOTS: u32 = 5 + ACTIONS as u32;
const SLITS: (f32, f32) = (325.0, 337.0);
const CROSS: f32 = 30.0;
const CROSS_AT: (f32, f32) = (290.0, 6.0);
/// The time left: one dot every 6, this far above the bottom.
const DOT_PITCH: f32 = 6.0;
const DOT_R: f32 = 1.9;
const DOTS_UP: f32 = 7.5;
/// A line drops this far into place.
const DROP: f32 = 14.0;
/// An action in lettering, between `menu-xs` and `menu-sm`.
const ACTION: (f32, f32) = (22.0, 30.0);
const TITLE: (f32, f32) = (type_::OPTION.0, card::TITLE);
/// Field units across the output's diagonal.
const UNITS: f32 = 44.0;

/// Cut a note's texts to the width of a card.
pub fn cut(note: &mut Note) {
    let one = |words: &str, width, font, size| {
        // Slate Grid has no `…`, and another font's would push the line down.
        let mark = if font == type_::LETTERING { "..." } else { "…" };
        fit(words, width, 1, mark, |s| width_of(s, font, size)).pop().unwrap_or_default()
    };
    // The first button always, the others as long as there is room.
    let (mut actions, mut room) = (Vec::new(), LINE + ACTION_PAD);
    for button in note.buttons().take(ACTIONS) {
        let label = one(&button.label.to_lowercase(), LINE - 2.0 * ACTION_PAD, type_::LETTERING, ACTION.0);
        room -= width_of(&label, type_::LETTERING, ACTION.0) + 2.0 * ACTION_PAD;
        if room < 0.0 && !actions.is_empty() {
            break;
        }
        room -= ACTIONS_GAP;
        actions.push(label);
    }
    let title = if note.urgent { LINE - 2.0 * PILL } else { LINE };
    note.card = CardText {
        app: one(&note.app.to_lowercase(), APP_MAX, type_::LETTERING, type_::HEAD.0),
        title: one(&note.title, title, type_::TEXT, TITLE.0),
        body: fit(&note.body, LINE, card::BODY_LINES, "…", |s| width_of(s, type_::TEXT, type_::SMALL.0)),
        actions,
    };
}

/// What a click on a card means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Click {
    Open,
    /// Its place among the buttons.
    Action(usize),
    Dismiss,
}

pub fn view<'a, Message: Clone + 'a>(
    v: &ToastsView,
    on_click: fn(u32, Click) -> Message,
    on_pointer: fn(Option<f32>) -> Message,
) -> Element<'a, Message> {
    // A card has the same place among its siblings for as long as it is
    // there, and so do the widgets' own states and the shaders' slots.
    let slots = v.cards.iter().map(|c| c.slot + 1).max().unwrap_or(0);
    let mut cards = stack![Space::new().width(Length::Fill).height(Length::Fill)];
    for slot in 0..slots {
        cards = cards.push(match v.cards.iter().find(|c| c.slot == slot) {
            Some(c) => pin(one(v, c, on_click)).y(c.y).into(),
            None => Element::from(Space::new()),
        });
    }
    // Without any the surface would keep the region it had.
    cards = cards.push(container(Hit).width(0.0).height(0.0));
    for c in v.cards.iter().filter(|c| c.open) {
        cards = cards.push(pin(container(Hit).width(WIDTH).height(c.height)).y(c.y));
    }
    mouse_area(cards).on_move(move |at: Point| on_pointer(Some(at.y))).on_exit(on_pointer(None)).into()
}

fn one<'a, Message: Clone + 'a>(v: &ToastsView, c: &ToastView, on_click: fn(u32, Click) -> Message) -> Element<'a, Message> {
    let p = &v.palette;
    let h = c.height;
    let big = [size::CORNER_X, size::CORNER_Y];
    let none = [0.0; 2];
    let s = size::SPACE_1;
    let plate = |part: u32, slits| Plate {
        slot: c.slot as u32 * SLOTS + part,
        color: p.plate,
        radii: [big, none, none, big],
        inset: [0.0; 4],
        slits,
        ring: 0.0,
    };

    // There is no ground behind a card to see through the slits. A pixel
    // wider than they are, or their edges let the desktop through in motion.
    let behind = Quads {
        size: Size::new(TEXT_W, h),
        shapes: vec![(Rectangle { x: SLITS.0 - 1.0, y: 0.0, width: SLITS.1 + s - SLITS.0 + 2.0, height: h }, 0.0, ink(p.ground))],
    };
    let mut page = stack![behind, shader(plate(0, [[SLITS.0, s], [SLITS.1, s]])).width(TEXT_W).height(h)];
    let mut drops = c.parts.rows.iter().copied();
    // A line is not there until its turn, then it drops into place.
    let mut put = |page: Stack<'a, Message>, x: f32, y: f32, line: &dyn Fn(f32) -> Element<'a, Message>| match drops.next() {
        Some(drop) if drop < 1.0 => page.push(pin(line(1.0 - drop)).x(x).y(y - DROP * drop)),
        // Keep the count of children, see `view`.
        _ => page.push(Space::new()),
    };
    let counts = c.alarm.is_some_and(Alarm::counts);
    let press = |what: Click| c.open.then(|| on_click(c.id, what));

    page = put(page, LEFT, card::PAD_TOP, &|a| {
        let when = words(c.when.clone(), type_::DOTS, type_::QUIET_SM, faded(p.ink, a));
        let count = (c.count > 1).then(|| container(count(&p.faded(a), c.slot as u32 * SLOTS + 4, c.count, COUNT)).padding([COUNT_LOW, 0.0]));
        let app = (!c.app.is_empty()).then(|| {
            // The count takes its room from a long name.
            let taken = known_width(&c.when, type_::DOTS, type_::QUIET_SM.0) + 2.0 * size::SPACE_3 + if c.count > 1 { count_width(c.count) + size::SPACE_3 } else { 0.0 };
            let name = fit(&c.app, CROSS_AT.0 - LEFT - taken, 1, "...", |s| known_width(s, type_::LETTERING, type_::HEAD.0)).pop().unwrap_or_default();
            words(name, type_::LETTERING, type_::HEAD, faded(p.ink, a))
        });
        row![app, count, container(when).padding([WHEN_LOW, 0.0])].spacing(size::SPACE_3).into()
    });
    let mut y = card::PAD_TOP + card::FROM;
    page = put(page, LEFT - PILL, y, &|a| {
        let title = |color| container(words(c.title.clone(), type_::TEXT, TITLE, faded(color, a))).padding([0.0, PILL]);
        match c.urgent {
            true => {
                let (under, letters) = if counts { (p.red, p.on_red) } else { (p.swirl[2], p.on_swirl_3) };
                let pill = Plate { radii: small(), color: faded_rgba(under, a), ..plate(2, [[0.0; 2]; 2]) };
                let press = press(Click::Open).filter(|_| c.alarm.is_none());
                pressable(title(letters), shader(pill).width(Length::Fill).height(Length::Fill).into(), press)
            }
            false => pressable(title(p.ink), hover(p, plate(2, [[0.0; 2]; 2])), press(Click::Open)),
        }
    });
    y += card::TITLE;
    if counts {
        let beat = c.trace.as_ref().map(|t| crate::bar::trace(t, TRACE.pitch as f32, ink(p.red), ink(p.slit)));
        page = page.push(beat.map(|beat| pin(beat).x(LEFT).y(y + card::TRACE_GAP)));
        y += card::TRACE;
    }
    if !c.body.is_empty() {
        page = put(page, LEFT, y, &|a| words(c.body.join("\n"), type_::TEXT, type_::SMALL, faded(p.ink, a)).into());
        y += card::BODY * c.body.len() as f32;
    }
    if !c.actions.is_empty() {
        page = put(page, LEFT - ACTION_PAD, y + card::ACTION_GAP, &|a| {
            let button = |(i, label): (usize, &String)| {
                let label = words(label.clone(), type_::LETTERING, ACTION, faded(p.accent, a));
                pressable(container(label).padding([1.0, ACTION_PAD]), hover(p, plate(5 + i as u32, [[0.0; 2]; 2])), press(Click::Action(i)))
            };
            Row::with_children(c.actions.iter().enumerate().map(button)).spacing(ACTIONS_GAP).into()
        });
    }
    if c.alarm != Some(Alarm::Firm) {
        page = put(page, CROSS_AT.0, CROSS_AT.1, &|a| {
            let mark = icon(lettering::CROSS, CROSS_SIZE, faded(p.accent, a));
            pressable(container(mark).center(CROSS), hover(p, plate(3, [[0.0; 2]; 2])), press(Click::Dismiss))
        });
    }
    if let Some(left) = c.dots {
        let dot = |i: u32| {
            let x = (i as f32 + 0.5) * DOT_PITCH;
            (Rectangle { x: x - DOT_R, y: 0.0, width: 2.0 * DOT_R, height: 2.0 * DOT_R }, DOT_R, ink(p.accent))
        };
        let dots = Quads { size: Size::new(DOTS as f32 * DOT_PITCH, 2.0 * DOT_R), shapes: (0..left).map(dot).collect() };
        page = page.push(pin(dots).x(LEFT).y(h - DOTS_UP - DOT_R));
    }

    let screen = v.swirl == SwirlMode::Screen;
    let (out_w, out_h) = (v.size.0 as f32, v.size.1 as f32);
    let swirl_h = h - 2.0 * SWIRL_Y;
    let corner = [size::CORNER_X - 8.0, size::CORNER_Y - 5.0];
    let swirl = Swirl {
        slot: c.slot as u32,
        // Two cards that follow each other do not show the same piece.
        phase: v.phase + if screen { 31.0 } else { 61.0 + (c.nth % 32) as f32 * 7.0 },
        // The pattern belongs to the card, or to the whole output.
        origin: if screen { [out_w - WIDTH, 0.0] } else { [0.0, -c.y] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [WIDTH * 0.8, h * 0.4] },
        diagonal: out_w.hypot(out_h),
        units: UNITS,
        radii: [corner, none, none, corner],
        inset: [c.parts.swirl * swirl_h, 0.0, 0.0, 0.0],
        inks: p.swirl,
        dim: p.swirl_dim,
        half: screen,
    };
    // Each card ends its paint in another way, in turn.
    let kind = [Kind::Two, Kind::Slash, Kind::Ends, Kind::Arrow, Kind::Tally][c.nth as usize % 5];
    let frame = stack![
        shader(plate(1, [[0.0; 2]; 2])).width(FRAME_W).height(h),
        pin(shader(swirl.cut(kind, End::Down)).width(FRAME_W - SWIRL_X).height(swirl_h)).x(SWIRL_X).y(SWIRL_Y),
    ];

    // The text passes under the frame: the frame is drawn last.
    stack![
        Space::new().width(WIDTH).height(h),
        pin(page).x(c.parts.text * TEXT_W),
        pin(frame).x(FRAME_X + c.parts.frame * FRAME_W),
    ]
    .into()
}

/// Something to click, as large as its content, on what lies under it.
fn pressable<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    under: Element<'a, Message>,
    message: Option<Message>,
) -> Element<'a, Message> {
    let area = mouse_area(content);
    let area = match message {
        Some(message) => area.on_press(message),
        None => area,
    };
    stack![area].push_under(under).into()
}

fn hover<'a, Message: 'a>(p: &Palette, plate: Plate) -> Element<'a, Message> {
    let plate = Plate { color: p.plate_hi, radii: small(), ..plate };
    shader(Hover(plate)).width(Length::Fill).height(Length::Fill).into()
}
