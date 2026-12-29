//! The body of the system card: one panel cut by slits into cpu, gpu, memory,
//! disks, network and processes. Every number here is a place measured in
//! `docs/design/reference/geometry/game.txt`, from the corner of its section.

use crate::game::{Page, Pen, SMALL, SMALL_BOLD, WORD_22};
use crate::graph::{Graph, PITCH};
use crate::plate::Plate;
use crate::sheet::{BOLD, LETTERING, QUIET, TEXT, Type, fit, width};
use hyprshell_core::Rgba;
use hyprshell_core::game::{BarRow, CPU_DOTS, DOWN_DOTS, Dots, GPU_DOTS, MEMORY_DOTS, ROWS, Spot, SystemView, UP_DOTS};
use hyprshell_core::system::{Column, End};
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::{Rectangle, Size, Vector};

pub const HEIGHT: f32 = 795.0;
const WIDTH: f32 = 1352.0;
const SLIT: f32 = size::SPACE_1;
/// The list of processes and its filter, from the corner of the body.
const LIST: Vector = Vector::new(694.0, 310.0);
pub const FILTER_AT: Vector = Vector::new(LIST.x + 534.0, LIST.y + 9.0);
pub const FILTER_SIZE: Size = Size::new(110.0, 28.0);

const HEAD: Type = (LETTERING, type_::HEAD);
const NUMBER: Type = (BOLD, (20.0, 20.0));
const LINE: Type = (TEXT, (15.0, 18.0));
/// Inside a section: from its left edge to its content.
const LEFT: f32 = 14.0;

pub fn panel(pen: &Pen, part: impl Fn(usize, f32) -> Option<Page>, sheets: &mut Vec<Page>, v: &SystemView, joins: [f32; 3], typing: bool) {
    let p = pen.p;
    // Each section and the slits that part it from what comes after it.
    let all: [(f32, f32, &[(f32, f32, f32, f32)]); 6] = [
        (0.0, 0.0, &[(0.0, 168.0, WIDTH, SLIT)]),
        (0.0, 171.0, &[(0.0, 136.0, WIDTH, SLIT)]),
        (0.0, 310.0, &[(300.0, 0.0, SLIT, 306.0), (0.0, 306.0, 303.0, SLIT)]),
        (303.0, 310.0, &[(388.0, 0.0, SLIT, 306.0), (0.0, 306.0, 391.0, SLIT)]),
        (0.0, 619.0, &[(691.0, 0.0, SLIT, 176.0)]),
        (LIST.x, LIST.y, &[]),
    ];
    for (i, (x, y, slits)) in all.into_iter().enumerate() {
        let Some(mut page) = part(i, y) else { continue };
        page.at.x += x;
        for slit in slits {
            page.block(*slit, 0.0, p.ground);
        }
        match i {
            0 => cpu(&mut page, p, v),
            1 => gpu(&mut page, p, v),
            2 => memory(&mut page, p, v),
            3 => disks(&mut page, p, &v.disks),
            4 => network(&mut page, p, v),
            _ => processes(&mut page, pen, v, joins, typing),
        }
        sheets.push(page);
    }
}

fn head(page: &mut Page, p: &Palette, name: &str, sub: &str) {
    page.left(LEFT, 11.0, name, HEAD, p.ink);
    page.left(LEFT + width(name, HEAD) + 12.0, 13.0, sub, SMALL, p.ink_2);
}

fn graph(page: &mut Page, p: &Palette, slot: u32, (x, y): (f32, f32), columns: &[Dots], rows: usize) {
    let bounds = Rectangle { x, y, width: columns.len() as f32 * PITCH, height: rows as f32 * PITCH };
    let graph = Graph { slot, columns: columns.to_vec(), rows, down: false, lit: p.accent, hot: p.red, unlit: p.slit };
    page.graphs.push((bounds, graph));
}

/// A row of dots: how many, how wide each, and from one to the next.
fn meter(page: &mut Page, (x, y): (f32, f32), (dots, wide, step): (usize, f32, f32), lit: usize, on: Rgba, off: Rgba) {
    for i in 0..dots {
        page.block((x + i as f32 * step, y, wide, wide), wide / 2.0, if i < lit { on } else { off });
    }
}

