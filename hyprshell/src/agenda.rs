//! The bottom of the control menu: a month, a to do list and one timer on a
//! plate of fixed height, one page at a time.

use crate::face::Face;
use crate::lettering::{self, CROSS_SIZE, OUTLINE, chip, faded, field, icon, ink, known_width, outlined, words};
use crate::options::NOTCH;
use crate::plate::Plate;
use hyprshell_core::agenda::{Day, DayKind, Hand, MonthView, Page, Tab, Task, WEEKDAYS};
use hyprshell_core::notify::fit;
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::alignment::Vertical;
use iced::font::{Family, Weight};
use iced::mouse::ScrollDelta;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Column, Row, Space, column, container, mouse_area, pin, row, scrollable, stack};
use iced::{Element, Font, Length, Padding};

/// The field for a new task.
pub const FIELD: &str = "task";

const WIDTH: f32 = 320.0;
/// The words of the tabs, and what is around them.
const TAB: (f32, f32) = (20.0, 30.0);
const TAB_PAD: f32 = 2.0;
/// Where the first word starts, and from the end of one to the next.
const TAB_X: f32 = 12.0;
const TAB_GAP: f32 = 14.0 + 2.0 * TAB_PAD;
/// The line under the tabs: the month, the field.
const HEAD: f32 = 32.0;
const TEXT: f32 = 12.0;
const CROSS: f32 = 30.0;
const DAY: (f32, f32) = (44.0, 28.0);
const DAY_TEXT: (f32, f32) = (17.0, 24.0);
/// A day of another month.
const OUT: f32 = 0.62;
const TASK: f32 = 34.0;
const LINK: (f32, f32) = (30.0, 14.0);
const LINK_GAP: f32 = 10.0;
const FACE: (f32, f32) = (60.0, 84.0);
/// Where the value of a row starts.
const VALUE: f32 = 134.0;

/// Slots of the plates.
const TAB_SLOT: u32 = 700;
const MONTH_SLOT: u32 = 704;
const TODAY_SLOT: u32 = 707;
const ADD_SLOT: u32 = 708;
const TIMER_SLOT: u32 = 709;
const TASK_SLOT: u32 = 10_000;

/// `drops` is how far above its place each part still is: the tabs, the line
/// under them, the seven rows of the month.
pub fn view<'a, Message: Clone + 'a>(p: &Palette, page: &Page, drops: &[f32], on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let drop = |i: usize| drops.get(i).copied().unwrap_or(0.0);
    let shown = match page {
        Page::Calendar(_) => Tab::Calendar,
        Page::ToDo { .. } => Tab::ToDo,
        Page::Timer { .. } => Tab::Timer,
        Page::Pomodoro(_) => Tab::Pomodoro,
        Page::Stopwatch(_) => Tab::Stopwatch,
        Page::Notes { .. } => Tab::Notes,
    };
    let mut tabs = stack![Space::new().width(WIDTH).height(TAB.1 + size::SPACE_2)];
    let mut x = TAB_X;
    for (i, tab) in Tab::ALL.iter().enumerate() {
        let (face, at) = match *tab == shown {
            true => (Face::new(outlined(tab.name(), TAB, ink(p.on_accent), ink(p.accent_fill))), x - OUTLINE),
            false => {
                let word = words(tab.name().into(), type_::LETTERING, TAB, ink(p.accent));
                (Face::new(container(word).padding([0.0, TAB_PAD])).hover(chip(TAB_SLOT + i as u32, p.plate_hi)), x - TAB_PAD)
            }
        };
        tabs = tabs.push(pin(face.on_press(Some(on(Hand::Turn(*tab)))).drop(drop(i))).x(at));
        x += known_width(tab.name(), type_::LETTERING, TAB.0) + TAB_GAP;
    }
    let page = match page {
        Page::Calendar(month) => calendar(p, month, drop, on),
        Page::ToDo { tasks, draft, typing } => todo(p, tasks, draft, *typing, drop, on),
        Page::Timer { face, minutes, running } => timer(p, face, *minutes, *running, drop, on),
        // Not in `Tab::ALL`: they wait for their design.
        Page::Pomodoro(_) | Page::Stopwatch(_) | Page::Notes { .. } => Space::new().into(),
    };
    column![tabs, page].width(WIDTH).into()
}

