//! What hangs in the control menu: the sliders, the buttons, the list of
//! notifications and the agenda. `side.rs` draws the frame and slides these
//! in under it.

use crate::agenda;
use crate::buttons::{self, Button, Under, buttons};
use crate::face::Face;
use crate::icons;
use crate::lettering::{self, CROSS_SIZE, chip, icon, ink, known_width, words};
use crate::mark;
use crate::options::slider;
use crate::plate::Plate;
use crate::toasts::Click;
use hyprshell_core::agenda::{Hand as Paper, Page};
use hyprshell_core::color_menu;
use hyprshell_core::controls::{Slider, Tile, TileView};
use hyprshell_core::little::Hand;
use hyprshell_core::mark::{MARGIN, MarkView};
use hyprshell_core::notify::fit;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{ControlView, GroupView, NoteView, SideView};
use iced::alignment::Vertical;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Space, column, container, pin, responsive, row, scrollable, text};
use iced::font::{Family, Weight};
use iced::{Element, Font, Length, Padding, Radians, Shrink};

/// What a hand did.
#[derive(Clone, PartialEq, Debug)]
pub enum Touch {
    /// A slider was dragged to this place on its line.
    Slide(Slider, f32),
    /// Or moved by so many steps.
    Step(Slider, f32),
    Press(Tile),
    /// The arrow of a button, or a right click on it.
    Menu(Tile),
    Note(u32, Click),
    /// The arrow of an app with several notifications.
    Fold(String),
    /// The cross of one that is folded: all of its notifications.
    DismissApp(String),
    /// Clear all.
    Clear,
    /// On the open little menu.
    Little(Hand),
    /// On the agenda.
    Agenda(Paper),
    /// In the color menu.
    Colors(color_menu::Hand),
    /// On nothing in particular.
    Rest,
}

/// The plates' padding: 8 all round, 32 on the side of the slits.
const PAD: f32 = 8.0;
const SLIT_PAD: f32 = 32.0;
/// How wide a row is.
const INNER: f32 = 320.0;
/// Text in a row starts here.
const TEXT: f32 = 12.0;
const GAP: f32 = size::SPACE_3;
const SLIDERS: f32 = 112.0;
const BUTTONS: f32 = 2.0 * PAD + Tile::ROWS.len() as f32 * (buttons::HEIGHT + buttons::GAP) - buttons::GAP;
/// The line above the list, and what the quiet words make of it.
const HEAD: f32 = 52.0;
const HEAD_QUIET: f32 = 60.0;
const HEAD_TOP: f32 = 12.0;
const AGENDA: f32 = 284.0;
/// Its tabs alone.
const FOLDED: f32 = 50.0;
const CROSS: f32 = 30.0;
/// Lines of a note.
const TITLE: (f32, f32) = (type_::OPTION.0, 24.0);
const NOTE_PAD: f32 = 7.0;
/// How many an app has, and the arrow for the others.
const COUNT: f32 = 18.0;
const COUNT_PAD: f32 = 5.0;
const COUNT_TEXT: (f32, f32) = (13.0, 13.0);
const COUNT_CORNER: f32 = 3.0;
const FOLD: f32 = 24.0;
const FOLD_ICON: f32 = 16.0;
/// Slots of the plates on this surface; the frame of the panel has 10.
const BUTTON_SLOT: u32 = 20;
const SLIDER_SLOT: u32 = 80;
const CLEAR_SLOT: u32 = 90;
/// Behind those of the little menus and the color menu: there can be a
/// thousand notifications.
const NOTE_SLOT: u32 = 30_000;
const NOTE_SLOTS: u32 = 6;