fn cpu(page: &mut Page, p: &Palette, v: &SystemView) {
    head(page, p, "cpu", &v.cpu_sub);
    page.right(1338.0, 12.0, v.cpu_load.as_str(), NUMBER, p.ink);
    let mut x = 1338.0 - width(&v.cpu_load, NUMBER) - 14.0;
    for (name, value) in v.cpu_facts.iter().rev() {
        page.right(x, 14.0, value.as_str(), SMALL, p.ink);
        x -= width(value, SMALL) + 4.0;
        page.right(x, 14.0, *name, SMALL, p.ink_2);
        x -= width(name, SMALL) + 4.0;
    }
    graph(page, p, 0, (LEFT, 44.0), &v.cpu, CPU_DOTS);

    // The reference has four columns of four. More threads make the columns
    // longer: the 112 pixels of the graph's height are shared.
    // shortcut: past 28 threads the lines would touch; give them a fifth
    // column without temperatures on such a machine.
    let rows = v.threads.len().div_ceil(4).max(4);
    let step = 112.0 / rows as f32;
    for (i, t) in v.threads.iter().enumerate() {
        let (x, y) = (650.0 + (i / rows) as f32 * 176.0, 44.0 + ((i % rows) as f32 * step + (step - 20.0) / 2.0).round());
        page.left(x, y, t.id.as_str(), SMALL, p.ink_2);
        let (lit, hot) = t.meter;
        meter(page, (x + 26.0, y + 7.5), (10, 5.0, 6.0), lit.into(), if hot { p.red } else { p.accent }, p.slit);
        page.right(x + 124.0, y, t.load.as_str(), SMALL, p.ink);
        page.left(x + 130.0, y, t.temperature.as_str(), SMALL, p.ink_2);
    }
}

fn gpu(page: &mut Page, p: &Palette, v: &SystemView) {
    head(page, p, "gpu", &v.gpu_sub);
    page.right(1338.0, 12.0, v.gpu_load.as_str(), NUMBER, p.ink);
    graph(page, p, 1, (LEFT, 44.0), &v.gpu, GPU_DOTS);
    for (i, (name, value)) in v.gpu_facts.iter().enumerate() {
        let (x, y) = (650.0 + (i % 2) as f32 * 358.0, 44.0 + (i / 2) as f32 * 20.0);
        page.left(x, y, *name, SMALL, p.ink_2);
        page.right(x + 330.0, y, value.as_str(), SMALL, p.ink);
    }
}

/// A name, its value, a meter of thirty dots, and maybe a line under it.
fn bar_row(page: &mut Page, p: &Palette, y: f32, wide: f32, row: &BarRow) {
    page.left(LEFT, y, fit(&row.name, SMALL, wide - width(&row.value, SMALL) - 12.0), SMALL, p.ink);
    page.right(LEFT + wide, y, row.value.as_str(), SMALL, p.ink);
    let (lit, hot) = row.meter;
    meter(page, (LEFT, y + 23.0), (30, 7.0, (wide - 7.0) / 29.0), lit.into(), if hot { p.red } else { p.accent }, p.slit);
    if !row.line.is_empty() {
        page.left(LEFT, y + 33.0, fit(&row.line, LINE, wide), LINE, p.ink_2);
    }
}

fn memory(page: &mut Page, p: &Palette, v: &SystemView) {
    head(page, p, "memory", "");
    page.right(286.0, 13.0, v.memory_total.as_str(), SMALL, p.ink);
    for (i, row) in v.memory_rows.iter().enumerate() {
        bar_row(page, p, 48.0 + 38.0 * i as f32, 272.0, row);
    }
    graph(page, p, 2, (LEFT, 246.0), &v.memory, MEMORY_DOTS);
}

/// The reference has four disks, 59 apart. Five move together until they
/// touch, and more than five give up their second line.
// shortcut: seven at most, the fullest place has no room for more; scroll
// them when a machine has eight.
fn disks(page: &mut Page, p: &Palette, disks: &[BarRow]) {
    head(page, p, "disks", "");
    let step = (258.0 / disks.len().max(1) as f32).floor().clamp(36.0, 59.0);
    let top = if step < 59.0 { 44.0 } else { 48.0 };
    for (i, disk) in disks.iter().take(7).enumerate() {
        let short = BarRow { line: String::new(), ..disk.clone() };
        bar_row(page, p, top + step * i as f32, 360.0, if step < 51.0 { &short } else { disk });
    }
}

