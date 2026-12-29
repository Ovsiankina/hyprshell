//! The quit menu: a card that floats, so it is framed in `ground` on all four
//! sides. A swirl column on the left, and a plate that slides out from under
//! it with what the machine can do, each an icon and a word in lettering.
//!
//! The surface keeps its full size; every part is moved in layout by the
//! numbers of its `QuitView`, 1 away and 0 home.

use crate::icons;
use crate::lettering::{caption, icon, ink};
use crate::plate::Plate;
use crate::sheet::{Type, fit, width};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::session::Action;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::QuitView;
use iced::alignment::Horizontal;
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Space, column, container, mouse_area, pin, shader, stack, text};
use iced::{Border, Element, Font, Padding};

/// The frame around the card: 6 left and right, 3 above and below.
const FRAME: (f32, f32) = (6.0, 3.0);
const CARD: f32 = 600.0;
/// The column, the sheet around its swirl, and how far the plate with the
/// menu reaches under it.
const COL: f32 = 154.0;
const COL_PAD: f32 = 12.0;
const UNDER: f32 = size::CORNER_X;
/// The menu inside its plate: from the plate's left edge, and from its top.
const LIST: (f32, f32) = (26.0 + UNDER, 12.0);
const LIST_WIDTH: f32 = 404.0;
/// The title's line and the room under it.
const TITLE: f32 = 48.0;
const ROW: f32 = 46.0;
const ROW_PAD: f32 = 14.0;
/// Under the last entry.
const BOTTOM: f32 = 18.0;
/// The round behind the icon, at its place in the row, and the icon in it.
const ROUND: (f32, f32) = (6.0, 5.0);
const ROUND_SIZE: f32 = 36.0;
const ICON: f32 = 24.0;
/// The word, right of the round.
const WORD: f32 = ROUND.0 + ROUND_SIZE + 14.0;
/// What runs: its top inside the plate, and as wide as the title leaves it.
const CAPTION: f32 = 20.0;
const CAPTION_WIDTH: f32 = 194.0;
/// An entry drops this far into place.
const DROP: f32 = 14.0;
/// Half the outline of the selected entry.
const OUTLINE: f32 = 4.0;
/// iced sets the lettering a pixel lower than the browser does at these
/// line heights.
const RAISE: f32 = 1.0;
/// Field units across the output's diagonal.
const UNITS: f32 = 30.0;

/// The surface for a menu with this many entries.
pub fn size(entries: usize) -> (u32, u32) {
    let card = LIST.1 + TITLE + ROW * entries as f32 + BOTTOM;
    ((CARD + 2.0 * FRAME.0) as u32, (card + 2.0 * FRAME.1) as u32)
}

/// How far below the top of the output the surface sits: a little above
/// the middle, as in the reference.
pub fn top(output_height: u32, height: u32) -> i32 {
    ((output_height as i32 - height as i32) / 2 - 20).max(0)
}

