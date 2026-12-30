//! The bottom bar: a strip of the sheet with small square cells that never
//! move, and two low windows onto the paint between them.

use crate::edge::notches;
use crate::icons;
use crate::lettering::{known_width, width_in};
use crate::graph::Graph;
use crate::hit::Hit;
use crate::quads::{Quads, Shape};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::media::Do;
use hyprshell_core::osd::Part;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::tray::{Button, Hand};
use hyprshell_core::view::{BarView, TrayView, VitalView};
use hyprshell_core::readout::{Cell, Touch};
use hyprshell_core::vitals::trace::{CELL, Trace};
use hyprshell_core::vitals::{Level, Vital};
use hyprshell_core::workspaces::{GROUP, WorkspaceDot, WorkspaceState};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget};
use iced::alignment::{Horizontal, Vertical};
use iced::font::{Family, Weight};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Space, button, container, image, mouse_area, responsive, row, shader, stack, svg, text};
use iced::{Background, Border, Color, Element, Font, Length, Padding, Rectangle, Renderer, Size, Theme, border, mouse};

pub const HEIGHT: u32 = size::BAR_HEIGHT as u32;

/// The gap at both ends of the bar.
const EDGE: f32 = 8.0;
/// Padding left and right inside a cell, and the gap between its parts.
const PAD: f32 = 8.0;
const GAP: f32 = 7.0;
/// A swirl window sits this far below the top of the bar and is flush with
/// the bottom.
const WINDOW_TOP: f32 = 7.0;
/// Field units across the output's diagonal, for these thin windows.
const UNITS: f32 = 74.0;
/// One heartbeat cell, and the gap that cuts the row of them.
const VITAL: f32 = 139.0;
const VITAL_GAP: f32 = 2.0;
/// About as much as the battery takes, which is only its number.
const PLAIN: f32 = 70.0;
/// One numbered dot of the workspaces: its box and the dot inside.
const DOT_BOX: f32 = 24.0;
const DOT: f32 = 20.0;
/// Between two groups of them.
const DOT_GAP: f32 = size::SPACE_3;
/// What is playing gets this much room at most.
const MEDIA_MAX: f32 = 200.0;
const MEDIA_TEXT: f32 = MEDIA_MAX - 2.0 * PAD - ICON - GAP;
const ICON: f32 = 16.0;
/// The small cover takes the room of the note and the padding before it, so
/// the cell is as wide with either. Paused it is this much there.
const ART: f32 = hyprshell_core::pictures::ART as f32;
const _: () = assert!(ART == PAD + ICON && ART == size::CELL_HEIGHT);
const ART_PAUSED: f32 = 0.5;
/// Between the app's name and the rest of its title: a wide and a thin space.
const TITLE_GAP: f32 = 6.3;
/// The tray: padding, one icon, one that wants something, its height.
const TRAY_PAD: f32 = 3.0;
const TRAY: f32 = 24.0;
const WANTS: (f32, f32) = (22.0, 20.0);
/// The number beside the bell: padding and least width.
const COUNT: (f32, f32) = (5.0, 18.0);

const NOTE: &[u8] = include_bytes!("../assets/icons/note.svg");
const BELL: &[u8] = include_bytes!("../assets/icons/bell.svg");
const BELL_QUIET: &[u8] = include_bytes!("../assets/icons/quiet.svg");
const WIRED: &[u8] = include_bytes!("../assets/icons/wired.svg");
const BLUETOOTH: &[u8] = include_bytes!("../assets/icons/bluetooth.svg");

