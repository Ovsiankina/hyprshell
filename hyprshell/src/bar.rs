//! The bottom bar: a strip of the sheet with small square cells that never
//! move, and two low windows onto the paint between them.

use crate::edge::notches;
use crate::hit::Hit;
use crate::lettering::width_in;
use crate::quads::{Quads, Shape};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::media::Do;
use hyprshell_core::osd::Part;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{BarView, VitalView};
use hyprshell_core::readout::Touch;
use hyprshell_core::vitals::trace::Trace;
use hyprshell_core::vitals::{Level, Vital};
use hyprshell_core::workspaces::{WorkspaceDot, WorkspaceState};
use iced::alignment::{Horizontal, Vertical};
use iced::font::{Family, Weight};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Space, container, mouse_area, responsive, row, shader, stack, svg, text};
use iced::{Background, Border, Color, Element, Font, Length, Padding, Rectangle, Size, border};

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
const VITAL: f32 = 124.0;
const VITAL_GAP: f32 = 2.0;
/// One numbered dot of the workspaces: its box and the dot inside.
const DOT_BOX: f32 = 24.0;
const DOT: f32 = 20.0;
/// What is playing gets this much room at most.
const MEDIA_MAX: f32 = 200.0;
const ICON: f32 = 16.0;

const NOTE: &[u8] = include_bytes!("../assets/icons/note.svg");
const BELL: &[u8] = include_bytes!("../assets/icons/bell.svg");
const CLOUD: &[u8] = include_bytes!("../assets/icons/cloud.svg");
const WIRED: &[u8] = include_bytes!("../assets/icons/wired.svg");
const BLUETOOTH: &[u8] = include_bytes!("../assets/icons/bluetooth.svg");