fn network(page: &mut Page, p: &Palette, v: &SystemView) {
    head(page, p, "network", &v.net_sub);
    graph(page, p, 3, (LEFT, 44.0), &v.down, DOWN_DOTS);
    graph(page, p, 4, (LEFT, 114.0), &v.up, UP_DOTS);
    if let Some((_, up)) = page.graphs.last_mut() {
        (up.down, up.lit) = (true, p.ink);
    }
    for (i, (name, value)) in v.net_facts.iter().enumerate() {
        let y = 44.0 + 20.0 * i as f32;
        page.left(422.0, y, *name, SMALL, p.ink_2);
        page.right(677.0, y, value.as_str(), if i % 3 == 0 { SMALL_BOLD } else { SMALL }, p.ink);
    }
}

fn processes(page: &mut Page, pen: &Pen, v: &SystemView, joins: [f32; 3], typing: bool) {
    let p = pen.p;
    head(page, p, "processes", &v.count);

    // The three switches, from the right.
    let mut x = 522.0;
    for (i, name) in ["tree", "per core", "reverse"].into_iter().enumerate().rev() {
        let wide = 28.0 + width(name, SMALL);
        x -= wide;
        page.spot((x, 9.0, wide, 28.0), Spot::Switch(i));
        link(page, p, x, 23.0, joins[i]);
        page.left(x + 28.0, 13.0, name, SMALL, p.ink);
        x -= 14.0;
    }
    // With the keyboard it is a real field, laid over this place.
    if !typing {
        page.block((534.0, 9.0, FILTER_SIZE.width, FILTER_SIZE.height), size::CELL, p.ground);
        match v.filter.is_empty() {
            true => page.left(544.0, 12.0, "filter", (QUIET, (20.0, 28.0)), p.ink_2),
            false => page.left(542.0, 13.0, fit(&v.filter, SMALL, 94.0), SMALL, p.ink),
        }
    }
    page.spot((534.0, 9.0, FILTER_SIZE.width, FILTER_SIZE.height), Spot::Filter);

    // Each column's name, its left edge, its width, and whether it ends
    // there. The user has 16 more than in the reference and the pid 8, taken
    // from the program: a name longer than `david` was cut, and a pid of
    // seven digits touched the program.
    const PROGRAM: f32 = 84.0;
    let columns = [
        (Column::Pid, "pid", 22.0, 46.0, false),
        (Column::Program, "program", PROGRAM, 348.0 - PROGRAM, false),
        (Column::Threads, "threads", 356.0, 52.0, true),
        (Column::User, "user", 416.0, 64.0, false),
        (Column::Memory, "memory", 488.0, 66.0, true),
        (Column::Cpu, "cpu", 562.0, 74.0, true),
    ];
    for (column, name, x, wide, ends) in columns {
        page.spot((x, 44.0, wide, 25.0), Spot::Column(column));
        let (font, color) = match (v.sort == column, pen.over == Some(Spot::Column(column))) {
            (true, _) => (SMALL_BOLD, p.accent),
            (_, over) => (SMALL, if over { p.ink } else { p.ink_2 }),
        };
        match ends {
            true => page.right(x + wide, 46.0, name, font, color),
            false => page.left(x, 46.0, name, font, color),
        }
    }

    for (i, row) in v.rows.iter().enumerate() {
        let y = 70.0 + 25.0 * i as f32;
        let spot = Spot::Process(row.pid);
        page.spot((LEFT, y, 630.0, 25.0), spot);
        let (ink, quiet, on, off) = match row.selected {
            true => (p.on_accent, Rgba { a: 0.8 * p.on_accent.a, ..p.on_accent }, p.on_accent, Rgba { a: 0.28 * p.on_accent.a, ..p.on_accent }),
            false => (p.ink, p.ink_2, p.accent, p.slit),
        };
        let fill = if row.selected { Some(p.accent_fill) } else { (pen.over == Some(spot)).then_some(p.ground) };
        if let Some(color) = fill {
            // The list has the corners of a row, so its first row shows them.
            let (cell, corner) = ([size::CELL; 2], [size::CORNER_SM_X, size::CORNER_SM_Y]);
            let top = if i == 0 { corner } else { cell };
            let plate = Plate { slot: if row.selected { 92 } else { 93 }, color, radii: [top, top, cell, cell], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 };
            page.plates.push((Rectangle { x: LEFT, y, width: 630.0, height: 25.0 }, plate));
        }
        let line = y + 2.0;
        page.left(22.0, line, row.pid.to_string(), SMALL, ink);
        // A branch moves 14 to the right, up to where half the room is left.
        let (mut x, end) = (PROGRAM + 14.0 * row.depth.min(10) as f32, 348.0);
        if row.depth > 0 {
            page.block((x, y + 6.0, 1.0, 8.0), 0.0, quiet);
            page.block((x, y + 13.0, 8.0, 1.0), 0.0, quiet);
            x += 13.0;
        }
        let name = fit(&row.name, SMALL, end - x);
        page.left(x, line, name.as_str(), SMALL, ink);
        x += width(&name, SMALL) + 4.0;
        if !row.command.is_empty() && end - x > 20.0 {
            page.left(x, line, fit(&row.command, SMALL, end - x), SMALL, quiet);
        }
        page.right(408.0, line, row.threads.as_str(), SMALL, ink);
        page.left(416.0, line, fit(&row.user, SMALL, 64.0), SMALL, ink);
        page.right(554.0, line, row.memory.as_str(), SMALL, ink);
        meter(page, (567.0, y + 10.0), (5, 5.0, 6.0), row.meter.into(), on, off);
        page.right(636.0, line, row.cpu.as_str(), SMALL, ink);
    }
    // Where the list is, beside it.
    if let Some((from, part)) = v.thumb {
        let tall = 25.0 * ROWS as f32;
        page.block((647.0, 70.0 + from * tall, 4.0, (part * tall).max(12.0)), 2.0, p.slit);
    }

    let Some(d) = &v.detail else { return };
    page.block((LEFT, 404.0, 630.0, SLIT), 0.0, p.ground);
    let name = fit(&d.name, SMALL_BOLD, 300.0);
    page.left(LEFT, 415.0, name.as_str(), SMALL_BOLD, p.ink);
    let x = LEFT + width(&name, SMALL_BOLD) + 4.0;
    page.left(x, 415.0, fit(&d.line, SMALL, 644.0 - x), SMALL, p.ink_2);

    let mut x = LEFT;
    for (word, end) in [("terminate", End::Terminate), ("kill", End::Kill)] {
        let sure = d.sure == Some(end);
        x += 14.0 + pen.word(page, (x, 439.0), if sure { "sure?" } else { word }, WORD_22, 6.0, sure, Spot::End(end));
    }
    for (name, value, spot) in [("nice", d.nice.as_str(), Spot::Nice), ("signal", d.signal, Spot::Signal)] {
        let wide = 32.0 + width(name, SMALL) + width(value, SMALL);
        x += 4.0;
        pen.control(page, (x, 440.0, wide, 32.0), spot);
        page.left(x + 12.0, 446.0, name, SMALL, p.ink);
        page.left(x + 20.0 + width(name, SMALL), 446.0, value, SMALL, p.ink);
        x += wide + 14.0;
    }
    pen.word(page, (x, 439.0), "send", WORD_22, 6.0, false, Spot::Send);
}