pub fn view<'a, Message: Clone + 'a>(
    v: &BarView,
    // The small cover of what is playing.
    art: Option<&image::Handle>,
    on_workspace: fn(u32) -> Message,
    // The pointer on a cell with a readout.
    on_cell: impl Fn(Cell, Touch) -> Message,
    on_media: impl Fn(Do) -> Message,
    // The pointer on the timer, and the middle button.
    on_timer: impl Fn(Touch) -> Message,
    on_pause: Message,
    on_stop: Message,
    on_status: Message,
    on_upgrade: impl Fn(bool) -> Message,
    // In notches upwards.
    on_wheel: impl Fn(Part, f32) -> Message + Clone + 'a,
    on_weather: Message,
    on_tray: impl Fn(Hand) -> Message + 'a,
    // Whether the pointer is on the bar, for one that hides by itself.
    on_pointer: Option<impl Fn(bool) -> Message>,
) -> Element<'a, Message> {
    let p = &v.palette;
    let plain = Font::with_name(type_::TEXT);
    let lettering = Font::with_name(type_::LETTERING);

    // The focused window has no cell: its app in lettering, the rest plain.
    let title = container(
        row![
            line(v.window.app.clone(), lettering, type_::HEAD, p.ink),
            (!v.window.rest.is_empty()).then(|| line(v.window.rest.clone(), plain, type_::BAR, p.ink_2).wrapping(Wrapping::None)),
        ]
        .spacing(TITLE_GAP)
        .align_y(Vertical::Center),
    )
    .padding(Padding::ZERO.left(4.0).right(6.0))
    .center_y(Length::Fill)
    // The title is the first thing to be cut short: it never takes more
    // than 46% of its side, nor the room of a cell.
    .max_width(title_room(v))
    .clip(true);

    // Its readout opens under the pointer, and the left button pins that.
    let opens = |cell: Cell, left: f32, content: Element<'a, Message>| {
        let on = |touch| on_cell(cell, touch);
        mouse_area(lifts(p, v.open == Some(cell), left, content, on(Touch::Press))).on_enter(on(Touch::Enter)).on_exit(on(Touch::Leave))
    };
    // As in Quickshell; its back button, for the track before, reaches iced as
    // a left one (`iced_exwlshell`). Paused the cell is quieter, and stays.
    let (note, on_media_cell) = if v.playing { (NOTE, p.ink) } else { (icons::PAUSE, p.ink_2) };
    let media = v.media.clone().map(|playing| {
        let art = art.filter(|_| v.art.is_some());
        let before: Element<'a, Message> = match art {
            Some(art) => image(art.clone())
                .width(ART)
                .height(ART)
                .filter_method(image::FilterMethod::Nearest)
                // All four: for the left ones alone iced rounds the right ones.
                .border_radius(size::CELL)
                .opacity(if v.playing { 1.0 } else { ART_PAUSED })
                .into(),
            None => icon(note, on_media_cell).into(),
        };
        let shown = row![
            before,
            container(line(playing, plain, type_::BAR, on_media_cell).wrapping(Wrapping::None))
                .max_width(MEDIA_TEXT)
                .clip(true),
        ]
        .spacing(GAP)
        .align_y(Vertical::Center);
        opens(Cell::Music, if art.is_some() { 0.0 } else { PAD }, shown.into()).on_middle_press(on_media(Do::PlayPause)).on_right_press(on_media(Do::Next))
    });

    let clock = cell(
        p.ground,
        row![
            // The lettering sits a pixel low next to plain text.
            container(line(v.time.clone(), lettering, type_::MENU_XS, p.ink)).padding(Padding::ZERO.top(1.0)),
            line(v.date.clone(), plain, type_::BAR, p.ink_2),
        ]
        .spacing(GAP),
    );

    // A click on it ends the recording.
    let recording = v.recording.clone().map(|time| {
        let on = p.on_swirl_3;
        let words = row![icon(crate::snip::CAMERA, on), line(time, bold(), type_::BAR, on)].spacing(GAP).align_y(Vertical::Center);
        stack![mouse_area(cell(p.swirl[2], words)).on_press(on_stop), Hit]
    });
    let timer = v.timer.clone().map(|t| {
        let (fill, on) = match (t.over, t.open) {
            (true, _) => (p.swirl[2], p.on_swirl_3),
            (false, open) => (if open { p.plate_hi } else { p.ground }, if t.running { p.ink } else { p.ink_2 }),
        };
        let over = if t.over { fill } else { p.plate_hi };
        let shown = container(row![icon(icons::HOUR, on), line(t.text, bold(), type_::BAR, on)].spacing(GAP).align_y(Vertical::Center));
        let shown = lift(fill, over, size::CELL.into(), shown.align_y(Vertical::Center).height(size::CELL_HEIGHT), on_timer(Touch::Press));
        let area = mouse_area(shown.padding([0.0, PAD])).on_enter(on_timer(Touch::Enter)).on_exit(on_timer(Touch::Leave)).on_middle_press(on_pause);
        container(stack![area, Hit].height(size::CELL_HEIGHT)).center_y(Length::Fill)
    });
    let updates = v.updates.map(|u| {
        let count = |n: Option<u32>, of: &'static [u8]| {
            n.map(|n| row![icon(of, p.ink), line(n.to_string(), bold(), type_::BAR, p.ink)].spacing(size::SPACE_2).align_y(Vertical::Center))
        };
        let rule = Quads {
            size: Size::new(1.0, 12.0),
            shapes: vec![(Rectangle::with_size(Size::new(1.0, 12.0)), 0.0, ink(Rgba { a: 0.5, ..p.ink_2 }))],
        };
        let shown = row![count(u.pacman, icons::PACMAN), (u.pacman.is_some() && u.aur.is_some()).then_some(rule), count(u.aur, icons::ARCH)]
            .spacing(GAP)
            .align_y(Vertical::Center);
        mouse_area(lifts(p, false, PAD, shown, on_upgrade(true))).on_right_press(on_upgrade(false))
    });
    let count = v.notes.map(|(n, urgent)| {
        let (fill, on) = if urgent { (p.swirl[2], p.on_swirl_3) } else { (p.swirl[1], p.on_swirl_2) };
        let fill = ink(fill);
        let number = text(n.to_string()).font(bold()).size(13.0).line_height(LineHeight::Absolute(13.0.into())).color(ink(on));
        let count = container(number).padding([0.0, COUNT.0]).center_y(16.0);
        // At least 18 wide, which one digit does not fill.
        let count = if n < 10 { count.center_x(COUNT.1) } else { count };
        count.style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { radius: 3.0.into(), ..Default::default() },
            ..Default::default()
        })
    });
    let weather = v.weather.clone().map(|(sky, degrees)| {
        let shown = row![icon(crate::weather::icon(sky), p.ink), line(degrees, plain, type_::BAR, p.ink)].spacing(GAP).align_y(Vertical::Center);
        opens(Cell::Weather, PAD, shown.into()).on_right_press(on_weather)
    });
    // What is off or not connected is as faint as the rule between two counts.
    let off = Rgba { a: 0.5, ..p.ink_2 };
    let link = |bytes, on| crate::lettering::icon(bytes, ICON, ink(if on { p.ink } else { off }));
    // A click opens the control menu, which has the list.
    let bell = row![icon(if v.quiet { BELL_QUIET } else { BELL }, p.ink), count, link(WIRED, v.internet), v.bluetooth.map(|on| link(BLUETOOTH, on))].spacing(GAP).align_y(Vertical::Center);
    let status = lifts(p, false, PAD, bell, on_status.clone());
    // A click that no cell took is one elsewhere.
    let elsewhere = on_tray(Hand::Close);
    let tray = v.tray.as_ref().map(|t| tray(p, t, on_tray));

    // The cells are there from the first frame and gone at once; only the
    // sheet and the windows move. A cell that is gone keeps its room, or the
    // windows would fill it on their way out.
    let cells = v.cells;
    let kept = |cell: Element<'a, Message>| if cells { cell } else { Gone(cell).into() };
    let left = row![
        kept(title.into()),
        window(v, 0, [0.2, 0.4], 18.0, (Kind::Rake, End::Right)),
        media.map(|m| kept(m.into())),
        (!v.vitals.is_empty()).then(|| kept(vitals(p, &v.vitals, v.open, &on_cell))),
    ]
    .spacing(size::SPACE_2)
    .padding(Padding::ZERO.left(EDGE));
    let right = row![
        recording.map(|r| kept(r.into())),
        timer.map(|t| kept(t.into())),
        kept(mouse_area(clock).on_press(on_status.clone()).into()),
        weather.map(|w| kept(w.into())),
        mouse_area(window(v, 1, [0.72, 0.6], 39.0, (Kind::Slash, End::Left))).on_press(on_status.clone()),
        updates.map(|u| kept(u.into())),
        tray.map(kept),
        kept(status),
    ]
    .spacing(size::SPACE_2)
    .padding(Padding::ZERO.right(EDGE));
    let centre: Element<'a, Message> = match cells && !v.workspaces.is_empty() {
        true => {
            let on_wheel = on_wheel.clone();
            mouse_area(workspaces(p, &v.workspaces, on_workspace))
                .on_scroll(move |delta| on_wheel(Part::Centre, notches(delta)))
                .into()
        }
        false => Space::new().width(centre_width(v)).into(),
    };

    let plate = ink(p.plate);
    let sheet = container(Space::new())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(plate)), ..Default::default() });

    // The wheel works over a whole side, and a leaving bar takes no pointer.
    let side = |part: Part, cells_of: Element<'a, Message>| -> Element<'a, Message> {
        let on_wheel = on_wheel.clone();
        let area = mouse_area(cells_of).on_scroll(move |delta| on_wheel(part, notches(delta))).on_press(elsewhere.clone());
        stack![area, cells.then_some(Hit)].width(Length::FillPortion(1)).height(Length::Fill).into()
    };
    let bar = stack![
        container(sheet).padding(Padding::ZERO.top(v.rise * size::BAR_HEIGHT)),
        row![
            side(Part::Left, left.width(Length::Fill).height(Length::Fill).clip(true).into()),
            centre,
            side(Part::Right, right.width(Length::Fill).height(Length::Fill).clip(true).into()),
        ]
        .spacing(size::SPACE_2),
    ];
    match on_pointer {
        // Also between its cells, or the pointer would leave it there.
        Some(on) => stack![mouse_area(bar).on_enter(on(true)).on_exit(on(false)), Hit].into(),
        None => bar.into(),
    }
}