pub fn view<'a, Message: Clone + 'a>(
    v: &BarView,
    on_workspace: fn(u32) -> Message,
    on_vital: impl Fn(Vital, Touch) -> Message,
    on_media: impl Fn(Do) -> Message,
    // The pointer on the timer, and the middle button.
    on_timer: impl Fn(Touch) -> Message,
    on_pause: Message,
    on_stop: Message,
    on_status: Message,
    on_upgrade: impl Fn(bool) -> Message,
    // In notches upwards.
    on_wheel: impl Fn(Part, f32) -> Message + Clone + 'a,
    // The left button where the bar has nothing else to press, the right one
    // over the workspaces and the weather.
    on_press: impl Fn(Part) -> Message,
    on_weather: Message,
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
        .spacing(PAD)
        .align_y(Vertical::Center),
    )
    .padding(Padding::ZERO.left(4.0).right(6.0))
    .center_y(Length::Fill)
    // The title is the first thing to be cut short: it never takes more
    // than 46% of its side, nor the room of a cell.
    .max_width(title_room(v))
    .clip(true);

    // As in Quickshell. The left button waits for the popup; the back button,
    // for the track before, reaches iced as a left one (`iced_exwlshell`).
    let media = v.media.clone().map(|playing| {
        let shown = cell(
            p.ground,
            row![
                icon(NOTE, p.ink),
                container(line(playing, plain, type_::BAR, p.ink).wrapping(Wrapping::None))
                    .max_width(MEDIA_MAX - 2.0 * PAD - ICON - GAP)
                    .clip(true),
            ]
            .spacing(GAP)
            .align_y(Vertical::Center),
        );
        stack![mouse_area(shown).on_middle_press(on_media(Do::PlayPause)).on_right_press(on_media(Do::Next)), Hit]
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
        let shown = cell(fill, row![icon(crate::icons::HOUR, on), line(t.text, bold(), type_::BAR, on)].spacing(GAP).align_y(Vertical::Center));
        let area = mouse_area(shown).on_enter(on_timer(Touch::Enter)).on_exit(on_timer(Touch::Leave)).on_press(on_timer(Touch::Press));
        stack![area.on_middle_press(on_pause), Hit]
    });
    let updates = v.updates.map(|u| {
        let count = |n: Option<u32>, of: &'static str| {
            n.map(|n| row![line(n.to_string(), bold(), type_::BAR, p.ink), line(of, plain, type_::BAR, p.ink)].spacing(4.0))
        };
        let rule = Quads {
            size: Size::new(1.0, 12.0),
            shapes: vec![(Rectangle::with_size(Size::new(1.0, 12.0)), 0.0, ink(Rgba { a: 0.5, ..p.ink_2 }))],
        };
        let shown = cell(
            p.ground,
            row![count(u.pacman, "pacman"), (u.pacman.is_some() && u.aur.is_some()).then_some(rule), count(u.aur, "aur")]
                .spacing(GAP)
                .align_y(Vertical::Center),
        );
        stack![mouse_area(shown).on_press(on_upgrade(true)).on_right_press(on_upgrade(false)), Hit]
    });
    let count = v.notes.map(|(n, urgent)| {
        let (fill, on) = if urgent { (p.swirl[2], p.on_swirl_3) } else { (p.swirl[1], p.on_swirl_2) };
        let fill = ink(fill);
        let number = text(n.to_string()).font(bold()).size(13.0).line_height(LineHeight::Absolute(13.0.into())).color(ink(on));
        let count = container(number).padding([0.0, 5.0]).center_y(16.0);
        // At least 18 wide, which one digit does not fill.
        let count = if n < 10 { count.center_x(18.0) } else { count };
        count.style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { radius: 3.0.into(), ..Default::default() },
            ..Default::default()
        })
    });
    let weather = v.weather.clone().map(|degrees| {
        let shown = cell(p.ground, row![icon(CLOUD, p.ink), line(degrees, plain, type_::BAR, p.ink)].spacing(GAP).align_y(Vertical::Center));
        mouse_area(shown).on_press(on_press(Part::Right)).on_right_press(on_weather)
    });
    // What is off or not connected is as faint as the rule between two counts.
    let off = Rgba { a: 0.5, ..p.ink_2 };
    let link = |bytes, on| crate::lettering::icon(bytes, ICON, ink(if on { p.ink } else { off }));
    // A click opens the control menu, which has the list.
    let bell = row![icon(BELL, p.ink), count, link(WIRED, v.internet), v.bluetooth.map(|on| link(BLUETOOTH, on))].spacing(GAP).align_y(Vertical::Center);
    let status = stack![mouse_area(cell(p.ground, bell)).on_press(on_status), Hit];

    // The cells are there from the first frame and gone at once; only the
    // sheet and the windows move.
    let cells = v.cells;
    let left = row![
        cells.then(|| mouse_area(title).on_press(on_press(Part::Left))),
        mouse_area(window(v, 0, [0.2, 0.4], 18.0, (Kind::Rake, End::Right))).on_press(on_press(Part::Left)),
        media.filter(|_| cells),
        (cells && !v.vitals.is_empty()).then(|| vitals(p, &v.vitals, on_vital)),
    ]
    .spacing(size::SPACE_2)
    .padding(Padding::ZERO.left(EDGE));
    let right = row![
        recording.filter(|_| cells),
        timer.filter(|_| cells),
        cells.then(|| mouse_area(clock).on_press(on_press(Part::Right))),
        weather.filter(|_| cells),
        mouse_area(window(v, 1, [0.72, 0.6], 39.0, (Kind::Slash, End::Left))).on_press(on_press(Part::Right)),
        updates.filter(|_| cells),
        cells.then_some(status),
    ]
    .spacing(size::SPACE_2)
    .padding(Padding::ZERO.right(EDGE));
    let centre: Element<'a, Message> = match cells && !v.workspaces.is_empty() {
        true => {
            let on_wheel = on_wheel.clone();
            mouse_area(workspaces(p, &v.workspaces, on_workspace))
                .on_scroll(move |delta| on_wheel(Part::Centre, notches(delta)))
                .on_right_press(on_press(Part::Centre))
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
        let area = mouse_area(cells_of).on_scroll(move |delta| on_wheel(part, notches(delta)));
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

fn centre_width(v: &BarView) -> f32 {
    2.0 * 4.0 + DOT_BOX * v.workspaces.len().max(1) as f32
}

/// Where a cell of the vitals starts, from the left edge of the output: they
/// end where the workspaces' side begins.
pub fn vital_left(v: &BarView, index: usize) -> f32 {
    let row = v.vitals.len() as f32 * (VITAL + VITAL_GAP) - VITAL_GAP;
    (v.output.0 as f32 - centre_width(v)) / 2.0 - size::SPACE_2 - row + index as f32 * (VITAL + VITAL_GAP)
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
    let n = v.vitals.len() as f32;
    let vitals = if v.vitals.is_empty() { 0.0 } else { n * VITAL + (n - 1.0) * VITAL_GAP + size::SPACE_2 };
    let media = if v.media.is_some() { MEDIA_MAX + size::SPACE_2 } else { 0.0 };
    (side * 0.46).min(side - vitals - media - size::SPACE_2).max(0.0)
}

/// A cell: the same shape everywhere, `ground` on the bar's `plate`.
fn cell<'a, Message: 'a>(fill: Rgba, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    shaped(fill, size::CELL.into(), None, content)
}

fn shaped<'a, Message: 'a>(
    fill: Rgba,
    radius: border::Radius,
    width: Option<f32>,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let fill = ink(fill);
    let inner = container(content)
        .height(size::CELL_HEIGHT)
        .padding(Padding::ZERO.left(PAD).right(PAD))
        .align_y(Vertical::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { radius, ..Default::default() },
            ..Default::default()
        });
    let inner = match width {
        Some(width) => inner.width(width),
        None => inner,
    };
    container(inner).center_y(Length::Fill).into()
}