/// Two dots, 22 wide around the line `middle`. Off, they stand apart; on,
/// they join and turn to the accent.
fn link(page: &mut Page, p: &Palette, x: f32, middle: f32, join: f32) {
    let mix = |a: f32, b: f32| a + (b - a) * join;
    let color = Rgba { r: mix(p.slit.r, p.accent.r), g: mix(p.slit.g, p.accent.g), b: mix(p.slit.b, p.accent.b), a: p.accent.a };
    // The reference's 30 x 14, scaled to fit 22 x 10.
    const SCALE: f32 = 10.0 / 14.0;
    let (r, left) = (6.0 * SCALE, x + 0.3);
    for center in [7.0 * SCALE, 23.0 * SCALE] {
        page.block((left + center - r, middle - r, 2.0 * r, 2.0 * r), r, color);
    }
    // The neck, waisted in the middle: whole columns, so that no seam shows.
    for i in 0..if join > 0.0 { 12 } else { 0 } {
        let t = (i as f32 + 0.5) / 12.0;
        let half = r * (1.0 - 2.0 * t * (1.0 - t) * (5.0 / 6.0));
        page.block((x + 5.0 + i as f32, middle - half, 1.0, 2.0 * half), 0.0, Rgba { a: color.a * join, ..color });
    }
}