/// The plates top to bottom, as `Side::rows` counts them: how far down each
/// one is in a body of this height, and what it is. The list is `strayed`
/// right of its place, which the mark under it must not be.
pub fn plates<'a, Message: Clone + 'a>(
    v: &SideView,
    c: &ControlView,
    width: f32,
    body: f32,
    top: f32,
    strayed: f32,
    on_touch: fn(Touch) -> Message,
) -> [(f32, Element<'a, Message>); 5] {
    let p = &v.palette;
    let drop = |plate: usize, row: usize| v.plates[plate].rows.get(row).copied().unwrap_or(0.0);
    let plate = |slot: u32| hung(p, slot, width);
    let pad = Padding { top: PAD, right: SLIT_PAD, bottom: PAD, left: PAD };

    let rows = c.sliders.iter().enumerate().map(|(i, (which, line))| {
        let which = *which;
        let moved = move |to| on_touch(Touch::Slide(which, to));
        let stepped = move |by| on_touch(Touch::Step(which, by));
        slider(p, SLIDER_SLOT + i as u32, (which.name(), 64.0, 194.0), line, c.focus == Some(which), moved, stepped).drop(drop(0, i)).into()
    });
    let sliders = Face::new(container(iced::widget::Column::with_children(rows)).padding(pad).width(width).height(SLIDERS)).plate(plate(0));

    let mut before = 0;
    let lines = c.tiles.iter().map(|row| {
        let first = before;
        before += row.len();
        let all = row.iter().enumerate().map(|(i, tile)| button(p, tile, drop(1, first + i), on_touch));
        buttons(p, BUTTON_SLOT + first as u32 * buttons::SLOTS, INNER, all.collect())
    });
    let tiles = iced::widget::Column::with_children(lines).spacing(buttons::GAP);
    let tiles = Face::new(container(tiles).padding(pad).width(width).height(BUTTONS)).plate(plate(1));

    let (head, head_h) = head(p, c.count, width, drop(2, 0), on_touch);
    let list_top = top + SLIDERS + GAP + BUTTONS + head_h;
    let agenda_h = if c.page == Page::Folded { FOLDED } else { AGENDA };
    let agenda_top = body - top - agenda_h;
    let list_h = (agenda_top - GAP - list_top).max(0.0);
    let mut card = 0;
    let notes = c.notes.iter().flat_map(|g| {
        let shown = if g.open { &g.notes[..] } else { &g.notes[..1] };
        shown.iter().enumerate().map(move |(i, n)| (g, i, n))
    });
    let notes: Vec<_> = notes
        .map(|(g, i, n)| {
            card += 1;
            note(p, card - 1, (g, i), n, drop(3, card - 1), on_touch)
        })
        .collect();
    // The list takes what it needs, the mark stands in what is left.
    let list = (!c.notes.is_empty()).then(|| {
        let notes = scrollable(container(iced::widget::Column::with_children(notes)).padding(Padding { top: 0.0, bottom: 0.0, ..pad }))
            .direction(Direction::Vertical(Scrollbar::hidden()))
            .width(width);
        Face::new(container(notes).max_height(list_h)).plate(plate(3))
    });
    let mark = v.mark.clone().map(|m| emblem(p, m, strayed));
    let list = Face::new(column![list, mark].width(width).height(list_h));

    let page = agenda::view(p, &c.page, &v.plates[5].rows, move |hand| on_touch(Touch::Agenda(hand)));
    let pad = Padding { top: 10.0, bottom: 10.0, ..pad };
    let agenda = Face::new(container(page).padding(pad).width(width).height(agenda_h)).plate(plate(5));

    [
        (top, sliders.into()),
        (top + SLIDERS + GAP, tiles.into()),
        (top + SLIDERS + GAP + BUTTONS, Face::new(head).into()),
        (list_top, list.into()),
        (agenda_top, agenda.into()),
    ]
}

/// A plate that hangs off the frame on its right.
pub fn hung(p: &Palette, slot: u32, width: f32) -> Plate {
    let big = [size::CORNER_X, size::CORNER_Y];
    let s = size::SPACE_1;
    Plate {
        slot,
        color: p.plate,
        radii: [big, [0.0; 2], [0.0; 2], big],
        inset: [0.0; 4],
        slits: [[width - 25.0, s], [width - 13.0, s]],
        ring: 0.0,
    }
}

fn button<Message>(p: &Palette, v: &TileView, drop: f32, on_touch: fn(Touch) -> Message) -> Button<Message> {
    let icon: Option<&'static [u8]> = match v.tile {
        Tile::Internet => Some(include_bytes!("../assets/icons/wired.svg")),
        Tile::Bluetooth => Some(include_bytes!("../assets/icons/bluetooth.svg")),
        Tile::Audio => Some(include_bytes!("../assets/icons/speaker.svg")),
        Tile::NightLight => Some(crate::icons::MOON),
        Tile::NightMode => Some(include_bytes!("../assets/icons/contrast.svg")),
        Tile::Awake => Some(include_bytes!("../assets/icons/cup.svg")),
        Tile::Quiet => Some(include_bytes!("../assets/icons/quiet.svg")),
        Tile::Mic => Some(include_bytes!("../assets/icons/mic.svg")),
        Tile::PowerProfile => Some(icons::BOLT),
        Tile::GameMode => Some(icons::PAD),
        Tile::Flashbang => Some(icons::GLARE),
        Tile::AdhdFocus => Some(icons::STAR),
        Tile::Bar => Some(icons::DOCK),
        Tile::Keyboard => Some(icons::KEYS),
        Tile::Colors | Tile::Presets | Tile::Wallpaper => None,
    };
    Button {
        icon,
        name: v.tile.name(),
        under: match v.tile {
            Tile::Colors => Some(Under::Inks(p.swirl)),
            _ => v.line.clone().map(Under::Words),
        },
        on: v.on,
        on_press: on_touch(Touch::Press(v.tile)),
        on_menu: v.tile.has_menu().then(|| on_touch(Touch::Menu(v.tile))),
        drop,
    }
}