/// A cell of a leaving bar: its room, and nothing in it.
struct Gone<'a, Message>(Element<'a, Message>);

impl<Message> Widget<Message, Theme, Renderer> for Gone<'_, Message> {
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
        self.0.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(&self, _: &Tree, _: &mut Renderer, _: &Theme, _: &renderer::Style, _: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {}
}

impl<'a, Message: 'a> From<Gone<'a, Message>> for Element<'a, Message> {
    fn from(gone: Gone<'a, Message>) -> Self {
        Element::new(gone)
    }
}

fn centre_width(v: &BarView) -> f32 {
    2.0 * 4.0 + dots_width(v.workspaces.len().max(1))
}

/// Where the box of a dot begins in the row of them.
fn dot_left(i: usize) -> f32 {
    i as f32 * DOT_BOX + (i / GROUP as usize) as f32 * DOT_GAP
}

fn dots_width(count: usize) -> f32 {
    count.checked_sub(1).map_or(0.0, |last| dot_left(last) + DOT_BOX)
}

/// How wide a cell of the vitals is.
fn vital_width(vital: &VitalView) -> f32 {
    match vital.vital {
        Vital::Bat => 2.0 * PAD + GAP + known_width(vital.name, type_::TEXT, type_::BAR.0) + width_in(&vital.text, bold(), type_::BAR.0),
        _ => VITAL,
    }
}

