//! Finding what is inside a window from its pixels alone: shrink, take the
//! brightness edges, close small gaps, take the connected groups.

use super::{Frame, Rect};

/// A cell is a quarter of the size, in logical pixels.
const CELL: i32 = 4;
/// Neighbouring cells that differ by this much (of 255) have an edge between
/// them.
const EDGE: i32 = 12;
/// Cells without an edge that are still bridged. An edge marks the cell on
/// both of its sides, so 2 closes gaps of about 14px.
const GAP: usize = 2;
const LEAST: (i32, i32) = (80, 24);

/// The boxes of content inside `within`, largest first. `size` is the logical
/// size of the screen the frame shows.
pub fn content(frame: &Frame, within: Rect, size: (i32, i32)) -> Vec<Rect> {
    let (cols, rows) = ((within.w / CELL).max(0) as usize, (within.h / CELL).max(0) as usize);
    if cols < 2 || rows < 2 {
        return Vec::new();
    }
    let light = shrink(frame, within, size, cols, rows);
    let mut marks = vec![false; cols * rows];
    for i in 0..marks.len() {
        for next in [(i % cols + 1 < cols).then_some(i + 1), (i + cols < marks.len()).then_some(i + cols)].into_iter().flatten() {
            if (light[i] - light[next]).abs() >= EDGE {
                (marks[i], marks[next]) = (true, true);
            }
        }
    }
    let mut closed = marks.clone();
    for y in 0..rows {
        close(&marks, &mut closed, y * cols, 1, cols);
    }
    for x in 0..cols {
        close(&marks, &mut closed, x, cols, rows);
    }
    let boxes = groups(&closed, cols, rows)
        .into_iter()
        .map(|g| Rect { x: within.x + g.x * CELL, y: within.y + g.y * CELL, w: g.w * CELL, h: g.h * CELL })
        .filter(|b| b.w > LEAST.0 && b.h > LEAST.1 && (b.area() as f64) < within.area() as f64 * 0.94)
        .collect();
    without_twins(boxes)
}

/// The mean brightness of each cell.
fn shrink(frame: &Frame, within: Rect, size: (i32, i32), cols: usize, rows: usize) -> Vec<i32> {
    let edge = |v: i32, size: i32, pixels: u32| {
        ((v as f64 * pixels as f64 / size.max(1) as f64).round().max(0.0) as usize).min(pixels as usize)
    };
    let xs: Vec<usize> = (0..=cols).map(|i| edge(within.x + i as i32 * CELL, size.0, frame.width)).collect();
    let ys: Vec<usize> = (0..=rows).map(|i| edge(within.y + i as i32 * CELL, size.1, frame.height)).collect();
    let mut light = Vec::with_capacity(cols * rows);
    for y in ys.windows(2) {
        for x in xs.windows(2) {
            let mut sum = 0;
            for row in y[0]..y[1] {
                let row = row * frame.width as usize;
                for p in frame.rgb[(row + x[0]) * 3..(row + x[1]) * 3].chunks_exact(3) {
                    sum += 77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32;
                }
            }
            let count = ((y[1] - y[0]) * (x[1] - x[0])).max(1) as u32;
            light.push((sum / count / 256) as i32);
        }
    }
    light
}

/// Fills runs of at most `GAP` empty cells between two marks, along one line.
fn close(marks: &[bool], out: &mut [bool], start: usize, step: usize, len: usize) {
    let mut last = None;
    for i in 0..len {
        if marks[start + i * step] {
            if let Some(last) = last.filter(|l| i - l - 1 <= GAP) {
                (last..i).for_each(|j| out[start + j * step] = true);
            }
            last = Some(i);
        }
    }
}

/// The bounds of every group of marks that touch, corners included.
fn groups(marks: &[bool], cols: usize, rows: usize) -> Vec<Rect> {
    let mut seen = vec![false; marks.len()];
    let mut out = Vec::new();
    let mut todo = Vec::new();
    for first in 0..marks.len() {
        if !marks[first] || seen[first] {
            continue;
        }
        seen[first] = true;
        todo.push(first);
        let (mut x0, mut y0, mut x1, mut y1) = (cols, rows, 0, 0);
        while let Some(i) = todo.pop() {
            let (x, y) = (i % cols, i / cols);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            for ny in y.saturating_sub(1)..(y + 2).min(rows) {
                for nx in x.saturating_sub(1)..(x + 2).min(cols) {
                    let n = ny * cols + nx;
                    if marks[n] && !seen[n] {
                        seen[n] = true;
                        todo.push(n);
                    }
                }
            }
        }
        out.push(Rect { x: x0 as i32, y: y0 as i32, w: (x1 - x0 + 1) as i32, h: (y1 - y0 + 1) as i32 });
    }
    out
}

/// Of two boxes that share more than 70% of what they cover together, the
/// larger stays. A small box inside a large one is not a twin.
pub(super) fn without_twins(mut boxes: Vec<Rect>) -> Vec<Rect> {
    boxes.sort_by_key(|b| std::cmp::Reverse(b.area()));
    let mut kept: Vec<Rect> = Vec::new();
    for b in boxes {
        let twin = kept.iter().any(|k| {
            let shared = k.intersect(b).map_or(0, Rect::area);
            shared as f64 > (k.area() + b.area() - shared) as f64 * 0.7
        });
        if !twin {
            kept.push(b);
        }
    }
    kept
}