fn calendar<'a, Message: Clone + 'a>(p: &Palette, month: &MonthView, drop: impl Fn(usize) -> f32, on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let arrow = |i: u32, bytes, hand| {
        let mark = container(icon(bytes, 16.0, ink(p.accent))).center(CROSS);
        Face::new(mark).hover(chip(MONTH_SLOT + i, p.plate_hi)).on_press(Some(on(hand))).drop(drop(3))
    };
    let title = container(words(month.title.clone(), type_::LETTERING, type_::HEAD, ink(p.ink))).width(Length::Fill);
    let head = row![
        Face::new(title).on_press(Some(on(Hand::Today))).drop(drop(3)),
        arrow(0, include_bytes!("../assets/icons/month-prev.svg"), Hand::Previous),
        arrow(1, include_bytes!("../assets/icons/month-next.svg"), Hand::Next),
    ]
    .height(HEAD)
    .padding(Padding::ZERO.left(TEXT))
    .align_y(Vertical::Center);
    let cell = |text| container(text).center_x(DAY.0).center_y(DAY.1);
    let names = WEEKDAYS.iter().map(|day| cell(words((*day).into(), type_::TEXT, DAY_TEXT, ink(p.ink_2))).into());
    let day = |day: &Day| -> Element<'a, Message> {
        let number = |color| words(day.number.to_string(), type_::TEXT, DAY_TEXT, color);
        match day.kind {
            DayKind::In => cell(number(ink(p.ink))).into(),
            DayKind::Out => cell(number(faded(p.ink_2, OUT))).into(),
            DayKind::Today => {
                let bold = Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT };
                Face::new(cell(number(ink(p.on_accent)).font(bold))).plate(chip(TODAY_SLOT, p.accent_fill)).into()
            }
        }
    };
    let weeks = month.weeks.iter().map(|week| Row::with_children(week.iter().map(day)));
    let rows = std::iter::once(Row::with_children(names)).chain(weeks).enumerate();
    let grid = Column::with_children(rows.map(|(i, row)| Face::new(row).drop(drop(4 + i)).into()));
    let scroll = move |delta| {
        on(Hand::Scroll(match delta {
            ScrollDelta::Lines { y, .. } => y,
            ScrollDelta::Pixels { y, .. } => y / NOTCH,
        }))
    };
    mouse_area(column![head, container(grid).padding([0.0, size::SPACE_2])]).on_scroll(scroll).into()
}