/// Where the readout above a cell begins, from the left edge of the output:
/// where its cell does, or in the middle over the temperature. The cells on the
/// left end where the workspaces' side begins, those on the right begin there.
pub fn readout_left(v: &BarView, cell: Cell) -> f32 {
    let plain = |words: &str| width_in(words, Font::with_name(type_::TEXT), type_::BAR.0);
    let side = (v.output.0 as f32 - centre_width(v)) / 2.0 - size::SPACE_2;
    let vitals = |from: usize| v.vitals.iter().skip(from).map(|vital| vital_width(vital) + VITAL_GAP).sum::<f32>() - VITAL_GAP;
    let with_icon = |words: f32| 2.0 * PAD + ICON + GAP + words;
    match cell {
        Cell::Vital(vital) => side - vitals(v.vitals.iter().position(|cell| cell.vital == vital).unwrap_or(0)),
        Cell::Music => {
            let row = if v.vitals.is_empty() { 0.0 } else { vitals(0) + size::SPACE_2 };
            side - row - with_icon(plain(v.media.as_deref().unwrap_or_default()).min(MEDIA_TEXT))
        }
        Cell::Weather => {
            let counts = |text: &String| with_icon(width_in(text, bold(), type_::BAR.0)) + size::SPACE_2;
            let before = v.recording.as_ref().map_or(0.0, counts) + v.timer.as_ref().map_or(0.0, |t| counts(&t.text));
            let clock = 2.0 * PAD + width_in(&v.time, Font::with_name(type_::LETTERING), type_::MENU_XS.0) + GAP + plain(&v.date) + size::SPACE_2;
            let cell = with_icon(plain(v.weather.as_ref().map_or("", |(_, text)| text)));
            v.output.0 as f32 - side + before + clock + (cell - crate::readout::WIDE) / 2.0
        }
    }
}

/// The middle of one of the tray's cells, or of the whole tray, from the left
/// edge of the output. The status cell and the tray stand at the right end.
pub fn tray_middle(v: &BarView, index: Option<usize>) -> f32 {
    let count = v.notes.map_or(0.0, |(n, _)| GAP + if n < 10 { COUNT.1 } else { width_in(&n.to_string(), bold(), 13.0) + 2.0 * COUNT.0 });
    let links = if v.bluetooth.is_some() { 2.0 } else { 1.0 };
    let status = 2.0 * PAD + ICON + count + links * (GAP + ICON);
    let cells = v.tray.as_ref().map_or(&[][..], |t| &t.cells);
    let wide = |wants| if wants { WANTS.0 } else { TRAY };
    let all = 2.0 * TRAY_PAD + TRAY + cells.iter().map(|c| wide(c.wants)).sum::<f32>();
    let left = v.output.0 as f32 - EDGE - status - size::SPACE_2 - all;
    match index.and_then(|i| Some((i, cells.get(i)?))) {
        Some((i, cell)) => left + TRAY_PAD + cells[..i].iter().map(|c| wide(c.wants)).sum::<f32>() + wide(cell.wants) / 2.0,
        None => left + all / 2.0,
    }
}

/// The middle of the timer's cell, from the left edge of the output.
pub fn timer_middle(v: &BarView) -> f32 {
    let wide = |text: &str| 2.0 * PAD + ICON + GAP + width_in(text, bold(), type_::BAR.0);
    let before = v.recording.as_ref().map_or(0.0, |time| wide(time) + size::SPACE_2);
    let own = v.timer.as_ref().map_or(0.0, |t| wide(&t.text));
    (v.output.0 as f32 + centre_width(v)) / 2.0 + size::SPACE_2 + before + own / 2.0
}

/// How wide the focused window's name may be.
fn title_room(v: &BarView) -> f32 {
    let side = (v.output.0 as f32 - 2.0 * EDGE - centre_width(v) - 2.0 * size::SPACE_2) / 2.0;
    let wide = |vital: &VitalView| VITAL_GAP + if vital.vital == Vital::Bat { PLAIN } else { VITAL };
    let vitals = if v.vitals.is_empty() { 0.0 } else { v.vitals.iter().map(wide).sum::<f32>() - VITAL_GAP + size::SPACE_2 };
    let media = if v.media.is_some() { MEDIA_MAX + size::SPACE_2 } else { 0.0 };
    (side * 0.46).min(side - vitals - media - size::SPACE_2).max(0.0)
}