pub fn view<'a, Message: Clone + 'a>(v: &QuitView, on_pointer: fn(usize, (i32, i32)) -> Message, on_pick: fn(usize) -> Message) -> Element<'a, Message> {
    let p = &v.palette;
    let f = v.parts;
    let (surface_w, surface_h) = size(v.entries.len());
    let (w, h) = (surface_w as f32, surface_h as f32);
    let card_h = h - 2.0 * FRAME.1;
    let big = [size::CORNER_X, size::CORNER_Y];
    let framed = [size::CORNER_X + FRAME.1, size::CORNER_Y + FRAME.1];
    let none = [0.0; 2];
    let plate = |slot, color, radii, inset, slits| Plate { slot, color, radii, inset, slits, ring: 0.0 };
    let no_slits = [[0.0; 2]; 2];

    // The plate with the menu slides out from under the column: it moves
    // left by its own width and is cut where it stands when home.
    let main_x = FRAME.0 + COL - UNDER;
    let main_w = w - main_x;
    let shift = f.main * main_w;
    let cut = [0.0, 0.0, 0.0, shift];
    let s = size::SPACE_1;
    let title = text("quit menu")
        .font(Font::with_name(type_::LETTERING))
        .size(type_::TITLE.0)
        .line_height(LineHeight::Absolute(type_::TITLE.1.into()))
        .color(ink(Rgba { a: p.ink.a * (1.0 - f.title), ..p.ink }));
    let entries = v.entries.iter().zip(&v.rows).enumerate().map(|(i, (action, &drop))| {
        // An entry is not there until its turn, then it drops into place.
        if drop >= 1.0 {
            return Space::new().width(LIST_WIDTH).height(ROW).into();
        }
        let asks = v.busy.as_deref().filter(|_| v.sure);
        let line = entry(p, *action, i == v.selected, asks);
        // Where the pointer is on the surface, not on the entry: an entry
        // that arrives under a pointer at rest has not been pointed at.
        let (x, y) = (main_x + LIST.0 - shift, FRAME.1 + LIST.1 + TITLE + ROW * i as f32 - DROP * drop);
        let area = mouse_area(line)
            .on_move(move |at| on_pointer(i, ((at.x + x).round() as i32, (at.y + y).round() as i32)))
            .on_press(on_pick(i));
        container(pin(area).y(-DROP * drop)).width(LIST_WIDTH).height(ROW).into()
    });
    let title = container(title).width(LIST_WIDTH).align_x(Horizontal::Right).padding(Padding::ZERO.right(12.0));
    // What runs, once its turn has come.
    let caption = v.busy.as_deref().filter(|_| f.caption < 1.0).map(|busy| {
        let ends = " IS RUNNING";
        let whole = busy.to_uppercase();
        // The letters stand 0.6 further apart than they are measured.
        let room = CAPTION_WIDTH - 24.0 - 0.6 * (whole.chars().count() + ends.len()) as f32 - width(ends, CAPTION_TYPE);
        pin(caption(&(fit(&whole, CAPTION_TYPE, room) + ends), 4, p)).y(CAPTION - LIST.1 - DROP * f.caption)
    });
    let menu = column![stack![Space::new().width(LIST_WIDTH).height(TITLE), pin(title).y(-RAISE), caption]].extend(entries);
    let main = stack![
        pin(shader(plate(1, p.ground, [framed; 4], cut, no_slits)).width(main_w).height(h)).x(main_x - shift),
        pin(shader(plate(3, p.plate, [big; 4], cut, [[UNDER, s], [UNDER + 12.0, s]])).width(main_w - FRAME.0).height(card_h))
            .x(main_x - shift)
            .y(FRAME.1),
        pin(container(pin(menu).x(LIST.0 - shift).y(FRAME.1 + LIST.1)).width(main_w).height(h).clip(true)).x(main_x),
    ];

    // The column opens downward. Once the menu's plate is gone it is a whole
    // shape, framed on its right too.
    let (radii, frame_radii, frame_x) = match v.open {
        true => ([big, none, none, big], [framed, none, none, framed], 0.0),
        false => ([big; 4], [framed; 4], FRAME.1),
    };
    let screen = v.swirl == SwirlMode::Screen;
    let (out_w, out_h) = (v.size.0 as f32, v.size.1 as f32);
    let swirl_h = card_h - 2.0 * COL_PAD;
    let swirl = Swirl {
        slot: 0,
        phase: v.phase + if screen { 31.0 } else { 5.0 },
        // The pattern belongs to the column, or to the whole output.
        origin: if screen { [(out_w - w) / 2.0, top(v.size.1, surface_h) as f32] } else { [-FRAME.0, -FRAME.1] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [COL * 0.6, card_h * 0.45] },
        diagonal: out_w.hypot(out_h),
        units: UNITS,
        radii: [[size::CORNER_X - 8.0, size::CORNER_Y - 5.0]; 4],
        inset: [f.swirl * swirl_h, 0.0, 0.0, 0.0],
        inks: p.swirl,
        dim: p.swirl_dim,
        half: screen,
    };
    let col = stack![
        pin(shader(plate(0, p.ground, frame_radii, [0.0, 0.0, f.col * h, 0.0], no_slits)).width(COL + FRAME.0).height(h)).x(frame_x),
        pin(shader(plate(2, p.plate, radii, [0.0, 0.0, f.col * card_h, 0.0], no_slits)).width(COL).height(card_h))
            .x(FRAME.0)
            .y(FRAME.1),
        pin(shader(swirl.cut(Kind::Slash, End::Down)).width(COL - 2.0 * COL_PAD).height(swirl_h)).x(FRAME.0 + COL_PAD).y(FRAME.1 + COL_PAD),
    ];

    // The plate passes under the column: the column is drawn last.
    stack![main, col].width(w).height(h).into()
}

