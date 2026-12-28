//! The dot motif as a picture: a field of dots, some joined to the one below,
//! and numbers written in dots. Rows of characters: `.` empty, `o` dot,
//! `\` dot joined down-right, `/` dot joined down-left.
//!
//! The output is an SVG document with no color of its own; whoever draws it
//! gives it one.

use std::fmt::Write;

/// The field on the wallpaper.
pub const FIELD: [&str; 7] = [
    r"....\.o.o\..o",
    r".....oo/..o.o",
    r"....o/o/.....",
    r"o.\./...o....",
    r"...o.o.......",
    r".\..o........",
    r"..o..........",
];
/// The grid of the field on the wallpaper, and of a ghost number.
pub const FIELD_PITCH: f64 = 40.0;
pub const DIGIT_PITCH: f64 = 9.0;

/// A dot's radius, as a part of the pitch.
const RADIUS: f64 = 0.41;

/// The rows as an SVG and its size in logical pixels.
pub fn svg(rows: &[impl AsRef<str>], pitch: f64) -> (String, f32, f32) {
    let mut grid: Vec<Vec<char>> = rows.iter().map(|r| r.as_ref().chars().collect()).collect();
    let w = grid.iter().map(Vec::len).max().unwrap_or(0) as f64 * pitch;
    let h = grid.len() as f64 * pitch;
    // A join always ends in a dot.
    for j in 0..grid.len() {
        for i in 0..grid[j].len() {
            let k = match grid[j][i] {
                '\\' => Some(i + 1),
                '/' => i.checked_sub(1),
                _ => continue,
            };
            match (k, j + 1 < grid.len()) {
                (Some(k), true) => {
                    let below = &mut grid[j + 1];
                    if below.len() <= k {
                        below.resize(k + 1, '.');
                    }
                    if matches!(below[k], '.' | ' ') {
                        below[k] = 'o';
                    }
                }
                _ => grid[j][i] = 'o',
            }
        }
    }
    let (p, r) = (pitch, pitch * RADIUS);
    let n = r * 0.38;
    let (arc, c) = (p - r - n, p - r);
    let (mut dots, mut joins) = (String::new(), String::new());
    for (j, row) in grid.iter().enumerate() {
        for (i, ch) in row.iter().enumerate() {
            if matches!(ch, '.' | ' ') {
                continue;
            }
            let (x, y) = (i as f64 * p + r, j as f64 * p + r);
            let _ = write!(dots, "M{} {y}a{r} {r} 0 1 0 {} 0a{r} {r} 0 1 0 {} 0Z", x - r, 2.0 * r, -2.0 * r);
            let (s, sweep) = match ch {
                '\\' => (1.0, 0),
                '/' => (-1.0, 1),
                _ => continue,
            };
            // A neck from this dot to the one a row down, waisted by two arcs.
            let at = |v: f64| x + s * v;
            let _ = write!(
                joins,
                "M{} {y}L{} {y}L{} {}A{arc} {arc} 0 0 {sweep} {} {}L{} {}L{} {}L{} {}L{} {}A{arc} {arc} 0 0 {sweep} {} {}L{} {}Z",
                at(0.0),
                at(r),
                at(r),
                y + n,
                at(p - n),
                y + c,
                at(p),
                y + c,
                at(p),
                y + p,
                at(c),
                y + p,
                at(c),
                y + p - n,
                at(n),
                y + r,
                at(0.0),
                y + r,
            );
        }
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><path d="{dots}"/><path d="{joins}"/></svg>"#
    );
    (svg, w as f32, h as f32)
}

/// `11:39` as six rows of dots, seven columns to a digit.
pub fn digits(text: &str) -> [String; 6] {
    let mut rows: [String; 6] = Default::default();
    for (i, c) in text.chars().enumerate() {
        let glyph = match c {
            '0' => ".ooooo.|oo...oo|oo.o.oo|oo.o.oo|oo...oo|.ooooo.",
            '1' => "..oo...|.ooo...|..oo...|..oo...|..oo...|ooooooo",
            '2' => "oooooo.|.....oo|.oooooo|oo.....|oo.....|ooooooo",
            '3' => "oooooo.|.....oo|..oooo.|.....oo|.....oo|oooooo.",
            '4' => "oo...oo|oo...oo|ooooooo|.....oo|.....oo|.....oo",
            '5' => "ooooooo|oo.....|oooooo.|.....oo|.....oo|oooooo.",
            '6' => ".ooooo.|oo.....|oooooo.|oo...oo|oo...oo|.ooooo.",
            '7' => "ooooooo|.....oo|....oo.|...oo..|...oo..|...oo..",
            '8' => ".ooooo.|oo...oo|.ooooo.|oo...oo|oo...oo|.ooooo.",
            '9' => ".ooooo.|oo...oo|.oooooo|.....oo|.....oo|.ooooo.",
            ':' => ".|o|.|.|o|.",
            _ => ".|.|.|.|.|.",
        };
        for (row, part) in rows.iter_mut().zip(glyph.split('|')) {
            if i > 0 {
                row.push('.');
            }
            row.push_str(part);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the prototype's `dotPath` gives for the same rows at pitch 10:
    /// a join makes its own end, and one with no row below is a dot.
    #[test]
    fn the_path_is_the_prototypes() {
        let (svg, w, h) = svg(&[r"o\.", "./."], 10.0);
        assert_eq!((w, h), (30.0, 20.0));
        let paths = concat!(
            r#"<path d="M0 4.1a4.1 4.1 0 1 0 8.2 0a4.1 4.1 0 1 0 -8.2 0ZM10 4.1a4.1 4.1 0 1 0 8.2 0a4.1 4.1 0 1 0 -8.2 0Z"#,
            r#"M10 14.1a4.1 4.1 0 1 0 8.2 0a4.1 4.1 0 1 0 -8.2 0ZM20 14.1a4.1 4.1 0 1 0 8.2 0a4.1 4.1 0 1 0 -8.2 0Z"/>"#,
            r#"<path d="M14.1 4.1L18.2 4.1L18.2 5.6579999999999995A4.3420000000000005 4.3420000000000005 0 0 0 22.542 10"#,
            r#"L24.1 10L24.1 14.1L20 14.1L20 12.542A4.3420000000000005 4.3420000000000005 0 0 0 15.658 8.2L14.1 8.2Z"/>"#,
        );
        assert!(svg.ends_with(&format!("{paths}</svg>")), "{svg}");
    }

    #[test]
    fn a_join_down_left_mirrors_and_never_leaves_the_field() {
        let (left, ..) = svg(&["./", "..", "/."], 10.0);
        assert_eq!(left.matches('A').count(), 2, "the first joins, the one at the edge is a dot: {left}");
        assert!(left.contains(" 0 0 1 "));
        assert_eq!(left.matches(" 0 1 0 ").count(), 2 * 3, "three dots");
    }

    #[test]
    fn the_wallpapers_field_is_thirteen_by_seven() {
        let (svg, w, h) = svg(&FIELD, FIELD_PITCH);
        assert_eq!((w, h), (520.0, 280.0));
        assert_eq!(svg.matches('A').count(), 2 * 8, "eight joins");
    }

    #[test]
    fn a_time_is_written_in_dots() {
        let rows = digits("11:39");
        assert_eq!(rows[0], concat!("..oo....", "..oo....", "..", "oooooo..", ".ooooo."));
        assert!(rows.iter().all(|r| r.len() == 33));
        let (_, w, h) = svg(&rows, DIGIT_PITCH);
        assert_eq!((w, h), (297.0, 54.0));
        assert_eq!(digits("1x")[5], "ooooooo..");
    }
}