/// A cell: the same shape everywhere, `ground` on the bar's `plate`.
fn cell<'a, Message: 'a>(fill: Rgba, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let fill = ink(fill);
    let inner = container(content).height(size::CELL_HEIGHT).padding([0.0, PAD]).align_y(Vertical::Center).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: border::rounded(size::CELL),
        ..Default::default()
    });
    container(inner).center_y(Length::Fill).into()
}

/// A cell to press, which lifts under the pointer and while its readout is open.
/// `left` is the padding before what is in it.
fn lifts<'a, Message: Clone + 'a>(p: &Palette, open: bool, left: f32, content: impl Into<Element<'a, Message>>, on_press: Message) -> Element<'a, Message> {
    let content = container(content).align_y(Vertical::Center).height(size::CELL_HEIGHT);
    let cell = container(lift(if open { p.plate_hi } else { p.ground }, p.plate_hi, size::CELL.into(), content, on_press).padding(Padding::ZERO.left(left).right(PAD))).center_y(Length::Fill);
    stack![cell, Hit].into()
}

/// Something to press with one fill at rest and another under the pointer.
fn lift<'a, Message: Clone + 'a>(
    rest: Rgba,
    over: Rgba,
    radius: border::Radius,
    content: impl Into<Element<'a, Message>>,
    on_press: Message,
) -> iced::widget::Button<'a, Message> {
    let (rest, over) = (ink(rest), ink(over));
    button(content).padding(0).on_press(on_press).style(move |_, status| button::Style {
        background: Some(Background::Color(if matches!(status, button::Status::Hovered | button::Status::Pressed) { over } else { rest })),
        border: border::rounded(radius),
        ..Default::default()
    })
}

/// The programs of the tray and the arrow behind which all of them are.
fn tray<'a, Message: Clone + 'a>(p: &Palette, v: &TrayView, on: impl Fn(Hand) -> Message + 'a) -> Element<'a, Message> {
    let on = std::rc::Rc::new(on);
    let none = Rgba { a: 0.0, ..p.ground };
    let program = |cell: &hyprshell_core::view::TrayCell| {
        let (size, rest, over, color) = match cell.wants {
            true => (WANTS, p.swirl[2], p.swirl[2], p.on_swirl_3),
            false => ((TRAY, TRAY), none, p.plate_hi, p.ink),
        };
        let hand = |hand: fn(String, Button) -> Hand, button| on(hand(cell.key.clone(), button));
        let shown = container(crate::tray::icon(cell.ink.as_ref(), cell.letter, color)).center_x(size.0).center_y(size.1);
        let (scrolled, key) = (on.clone(), cell.key.clone());
        let area = mouse_area(lift(rest, over, size::CELL.into(), shown, hand(Hand::Press, Button::Left)))
            .on_enter(on(Hand::Enter(cell.key.clone())))
            .on_right_press(hand(Hand::Press, Button::Right))
            .on_middle_press(hand(Hand::Press, Button::Middle))
            .on_scroll(move |delta| scrolled(Hand::Scroll(key.clone(), notches(delta))));
        container(stack![area, Hit]).center_y(size::CELL_HEIGHT).into()
    };
    let arrow = container(icon(icons::UP, p.accent)).center(TRAY);
    let arrow = lift(if v.all { p.plate_hi } else { none }, p.plate_hi, size::CELL.into(), arrow, on(Hand::All));
    let ground = ink(p.ground);
    let row = iced::widget::Row::with_children(v.cells.iter().map(program)).push(stack![arrow, Hit]);
    let cell = container(row).padding([0.0, TRAY_PAD]).height(size::CELL_HEIGHT).style(move |_| container::Style {
        background: Some(Background::Color(ground)),
        border: border::rounded(size::CELL),
        ..Default::default()
    });
    let area = mouse_area(cell).on_exit(on(Hand::Leave));
    container(area).height(Length::Fill).align_y(Vertical::Center).into()
}

/// One row of equal cells cut by gaps, with cell corners only at its ends.
fn vitals<'a, Message: Clone + 'a>(p: &Palette, cells: &[VitalView], open: Option<Cell>, on_cell: &impl Fn(Cell, Touch) -> Message) -> Element<'a, Message> {
    let last = cells.len().saturating_sub(1);
    let row = cells.iter().enumerate().map(|(i, vital)| {
        let on_touch = |touch| on_cell(Cell::Vital(vital.vital), touch);
        // The level colors the heartbeat; only the worst fills the cell.
        let (fill, on, lit, unlit) = match vital.alarms {
            true => (p.red, p.on_red, p.on_red, Rgba { a: 0.28, ..p.on_red }),
            false => (if open == Some(Cell::Vital(vital.vital)) { p.plate_hi } else { vital.breath.unwrap_or(p.ground) }, p.ink, level_ink(p, vital.level), p.slit),
        };
        let radius = border::Radius::default()
            .left(if i == 0 { size::CELL } else { 0.0 })
            .right(if i == last { size::CELL } else { 0.0 });
        let name = line(vital.name, Font::with_name(type_::TEXT), type_::BAR, on);
        let number = line(vital.text.clone(), bold(), type_::BAR, on);
        let content: Element<'a, Message> = match vital.vital {
            // Its dots would say nothing: they are in the readout.
            Vital::Bat => {
                // As wide as the name it stands for, so that nothing moves at the plug.
                let wide = known_width(vital.name, type_::TEXT, type_::BAR.0);
                let name: Element<'a, Message> = if vital.charging { container(icon(icons::BOLT, on)).center_x(wide).into() } else { name.into() };
                row![name, number].spacing(GAP).align_y(Vertical::Center).into()
            }
            _ => row![
                name,
                // The number ends where the trace begins, whatever its width.
                container(number).width(Length::Fill).align_x(Horizontal::Right).padding(Padding::ZERO.right(GAP)),
                Graph::beat(i as u32, &vital.trace, CELL, lit, unlit),
            ]
            .align_y(Vertical::Center)
            .width(VITAL - 2.0 * PAD)
            .into(),
        };
        let over = if vital.alarms { fill } else { p.plate_hi };
        let content = container(content).align_y(Vertical::Center).height(size::CELL_HEIGHT);
        let shape = lift(fill, over, radius, content, on_touch(Touch::Press)).padding([0.0, PAD]);
        let area = mouse_area(shape).on_enter(on_touch(Touch::Enter)).on_exit(on_touch(Touch::Leave));
        container(stack![area, Hit]).height(size::CELL_HEIGHT).into()
    });
    let row = iced::widget::Row::with_children(row).spacing(VITAL_GAP);
    container(row).center_y(Length::Fill).into()
}