const SMALL: Type = (Font::with_name(type_::TEXT), type_::SMALL);
const CAPTION_TYPE: Type = (Font::with_name(type_::TEXT), type_::CAPTION);

fn picture(action: Action) -> &'static [u8] {
    match action {
        Action::Lock => icons::LOCK,
        Action::Sleep => icons::SLEEP,
        Action::Hibernate => icons::HIBERNATE,
        Action::LogOut => icons::EXIT,
        Action::Restart => icons::RESTART,
        Action::Firmware => icons::CHIP,
        Action::ShutDown => icons::POWER,
        Action::Kill => icons::BOLT,
    }
}

/// One entry: its icon, its name in lettering and, on the selected one only,
/// the fact that changes the decision. `asks` is the program that would stop
/// halfway, while the entry asks about it.
fn entry<'a, Message: 'a>(p: &Palette, action: Action, selected: bool, asks: Option<&str>) -> Element<'a, Message> {
    let name = if selected && asks.is_some() { "sure?" } else { action.name() };
    let word = |color: Rgba| {
        text(name)
            .font(Font::with_name(type_::LETTERING))
            .size(type_::MENU.0)
            .line_height(LineHeight::Absolute(type_::MENU.1.into()))
            .wrapping(Wrapping::None)
            .color(ink(color))
    };
    // Half of what the row is higher than the line.
    let y = (ROW - type_::MENU.1) / 2.0 - RAISE;
    let inset = (ROUND_SIZE - ICON) / 2.0;
    let mark = |color: Rgba| pin(icon(picture(action), ICON, ink(color))).x(ROUND.0 + inset).y(ROUND.1 + inset);
    let room = Space::new().width(LIST_WIDTH).height(ROW);
    if !selected {
        return stack![room, mark(p.accent), pin(word(p.accent)).x(WORD).y(y)].into();
    }
    let fill = ink(p.accent_fill);
    let round = container(Space::new()).width(ROUND_SIZE).height(ROUND_SIZE).style(move |_| container::Style {
        background: Some(fill.into()),
        border: Border { radius: (ROUND_SIZE / 2.0).into(), ..Border::default() },
        ..container::Style::default()
    });
    // iced has no text stroke: the word sixteen times on a square, close
    // enough together to leave no gap between its 3px strokes, and once more
    // on top in the color that is read. A square, because the outline of
    // these letters has square corners.
    let mut line = stack![room, pin(round).x(ROUND.0).y(ROUND.1), mark(p.on_accent)];
    let steps = [-1.0, -1.0 / 3.0, 1.0 / 3.0, 1.0].map(|t| t * OUTLINE);
    for (dx, dy) in steps.iter().flat_map(|dx| steps.iter().map(move |dy| (dx, dy))) {
        line = line.push(pin(word(p.accent_fill)).x(WORD + dx).y(y + dy));
    }
    let sub = match asks {
        Some(busy) => {
            let ends = " stops halfway";
            // The word and its outline, and a little air.
            let left = LIST_WIDTH - ROW_PAD - WORD - width(name, (Font::with_name(type_::LETTERING), type_::MENU)) - 20.0;
            fit(busy, SMALL, left - width(ends, SMALL)) + ends
        }
        None => action.sub().to_string(),
    };
    let sub = text(sub).font(SMALL.0).size(type_::SMALL.0).line_height(LineHeight::Absolute(type_::SMALL.1.into())).color(ink(p.ink_2));
    line.push(pin(word(p.on_accent)).x(WORD).y(y))
        .push(container(sub).width(LIST_WIDTH - ROW_PAD).height(ROW).align_x(Horizontal::Right).center_y(ROW))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_and_its_line_fit_beside_each_other() {
        crate::lettering::load_fonts();
        for action in Action::ALL {
            let name = width(action.name(), (Font::with_name(type_::LETTERING), type_::MENU));
            let room = LIST_WIDTH - ROW_PAD - WORD - OUTLINE - name - width(action.sub(), SMALL);
            assert!(room >= 8.0, "{}: {room}", action.name());
        }
    }
}