/// One row of equal cells cut by gaps, with cell corners only at its ends.
fn vitals<'a, Message: Clone + 'a>(p: &Palette, cells: &[VitalView], on_touch: impl Fn(Vital, Touch) -> Message) -> Element<'a, Message> {
    let last = cells.len().saturating_sub(1);
    let row = cells.iter().enumerate().map(|(i, vital)| {
        // The level changes the whole cell; the number stays readable in each.
        let (fill, on, unlit) = match vital.level {
            Level::Normal => (if vital.open { p.plate_hi } else { p.ground }, p.ink, p.slit),
            Level::Heavy => (p.swirl[2], p.on_swirl_3, Rgba { a: 0.18, ..p.on_swirl_3 }),
            Level::Critical => (p.red, p.on_red, Rgba { a: 0.28, ..p.on_red }),
        };
        let lit = if vital.level == Level::Normal { p.accent } else { on };
        let radius = border::Radius::default()
            .left(if i == 0 { size::CELL } else { 0.0 })
            .right(if i == last { size::CELL } else { 0.0 });
        let shape = shaped(
            fill,
            radius,
            Some(VITAL),
            row![
                line(vital.name, Font::with_name(type_::TEXT), type_::BAR, on),
                // The number ends where the trace begins, whatever its width.
                container(line(vital.text.clone(), bold(), type_::BAR, on))
                    .width(Length::Fill)
                    .align_x(Horizontal::Right)
                    .padding(Padding::ZERO.right(GAP)),
                trace(&vital.trace, 3.0, ink(lit), ink(unlit)),
            ]
            .align_y(Vertical::Center),
        );
        let on = |touch| on_touch(vital.vital, touch);
        let area = mouse_area(shape).on_enter(on(Touch::Enter)).on_exit(on(Touch::Leave)).on_press(on(Touch::Press));
        container(stack![area, Hit]).height(size::CELL_HEIGHT).into()
    });
    let row = iced::widget::Row::with_children(row).spacing(VITAL_GAP);
    container(row).center_y(Length::Fill).into()
}

/// The heartbeat on its dot matrix.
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
        let x = i as f32 * DOT_BOX;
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
        let rect = Rectangle { x: i as f32 * DOT_BOX + inset, y: inset, width: DOT, height: DOT };
        shapes.push((rect, DOT / 2.0, ink(fill)));
    }
    let numbers = dots.iter().map(|dot| {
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
        mouse_area(container(number).center(DOT_BOX)).on_press(on_press(dot.number)).into()
    });
    let ground = ink(p.ground);
    let width = DOT_BOX * dots.len() as f32;
    container(
        container(stack![
            Quads { size: Size::new(width, DOT_BOX), shapes },
            iced::widget::Row::with_children(numbers),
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
