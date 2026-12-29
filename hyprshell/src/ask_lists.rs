//! The lists that lie over the ask panel, one at a time: the kept chats,
//! which slide out from behind the column as every little menu does, and the
//! models and the tools, which grow over the button that opened them.

use crate::ask::{CELL, FIELD_H, LEFT, Touch, cell_plate, held, hung, raised, ring, word};
use crate::face::Face;
use crate::icons;
use crate::lettering::{self, CROSS_SIZE, chip, faded, field, icon, ink, known_width, words};
use crate::little::RING;
use crate::plate::Plate;
use hyprshell_core::ask::{ChatRow, Hand, List, MenuView, RowView};
use hyprshell_core::notify::fit;
use hyprshell_core::theme::{Palette, text as type_};
use hyprshell_core::view::AskView;
use iced::alignment::Vertical;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Column, Space, column, container, opaque, pin, row, scrollable, shader, stack};
use iced::{Element, Length, Padding};

/// What is typed to find a chat.
pub const FIND: &str = "find";

const WIDTH: f32 = 320.0;
/// The chats, from the top of the body: over all of it but the field.
const CHATS_Y: f32 = 30.0;
const CHATS_H: f32 = 420.0;
const TEXT: f32 = 12.0;
const CROSS: f32 = 30.0;
const HEADER: f32 = 44.0;
const FIND_H: f32 = 44.0;
const CHAT: f32 = 34.0;
const FOOTER: f32 = 44.0;
/// The other lists end this far above the bottom of the body.
const DROP_BELOW: f32 = 40.0;
/// And start this far under their place.
const GROW: f32 = 14.0;
const EDGE: f32 = 3.0;
const PAD: f32 = 8.0;
const PICK: f32 = 34.0;
const SWITCH: f32 = 32.0;
const NAME: (f32, f32) = (19.0, 24.0);
const VALUE: (f32, f32) = (17.0, 24.0);
const ICON: f32 = 16.0;

const SLOT: u32 = 50;

/// In the coordinates of the panel: `w` is the body, the plates and how high
/// the body is, `at` the corner of the body.
pub fn view<'a, Message: Clone + 'a>(p: &Palette, a: &AskView, w: (f32, f32, f32), at: (f32, f32), on: fn(Touch) -> Message) -> Element<'a, Message> {
    let (body_w, plate_w, h) = w;
    let on = move |hand| on(Touch::Hand(hand));
    let (chats, drop) = match &a.menu {
        Some((MenuView::Chats { find, groups }, away)) => {
            let dim = pin(dim(p, *away, (body_w, at.1 + h - 86.0), on)).x(at.0 - (body_w - plate_w));
            let menu = pin(chats(p, find, groups, on)).x(at.0 + away * -plate_w - RING).y(at.1 + CHATS_Y - RING);
            (Some(stack![Space::new().width(Length::Fill).height(Length::Fill), dim, menu]), None)
        }
        Some((MenuView::Drop { list, rows, sel }, away)) => {
            let p = &p.faded(1.0 - away);
            // What is typed stays in sight under its list.
            let below = if *list == List::Commands { FIELD_H } else { DROP_BELOW };
            let height = 2.0 * PAD + rows.iter().map(tall).sum::<f32>();
            let height = height.min(h - below - 2.0 * EDGE);
            let y = at.1 + h - below - height + away * GROW;
            (None, Some(pin(self::drop(p, *list, rows, *sel, height, on)).x(at.0 + LEFT - EDGE).y(y - EDGE)))
        }
        None => (None, None),
    };
    // The chats keep their place, and the field in them the keyboard.
    stack![Space::new(), held(chats), held(drop)].width(Length::Fill).height(Length::Fill).into()
}