/// How many there are, and clear all.
fn head<'a, Message: Clone + 'a>(
    p: &Palette,
    count: usize,
    width: f32,
    drop: f32,
    on_touch: fn(Touch) -> Message,
) -> (Element<'a, Message>, f32) {
    let pad = Padding { top: HEAD_TOP, right: SLIT_PAD, bottom: PAD, left: PAD + TEXT };
    if count == 0 {
        let quiet = words("nothing waiting".into(), type_::DOTS, type_::QUIET, ink(p.ink_2));
        return (container(quiet).padding(pad).width(width).height(HEAD_QUIET).into(), HEAD_QUIET);
    }
    let caption = format!("{count} notification{}", if count > 1 { "s" } else { "" });
    let caption = words(caption, type_::LETTERING, type_::HEAD, ink(p.ink));
    let clear = container(words("clear".into(), type_::LETTERING, type_::MENU_SM, ink(p.accent))).padding([0.0, PAD]);
    let clear = Face::new(clear).hover(chip(CLEAR_SLOT, p.plate_hi)).on_press(Some(on_touch(Touch::Clear))).drop(drop);
    let line = row![caption, Space::new().width(Length::Fill), clear].align_y(Vertical::Center).height(Length::Fill);
    (container(line).padding(pad).width(width).height(HEAD).into(), HEAD)
}

pub fn count_width(n: usize) -> f32 {
    (known_width(&n.to_string(), type_::TEXT, COUNT_TEXT.0) + 2.0 * COUNT_PAD).ceil().max(COUNT)
}

/// How many notes of one app there are, in a chip of that height.
pub fn count<'a, Message: Clone + 'a>(p: &Palette, slot: u32, n: usize, height: f32) -> Element<'a, Message> {
    let bold = Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT };
    let number = words(n.to_string(), type_::TEXT, COUNT_TEXT, ink(p.on_swirl_2)).font(bold);
    let number = container(number).center_x(count_width(n)).center_y(height);
    Face::new(number).plate(Plate { radii: [[COUNT_CORNER; 2]; 4], ..chip(slot, p.swirl[1]) }).into()
}