fn todo<'a, Message: Clone + 'a>(
    p: &Palette,
    tasks: &[Task],
    draft: &str,
    typing: bool,
    drop: impl Fn(usize) -> f32,
    on: impl Fn(Hand) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    let add = (!draft.trim().is_empty()).then(|| {
        let word = container(words("add".into(), type_::LETTERING, TAB, ink(p.accent))).padding([0.0, size::SPACE_2]);
        Face::new(word).hover(chip(ADD_SLOT, p.plate_hi)).on_press(Some(on(Hand::Add)))
    });
    // `add` needs 53px.
    let room = WIDTH - TEXT - if add.is_some() { 56.0 } else { 0.0 };
    let new: Element<'a, Message> = match typing {
        true => field(p, FIELD, draft, "new task", (type_::QUIET.0, HEAD), type_::OPTION, room, false, move |text| on(Hand::Draft(text)), on(Hand::Add)),
        false => {
            let rest = match draft {
                "" => words("new task".into(), type_::DOTS, (type_::QUIET.0, HEAD), ink(p.ink_2)),
                _ => words(draft.into(), type_::TEXT, (type_::OPTION.0, HEAD), ink(p.ink)),
            };
            Face::new(container(rest).width(room).height(HEAD).clip(true)).on_press(Some(on(Hand::Type))).drop(drop(3)).into()
        }
    };
    let head = row![new, Space::new().width(Length::Fill), add].height(HEAD).padding(Padding::ZERO.left(TEXT)).align_y(Vertical::Center);
    let rows = tasks.iter().enumerate().map(|(i, t)| {
        let slot = TASK_SLOT + 3 * i as u32;
        let room = WIDTH - CROSS - 2.0 * TEXT - LINK.0 - LINK_GAP;
        let text = fit(&t.text, room, 1, "…", |s| known_width(s, type_::TEXT, type_::BODY.0)).pop().unwrap_or_default();
        let wide = known_width(&text, type_::TEXT, type_::BODY.0);
        let color = if t.done { p.ink_2 } else { p.ink };
        // iced draws its own line through a text under the plate.
        let through = t.done.then(|| {
            let line = Space::new().width(wide).height(1.0);
            pin(Face::new(line).plate(Plate { radii: [[0.0; 2]; 4], ..chip(slot + 2, p.ink_2) })).y(13.0)
        });
        let text = stack![words(text, type_::TEXT, type_::BODY, ink(color)), through];
        let (link, link_color): (&'static [u8], _) = match t.done {
            true => (include_bytes!("../assets/icons/linked.svg"), p.accent),
            false => (include_bytes!("../assets/icons/unlinked.svg"), p.slit),
        };
        let link = icon(link, LINK.0, ink(link_color)).height(LINK.1);
        let task = row![link, text].spacing(LINK_GAP).padding([0.0, TEXT]).width(Length::Fill).height(TASK).align_y(Vertical::Center);
        let task = Face::new(task).hover(chip(slot, p.plate_hi)).on_press(Some(on(Hand::Tick(i))));
        let cross = container(icon(lettering::CROSS, CROSS_SIZE, ink(p.accent))).center(CROSS);
        let cross = Face::new(cross).hover(chip(slot + 1, p.plate_hi)).on_press(Some(on(Hand::Remove(i))));
        Face::new(row![task, cross].align_y(Vertical::Center)).drop(drop(4 + i)).into()
    });
    let list = scrollable(Column::with_children(rows)).direction(Direction::Vertical(Scrollbar::hidden())).width(WIDTH).height(Length::Fill);
    column![head, list].into()
}

fn timer<'a, Message: Clone + 'a>(
    p: &Palette,
    face: &str,
    minutes: u32,
    running: bool,
    drop: impl Fn(usize) -> f32,
    on: impl Fn(Hand) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    let face = container(words(face.into(), type_::LETTERING, FACE, ink(p.ink))).center_x(WIDTH).padding(Padding { top: 14.0, bottom: 6.0, ..Padding::ZERO });
    let option = |text: String| words(text, type_::TEXT, type_::OPTION, ink(p.ink));
    let length = row![option("length".into()), Space::new().width(Length::Fill), container(option(format!("{minutes} min"))).width(VALUE)]
        .width(WIDTH)
        .height(HEAD)
        .padding([0.0, TEXT])
        .align_y(Vertical::Center);
    let length = Face::new(length).hover(chip(TIMER_SLOT, p.plate_hi)).on_press(Some(on(Hand::Length))).drop(drop(4));
    let button = |i: u32, name: &str, hand| {
        let word = container(words(name.into(), type_::LETTERING, type_::MENU_SM, ink(p.accent))).padding([2.0, 4.0]);
        Face::new(word).hover(chip(TIMER_SLOT + 1 + i, p.plate_hi)).on_press(Some(on(hand))).drop(drop(5))
    };
    let pair = row![button(0, if running { "pause" } else { "start" }, Hand::Run), button(1, "reset", Hand::Reset)].spacing(22.0);
    column![Face::new(face).drop(drop(3)), length, container(pair).center_x(WIDTH).center_y(40.0)].into()
}