/// Green, yellow, red.
pub fn level_ink(p: &Palette, level: Level) -> Rgba {
    p.vitals[level as usize]
}

/// A heartbeat of few and large dots.
pub fn trace(trace: &Trace, pitch: f32, lit: Color, unlit: Color) -> Quads {
    let (cols, rows) = (trace.cols(), trace.rows());
    let shapes = (0..cols)
        .flat_map(|col| (0..rows).map(move |row| (col, row)))
        .map(|(col, row)| {
            let dot = trace.dot(col, row);
            let r = dot.radius * pitch;
            let centre = |i: usize| (i as f32 + 0.5) * pitch;
            let rect = Rectangle { x: centre(col) - r, y: centre(row) - r, width: 2.0 * r, height: 2.0 * r };
            (rect, r, if dot.lit { lit } else { unlit })
        })
        .collect();
    Quads { size: Size::new(cols as f32 * pitch, rows as f32 * pitch), shapes }
}

/// Numbered dots in one cell. Empty: the number only. Has windows: a dot.
/// Active: a solid dot. Neighbours that both have windows join up.
fn workspaces<'a, Message: Clone + 'a>(p: &Palette, dots: &[WorkspaceDot], on_press: fn(u32) -> Message) -> Element<'a, Message> {
    let inset = (DOT_BOX - DOT) / 2.0;
    let mut shapes: Vec<Shape> = Vec::new();
    for (i, dot) in dots.iter().enumerate() {
        let x = dot_left(i);
        if dot.joins_next {
            // A neck between the two dots, waisted to 3px in the middle.
            let (w, h) = (14.0_f32, 10.0_f32);
            for step in 0..w as usize {
                let off = (step as f32 + 0.5 - w / 2.0) / (w / 2.0);
                let cut = 3.5 * (1.0 - off * off).max(0.0).sqrt();
                let rect = Rectangle { x: x + DOT_BOX - 7.0 + step as f32, y: 7.0 + cut, width: 1.0, height: h - 2.0 * cut };
                shapes.push((rect, 0.0, ink(p.slit)));
            }
        }
    }
    for (i, dot) in dots.iter().enumerate() {
        let fill = match dot.state {
            WorkspaceState::Empty => continue,
            WorkspaceState::Occupied => p.slit,
            WorkspaceState::Active => p.accent_fill,
        };
        let rect = Rectangle { x: dot_left(i) + inset, y: inset, width: DOT, height: DOT };
        shapes.push((rect, DOT / 2.0, ink(fill)));
    }
    let numbered = |dot: &WorkspaceDot| {
        let color = match dot.state {
            WorkspaceState::Empty => p.ink_2,
            WorkspaceState::Occupied => p.ink,
            WorkspaceState::Active => p.on_accent,
        };
        let number = text(dot.number.to_string())
            .font(Font::with_name(type_::TEXT))
            .size(type_::BAR.0)
            .line_height(LineHeight::Absolute(type_::BAR.0.into()))
            .color(ink(color));
        // The ring around the dot under the pointer.
        let (fill, ring) = (ink(if dot.state == WorkspaceState::Active { p.accent_fill } else { p.plate_hi }), ink(p.accent));
        button(container(number).center(DOT_BOX))
            .padding(0)
            .on_press(on_press(dot.number))
            .style(move |_, status| match status {
                button::Status::Hovered | button::Status::Pressed => button::Style {
                    background: Some(Background::Color(fill)),
                    border: Border { color: ring, width: inset, radius: (DOT_BOX / 2.0).into() },
                    ..Default::default()
                },
                _ => button::Style { background: None, ..Default::default() },
            })
            .into()
    };
    let groups = dots.chunks(GROUP as usize).map(|group| iced::widget::Row::with_children(group.iter().map(numbered)).into());
    let ground = ink(p.ground);
    container(
        container(stack![
            Quads { size: Size::new(dots_width(dots.len()), DOT_BOX), shapes },
            iced::widget::Row::with_children(groups).spacing(DOT_GAP),
            Hit,
        ])
        .padding(Padding::ZERO.left(4.0).right(4.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(ground)),
            border: Border { radius: size::CELL.into(), ..Default::default() },
            ..Default::default()
        }),
    )
    .center_y(Length::Fill)
    .into()
}