/// Whose it is, how many of them there are and since when, for the first card
/// of an app.
fn from<'a, Message: Clone + 'a>(p: &Palette, slot: u32, g: &GroupView, when: Element<'a, Message>, when_w: f32, on_touch: fn(Touch) -> Message) -> Element<'a, Message> {
    let many = g.notes.len() > 1;
    let count_w = count_width(g.notes.len());
    let taken = when_w + GAP + if many { count_w + FOLD + 2.0 * GAP } else { 0.0 };
    // Slate Grid has no `…`.
    let app = fit(&g.app, INNER - CROSS - TEXT - taken, 1, "...", |s| known_width(s, type_::LETTERING, type_::HEAD.0)).pop();
    let app = app.map(|app| words(app, type_::LETTERING, type_::HEAD, ink(p.ink)));
    let chips = many.then(|| count(p, slot + 4, g.notes.len(), COUNT));
    let fold = many.then(|| {
        let turn = if g.open { std::f32::consts::PI } else { 0.0 };
        let arrow = icon(include_bytes!("../assets/icons/down.svg"), FOLD_ICON, ink(p.accent)).rotation(Radians(turn));
        Face::new(container(arrow).center(FOLD)).hover(chip(slot + 5, p.plate_hi)).on_press(Some(on_touch(Touch::Fold(g.key.clone()))))
    });
    row![app, chips, when, fold].spacing(GAP).align_y(Vertical::Center).height(type_::HEAD.1).width(Shrink).into()
}

/// One notification: a row of the plate. The first one of an app says whose it
/// is and is cut from what is above by a slit. `i` counts the rows of the
/// list, `of` those of the app.
fn note<'a, Message: Clone + 'a>(
    p: &Palette,
    i: usize,
    (g, of): (&GroupView, usize),
    n: &NoteView,
    drop: f32,
    on_touch: fn(Touch) -> Message,
) -> Element<'a, Message> {
    let slot = NOTE_SLOT + i as u32 * NOTE_SLOTS;
    let click = |what| Some(on_touch(Touch::Note(n.id, what)));
    let wrapped = |words: &str, (size, height): (f32, f32), color| {
        text(words.to_string())
            .font(Font::with_name(type_::TEXT))
            .size(size)
            .line_height(LineHeight::Absolute(height.into()))
            .wrapping(Wrapping::WordOrGlyph)
            .color(ink(color))
    };
    let when = words(n.when.clone(), type_::TEXT, type_::SMALL, ink(p.ink_2));
    let from = match of {
        0 => from(p, slot, g, when.into(), known_width(&n.when, type_::TEXT, type_::SMALL.0), on_touch),
        _ => when.into(),
    };
    let (pill, on_pill) = if n.counts { (p.red, p.on_red) } else { (p.swirl[2], p.on_swirl_3) };
    let title = container(wrapped(&n.title, TITLE, if n.urgent { on_pill } else { p.ink })).padding([0.0, TEXT]);
    let title = Face::new(title);
    let title = match (n.urgent, n.opens) {
        (true, _) => title.plate(chip(slot, pill)),
        (_, true) => title.hover(chip(slot, p.plate_hi)),
        _ => title,
    };
    let title = title.on_press(if n.opens { click(Click::Open) } else { None });
    let body = (!n.body.is_empty()).then(|| container(wrapped(&n.body, type_::SMALL, p.ink)).padding(Padding::ZERO.left(TEXT)));
    let action = n.action.clone().map(|label| {
        let label = container(words(label, type_::LETTERING, type_::MENU_SM, ink(p.accent))).padding(Padding::ZERO.top(3.0));
        let face = Face::new(label).hover(chip(slot + 1, p.plate_hi)).on_press(click(Click::Action(0)));
        container(face).padding(Padding::ZERO.left(TEXT)).max_width(INNER - CROSS).clip(true)
    });
    let cross = container(icon(lettering::CROSS, CROSS_SIZE, ink(p.accent))).center(CROSS);
    let cross = Face::new(cross).hover(chip(slot + 2, p.plate_hi)).on_press(match g.open || g.notes.len() == 1 {
        true => click(Click::Dismiss),
        false => Some(on_touch(Touch::DismissApp(g.key.clone()))),
    });
    let lines = column![container(from).padding(Padding::ZERO.left(TEXT)), title, body, action].width(Length::Fill);
    let row = Face::new(row![lines, cross].padding(Padding { top: if of == 0 { NOTE_PAD } else { 0.0 }, bottom: NOTE_PAD, ..Padding::ZERO })).drop(drop);
    // A plate, not a filled container: that one would lie under the plate.
    let slit = (i > 0 && of == 0).then(|| {
        let line = Space::new().width(INNER).height(size::SPACE_1);
        Face::new(line).plate(Plate { radii: [[0.0; 2]; 4], ..chip(slot + 3, p.ground) })
    });
    column![slit, row].width(INNER).into()
}

/// The emblem, when there is room for it. It is a fixture: it stays where it
/// is while the list around it slides.
fn emblem<'a, Message: 'a>(p: &Palette, mark: MarkView, strayed: f32) -> Element<'a, Message> {
    let p = p.clone();
    responsive(move |size| {
        let height = mark.which.size().1;
        if size.height < height {
            return Space::new().into();
        }
        let y = ((size.height - height) / 2.0).round();
        pin(mark::view(&mark, &p)).x(PAD - MARGIN - strayed).y(y - MARGIN).into()
    })
    .into()
}