/// The panel under the chats, down to the field. A click on it goes back.
fn dim<'a, Message: Clone + 'a>(p: &Palette, away: f32, (w, h): (f32, f32), on: impl Fn(Hand) -> Message + 'a) -> Element<'a, Message> {
    let color = faded(p.ground, 0.72 * (1.0 - away.min(1.0)));
    let slab = container(Space::new()).width(w).height(h).style(move |_| container::Style { background: Some(color.into()), ..Default::default() });
    Face::new(slab).on_press(Some(on(Hand::Close))).into()
}

fn chats<'a, Message: Clone + 'a>(p: &Palette, find: &str, groups: &[(&'static str, Vec<ChatRow>)], on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let cross = |slot: u32, hand: Hand| {
        let mark = container(icon(lettering::CROSS, CROSS_SIZE, ink(p.accent))).center(CROSS);
        Face::new(mark).hover(chip(slot, p.plate_hi)).on_press(Some(on(hand)))
    };
    let title = raised("chats", type_::TITLE, ink(p.ink));
    let header = row![title, Space::new().width(Length::Fill), cross(SLOT + 2, Hand::Close)]
        .padding(Padding { left: TEXT, right: 4.0, bottom: 4.0, ..Padding::ZERO })
        .height(HEADER)
        .align_y(Vertical::Center);
    // Enter comes with the keys of the panel. Taken here as well it would
    // open the chat, and then send what stands in the field below.
    let nothing = on(Hand::Find(find.into()));
    let field = field(p, FIND, find, "find a chat", (type_::QUIET.0, type_::OPTION.1 + 2.0), type_::OPTION, WIDTH - 2.0 * TEXT, false, move |text| on(Hand::Find(text)), nothing);
    let field = stack![container(field).padding([0.0, TEXT]).center_y(FIND_H), shader(ring(SLOT + 3, p)).width(WIDTH).height(FIND_H)];

    let mut body: Vec<Element<'a, Message>> = Vec::new();
    let mut n = 0;
    for (name, rows) in groups {
        let name = raised(name, type_::HEAD, ink(p.ink));
        body.push(container(name).padding(Padding { top: 8.0, right: TEXT, bottom: 2.0, left: TEXT }).into());
        body.extend(rows.iter().map(|r| {
            n += 1;
            let room = WIDTH - CROSS - 2.0 * TEXT;
            let time = words(r.time.clone(), type_::TEXT, CELL, ink(p.ink_2));
            let title: String = r.title.chars().take(80).collect();
            let title = fit(&title, room - 10.0 - known_width(&r.time, type_::TEXT, CELL.0), 1, "…", |s| known_width(s, type_::TEXT, type_::BODY.0));
            let title = words(title.into_iter().next().unwrap_or_default(), type_::TEXT, type_::BODY, ink(p.ink));
            let main = row![title, Space::new().width(Length::Fill), time].padding([0.0, TEXT]).width(WIDTH - CROSS).height(CHAT).align_y(Vertical::Center);
            let main = Face::new(main).hover(chip(SLOT + 4, p.plate_hi)).on_press(Some(on(Hand::Chat(r.name.clone()))));
            let row = Face::new(row![main, cross(SLOT + 5, Hand::Forget(r.name.clone()))].align_y(Vertical::Center));
            if r.on { row.plate(chip(SLOT + 6, p.plate_hi)).into() } else { row.into() }
        }));
    }
    if n == 0 {
        body.push(container(words("no such chat".into(), type_::DOTS, type_::QUIET, ink(p.ink_2))).padding(Padding { top: 8.0, right: TEXT, bottom: 2.0, left: TEXT }).into());
    }
    let body = scrollable(Column::with_children(body)).direction(Direction::Vertical(Scrollbar::hidden())).width(WIDTH);
    let done = word(p, SLOT + 7, "done", type_::MENU_SM, [2.0, 6.0], on(Hand::Close));
    let footer = row![Space::new().width(Length::Fill), done].padding(Padding { top: 10.0, right: 8.0, bottom: 0.0, left: 8.0 }).height(FOOTER);

    let all = column![header, field, container(body).max_height(CHATS_H), footer].width(WIDTH);
    let (plate, pad) = (hung(2, p), Padding { top: 10.0, right: 8.0, bottom: 12.0, left: LEFT });
    let wide = WIDTH + pad.left + pad.right;
    let grown = plate.radii.map(|r| if r == [0.0; 2] { r } else { r.map(|r| r + RING) });
    let around = Plate { slot: SLOT, color: p.ground, radii: grown, slits: [[0.0; 2]; 2], ..plate.clone() };
    let plate = Face::new(container(all).padding(pad).width(wide)).plate(plate);
    opaque(Face::new(container(plate).padding(RING).width(wide + 2.0 * RING)).plate(around))
}

fn tall(row: &RowView) -> f32 {
    match row {
        RowView::Rule => 14.0,
        RowView::Switch { .. } => SWITCH,
        _ => PICK,
    }
}

fn drop<'a, Message: Clone + 'a>(p: &Palette, list: List, rows: &[RowView], sel: usize, height: f32, on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let rows = rows.iter().enumerate().map(|(i, r)| line(p, r, i == sel, on(Hand::Row(i))));
    let mut all = Column::with_children(rows).width(WIDTH - 2.0 * PAD);
    if list == List::Models && height < 3.0 * PAD {
        // Nobody has said yet which there are.
        all = all.push(container(words("loading".into(), type_::DOTS, type_::QUIET_SM, ink(p.ink_2))).padding([0.0, 10.0]));
    }
    let all = scrollable(all).direction(Direction::Vertical(Scrollbar::hidden()));
    let plate = Face::new(container(all).padding(PAD).width(WIDTH).height(height.max(2.0 * PAD + type_::QUIET_SM.1))).plate(chip(SLOT + 9, p.plate_hi));
    let edge = chip(SLOT + 8, p.slit);
    let edge = Plate { radii: edge.radii.map(|r| r.map(|r| r + EDGE)), ..edge };
    opaque(Face::new(container(plate).padding(EDGE)).plate(edge))
}

fn line<'a, Message: Clone + 'a>(p: &Palette, r: &RowView, sel: bool, press: Message) -> Element<'a, Message> {
    let (ink_1, ink_2) = (ink(p.ink), ink(p.ink_2));
    let small = |words_: &str| words(words_.into(), type_::TEXT, CELL, ink_2);
    let go = |sign| icon(sign, ICON, ink(p.accent));
    let what = match r {
        RowView::Rule => {
            // A plate: a quad would lie under the one of the list.
            let edge = Plate { radii: [[0.0; 2]; 4], ..chip(SLOT + 12, p.slit) };
            return container(shader(edge).width(Length::Fill).height(2.0)).padding([6.0, 4.0]).into();
        },
        RowView::Head(name) => row![go(include_bytes!("../assets/icons/prev.svg")), words((*name).into(), type_::TEXT, NAME, ink_2)].spacing(8.0),
        RowView::Pick { name, word, key, on } => {
            let key: Element<'a, Message> = match (on, key) {
                (true, _) => go(icons::CHECK).into(),
                (_, 0) => Space::new().into(),
                (_, key) => small(&key.to_string()).into(),
            };
            let room = 258.0 - if word.is_empty() { 0.0 } else { 9.0 + known_width(word, type_::TEXT, CELL.0) };
            let name = fit(name, room, 1, "…", |s| known_width(s, type_::TEXT, NAME.0)).pop().unwrap_or_default();
            let words = row![words(name, type_::TEXT, NAME, ink_1), small(word)].spacing(9.0);
            row![words, Space::new().width(Length::Fill), container(key).center_x(18.0)]
        }
        RowView::Go { name, value } => {
            let name = words((*name).into(), type_::TEXT, NAME, ink_1);
            row![name, Space::new().width(Length::Fill), words(value.clone(), type_::TEXT, VALUE, ink_2), go(include_bytes!("../assets/icons/next.svg"))].spacing(8.0)
        }
        RowView::Switch { label, state, on } => {
            let (sign, color): (&'static [u8], _) = match on {
                true => (include_bytes!("../assets/icons/linked.svg"), p.accent),
                false => (include_bytes!("../assets/icons/unlinked.svg"), p.slit),
            };
            let state = match (*state, on) {
                ("", true) => "on",
                ("", false) => "off",
                (said, _) => said,
            };
            let link = icon(sign, 30.0, ink(color)).height(14.0);
            let value = row![link, words(state.into(), type_::TEXT, (NAME.0, 30.0), ink_1)].spacing(8.0).width(112.0).align_y(Vertical::Center);
            row![words((*label).into(), type_::TEXT, (NAME.0, 30.0), ink_1).width(Length::Fill), value]
        }
    };
    let switch = matches!(r, RowView::Switch { .. });
    let what = what.padding([0.0, if switch { TEXT } else { 10.0 }]).width(WIDTH - 2.0 * PAD).height(tall(r)).align_y(Vertical::Center);
    let mut line = Face::new(what);
    if sel {
        // A switch that has the keys has the ring of a field, a model has the light.
        line = line.plate(if switch { ring(SLOT + 10, p) } else { chip(SLOT + 10, p.ground) });
    }
    line.hover(if switch { chip(SLOT + 11, p.ground) } else { cell_plate(SLOT + 11, p.ground) }).on_press(Some(press)).into()
}