/// A window onto the paint, cut at the end that points to the middle of the
/// bar. It takes whatever width the cells leave.
fn window<'a, Message: 'a>(v: &BarView, slot: u32, eye: [f32; 2], seed: f32, (kind, end): (Kind, End)) -> Element<'a, Message> {
    let Some(mode) = v.swirl else {
        return Space::new().width(Length::Fill).into();
    };
    let (out_w, out_h) = (v.output.0 as f32, v.output.1 as f32);
    let bar_h = size::BAR_HEIGHT;
    let screen = mode == SwirlMode::Screen;
    let small = [size::CORNER_SM_X, size::CORNER_SM_Y];
    let swirl = Swirl {
        slot,
        // One pattern for the whole screen has one moment too.
        phase: v.phase + if screen { 31.0 } else { seed },
        origin: if screen { [0.0, out_h - bar_h] } else { [0.0; 2] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [out_w * eye[0], bar_h * eye[1]] },
        diagonal: out_w.hypot(out_h),
        units: UNITS,
        radii: [small, small, [0.0; 2], [0.0; 2]],
        inset: [0.0; 4],
        inks: v.palette.swirl,
        dim: v.palette.swirl_dim,
        half: screen,
    };
    let (wide, drop) = (v.wide, v.drop * bar_h);
    // The window opens outward from the middle of its bottom edge, and
    // leaves downward. Its width is only known once it is laid out.
    let opening = responsive(move |size| {
        let inset = [(wide * size.height).max(drop).min(size.height), wide * size.width / 2.0, 0.0, wide * size.width / 2.0];
        shader(Swirl { inset, ..swirl.clone() }.cut(kind, end)).width(Length::Fill).height(Length::Fill).into()
    });
    container(container(opening).width(Length::Fill).height(bar_h - WINDOW_TOP))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Vertical::Bottom)
        .into()
}

fn icon<'a>(bytes: &'static [u8], color: Rgba) -> iced::widget::Svg<'a> {
    let color = ink(color);
    svg(svg::Handle::from_memory(bytes)).width(ICON).height(ICON).style(move |_, _| svg::Style { color: Some(color) })
}

pub fn bold() -> Font {
    Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT }
}

pub fn line<'a>(words: impl text::IntoFragment<'a>, font: Font, (size, height): (f32, f32), color: Rgba) -> iced::widget::Text<'a> {
    text(words).font(font).size(size).line_height(LineHeight::Absolute(height.into())).color(ink(color))
}

pub fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyprshell_core::clock::ClockTime;
    use hyprshell_core::config::Config;
    use hyprshell_core::state::State;
    use hyprshell_core::updates::Updates;
    use iced::advanced::renderer::Headless;
    use std::time::Duration;

    /// Every part of the two sides, as the bar lays them out.
    fn parts(v: &BarView) -> Vec<Rectangle> {
        let renderer = iced::futures::executor::block_on(<Renderer as Headless>::new(Font::DEFAULT, 16.0.into(), Some("tiny-skia"))).unwrap();
        let mut bar = view(v, None, |_| (), |_, _| (), |_| (), |_| (), (), (), (), |_| (), |_, _| (), (), |_| (), None::<fn(bool)>);
        let mut tree = Tree::new(&bar);
        let limits = layout::Limits::new(Size::ZERO, Size::new(v.output.0 as f32, size::BAR_HEIGHT));
        let node = bar.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let sides = node.children()[1].children();
        [&sides[0], &sides[2]].iter().flat_map(|side| side.children()[0].children()).map(|part| part.bounds()).collect()
    }

    #[test]
    fn the_buttons_of_the_workspaces_lie_on_their_dots() {
        crate::lettering::load_fonts();
        let mut s = State::new(Config::parse("[bar]\nautohide = false\n").unwrap(), ClockTime::hms(10, 9, 0), chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap());
        s.monitor_added("DP-2", (1920, 1080));
        for count in [1, 3, 4, 9, 10] {
            s.config.bar.workspaces = count;
            s.set_hypr(vec![hyprshell_core::hypr::Monitor { name: "DP-2".into(), ..Default::default() }], Vec::new(), &[]);
            let v = &s.view_model().bars["DP-2"];
            let renderer = iced::futures::executor::block_on(<Renderer as Headless>::new(Font::DEFAULT, 16.0.into(), Some("tiny-skia"))).unwrap();
            let mut cell = workspaces(&v.palette, &v.workspaces, |_| ());
            let mut tree = Tree::new(&cell);
            let node = cell.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, Size::new(1920.0, size::BAR_HEIGHT)));
            assert_eq!(node.size().width, centre_width(v), "{count} dots");
            let groups = &node.children()[0].children()[0].children()[1];
            let lefts: Vec<f32> = groups.children().iter().flat_map(|g| g.children().iter().map(|b| g.bounds().x + b.bounds().x)).collect();
            assert_eq!(lefts, (0..count as usize).map(dot_left).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_battery_that_charges_says_so_and_nothing_moves() {
        use hyprshell_core::vitals::Reading;
        crate::lettering::load_fonts();
        let mut s = State::new(Config::parse("[bar]\nautohide = false\n").unwrap(), ClockTime::hms(10, 9, 0), chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap());
        s.monitor_added("DP-2", (1920, 1080));
        let mut drawn = |charging| {
            s.set_vitals(vec![Reading::new(Vital::Bat, Some(64.0), charging)]);
            let v = s.view_model().bars["DP-2"].clone();
            let mut renderer = iced::futures::executor::block_on(<Renderer as Headless>::new(Font::DEFAULT, 16.0.into(), Some("tiny-skia"))).unwrap();
            let mut cells = vitals(&v.palette, &v.vitals, None, &|_, _| ());
            let mut tree = Tree::new(&cells);
            let size = Size::new(120.0, size::BAR_HEIGHT);
            let node = cells.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, size));
            assert_eq!(node.size().width, vital_width(&v.vitals[0]), "its readout stands over it");
            let whole = Rectangle::with_size(size);
            cells.as_widget().draw(&tree, &mut renderer, &Theme::Dark, &renderer::Style { text_color: Color::WHITE }, Layout::new(&node), mouse::Cursor::Unavailable, &whole);
            (node.size(), renderer.screenshot(Size::new(120, size::BAR_HEIGHT as u32), 1.0, Color::BLACK))
        };
        let (rests, charges) = (drawn(false), drawn(true));
        assert_eq!(rests.0, charges.0);
        assert!(rests.1 != charges.1, "it looks the same");
    }

    #[test]
    fn the_breath_fills_the_cell() {
        crate::lettering::load_fonts();
        let p = hyprshell_core::theme::DAY;
        let green = Rgba::from_rgba8(70, 180, 90, 255);
        let vital = VitalView { vital: Vital::Bat, name: "bat", text: "64%".into(), level: Level::Normal, alarms: false, charging: true, breath: Some(green), trace: Trace::new(CELL) };
        let fill = |vital: VitalView, open| {
            let mut renderer = iced::futures::executor::block_on(<Renderer as Headless>::new(Font::DEFAULT, 16.0.into(), Some("tiny-skia"))).unwrap();
            let cells = [vital];
            let mut row = vitals(&p, &cells, open, &|_, _| ());
            let mut tree = Tree::new(&row);
            let node = row.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, Size::new(120.0, size::BAR_HEIGHT)));
            row.as_widget().draw(&tree, &mut renderer, &Theme::Dark, &renderer::Style { text_color: Color::WHITE }, Layout::new(&node), mouse::Cursor::Unavailable, &Rectangle::with_size(Size::new(120.0, size::BAR_HEIGHT)));
            let shot = renderer.screenshot(Size::new(120, size::BAR_HEIGHT as u32), 1.0, Color::BLACK);
            let at = (16 * 120 + 4) * 4;
            Rgba::from_rgba8(shot[at], shot[at + 1], shot[at + 2], 255).hex()
        };
        assert_eq!(fill(vital.clone(), None), green.hex());
        assert_eq!(fill(vital.clone(), Some(Cell::Vital(Vital::Bat))), p.plate_hi.hex(), "its readout is open");
        assert_eq!(fill(VitalView { alarms: true, ..vital.clone() }, None), p.red.hex());
        assert_eq!(fill(VitalView { breath: None, ..vital }, None), p.ground.hex());
    }

    #[test]
    fn nothing_in_a_leaving_bar_changes_its_width() {
        crate::lettering::load_fonts();
        let mut s = State::new(Config::parse("[bar]\nautohide = false\n").unwrap(), ClockTime::hms(10, 9, 0), chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap());
        s.monitor_added("DP-2", (1920, 1080));
        s.updates = Updates { pacman: Some(12), aur: None };
        for at in [5000, 9400] {
            s.now = Duration::from_millis(at);
            let stands = parts(&s.view_model().bars["DP-2"]);
            assert!(stands.len() >= 6 && stands.iter().all(|r| r.width > 0.0), "{stands:?}");
            s.toggle();
            for more in [0, 20, 40, 59] {
                s.now = Duration::from_millis(at + more);
                assert_eq!(parts(&s.view_model().bars["DP-2"]), stands, "{more} ms after it left");
            }
            // The next one leaves when its windows are half open.
            s.now = Duration::from_millis(9000);
            s.toggle();
        }
    }
}
