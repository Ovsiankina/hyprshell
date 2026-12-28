//! What to do with the pointer: the command line and the layout, no Wayland.

pub const USAGE: &str = "usage: wlpointer move X Y
       wlpointer click X Y [left|right|middle]
       wlpointer drag X1 Y1 X2 Y2 [steps] [ms]
       wlpointer scroll X Y NOTCHES        (positive is down)
       wlpointer down|up [left|right|middle]";

pub type Point = (i32, i32);

/// Linux input codes, as `wl_pointer.button` carries them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Left = 0x110,
    Right = 0x111,
    Middle = 0x112,
}

impl Button {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Middle];

    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Middle => "middle",
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Move(Point),
    Click(Point, Button),
    Drag { from: Point, to: Point, steps: u32, ms: u32 },
    Scroll(Point, i32),
    Down(Button),
    /// What `down` starts in the background; not for the command line.
    Hold(Button),
    Up(Button),
}

pub fn parse(args: &[&str]) -> Result<Action, String> {
    Ok(match args {
        ["move", x, y] => Action::Move(point(x, y)?),
        ["click", x, y] => Action::Click(point(x, y)?, Button::Left),
        ["click", x, y, b] => Action::Click(point(x, y)?, button(b)?),
        ["drag", x1, y1, x2, y2, rest @ ..] if rest.len() <= 2 => {
            let count = |i: usize, default| rest.get(i).map_or(Ok(default), |s| number(s));
            let (steps, ms) = (count(0, 20)?, count(1, 300)?);
            if steps == 0 {
                return Err("a drag needs at least one step".into());
            }
            Action::Drag { from: point(x1, y1)?, to: point(x2, y2)?, steps, ms }
        }
        ["scroll", x, y, notches] => Action::Scroll(point(x, y)?, number(notches)?),
        ["down"] => Action::Down(Button::Left),
        ["down", b] => Action::Down(button(b)?),
        ["hold", b] => Action::Hold(button(b)?),
        ["up"] => Action::Up(Button::Left),
        ["up", b] => Action::Up(button(b)?),
        _ => return Err(format!("cannot read {:?}", args.join(" "))),
    })
}

fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("{s:?} is not a whole number in range"))
}

fn point(x: &str, y: &str) -> Result<Point, String> {
    Ok((number(x)?, number(y)?))
}

fn button(s: &str) -> Result<Button, String> {
    Button::ALL.into_iter().find(|b| b.name() == s).ok_or_else(|| format!("no button {s:?}"))
}

/// The points of a drag after its first, ending exactly on `to`.
pub fn path(from: Point, to: Point, steps: u32) -> Vec<Point> {
    let at = |a: i32, b: i32, i: u32| {
        (i64::from(a) + (i64::from(b) - i64::from(a)) * i64::from(i) / i64::from(steps)) as i32
    };
    (1..=steps).map(|i| (at(from.0, to.0, i), at(from.1, to.1, i))).collect()
}

/// An output in the compositor's logical layout.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Output {
    pub name: String,
    pub pos: Point,
    pub size: Point,
}

/// Is this compositor a window of another one? Hyprland names such an output
/// `WAYLAND-1`; a real session has connectors (`DP-2`).
pub fn nested(outputs: &[Output]) -> bool {
    outputs.iter().any(|o| o.name.starts_with("WAYLAND-"))
}

/// `(x, y, x_extent, y_extent)` for `motion_absolute`.
///
/// A point on no output is an error: the compositor would move it to the
/// nearest one and the click would land somewhere else.
pub fn absolute(outputs: &[Output], (x, y): Point) -> Result<(u32, u32, u32, u32), String> {
    let end = |o: &Output| (o.pos.0 + o.size.0, o.pos.1 + o.size.1);
    let inside = |o: &Output| x >= o.pos.0 && y >= o.pos.1 && x < end(o).0 && y < end(o).1;
    if !outputs.iter().any(inside) {
        let list: Vec<_> = outputs
            .iter()
            .map(|o| format!("{} {}x{} at {},{}", o.name, o.size.0, o.size.1, o.pos.0, o.pos.1))
            .collect();
        return Err(format!("{x},{y} is on no output ({})", list.join("; ")));
    }
    let left = outputs.iter().map(|o| o.pos.0).min().unwrap_or(0);
    let top = outputs.iter().map(|o| o.pos.1).min().unwrap_or(0);
    let right = outputs.iter().map(|o| end(o).0).max().unwrap_or(0);
    let bottom = outputs.iter().map(|o| end(o).1).max().unwrap_or(0);
    // A thousandth into the pixel: the compositor multiplies a fraction back and
    // cuts it, and 799 would come out as 798. Too little for a client to see.
    let fine = |v: i32| v as u32 * 1000;
    Ok((fine(x - left) + 1, fine(y - top) + 1, fine(right - left), fine(bottom - top)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(name: &str, pos: Point, size: Point) -> Output {
        Output { name: name.into(), pos, size }
    }

    #[test]
    fn reads_every_command_and_its_defaults() {
        let p = |s: &str| parse(&s.split(' ').collect::<Vec<_>>());
        assert_eq!(p("move -5 20"), Ok(Action::Move((-5, 20))));
        assert_eq!(p("click 1 2"), Ok(Action::Click((1, 2), Button::Left)));
        assert_eq!(p("click 1 2 right"), Ok(Action::Click((1, 2), Button::Right)));
        let drag = |steps, ms| Ok(Action::Drag { from: (1, 2), to: (3, 4), steps, ms });
        assert_eq!(p("drag 1 2 3 4"), drag(20, 300));
        assert_eq!(p("drag 1 2 3 4 5"), drag(5, 300));
        assert_eq!(p("drag 1 2 3 4 5 60"), drag(5, 60));
        assert_eq!(p("scroll 1 2 -3"), Ok(Action::Scroll((1, 2), -3)));
        assert_eq!(p("down"), Ok(Action::Down(Button::Left)));
        assert_eq!(p("up middle"), Ok(Action::Up(Button::Middle)));
        for b in Button::ALL {
            assert_eq!(p(&format!("hold {}", b.name())), Ok(Action::Hold(b)));
        }
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        for bad in ["", "jump 1 2", "move 1", "move 1 2 3", "move a 2", "click 1 2 side", "drag 1 2 3 4 0"] {
            let args: Vec<_> = bad.split(' ').collect();
            assert!(parse(&args).is_err(), "{bad:?} was accepted");
        }
    }

    #[test]
    fn a_drag_ends_on_its_target() {
        assert_eq!(path((0, 10), (10, 0), 4), [(2, 8), (5, 5), (7, 3), (10, 0)]);
    }

    #[test]
    fn absolute_motion_counts_from_the_corner_of_the_whole_layout() {
        let outputs = [output("WAYLAND-1", (-100, 0), (800, 600)), output("H1", (3000, -50), (1920, 1080))];
        assert_eq!(absolute(&outputs, (3010, 20)), Ok((3_110_001, 70_001, 5_020_000, 1_080_000)));
    }

    /// 799 / 4920 * 4920 is 798.99..., which a compositor cuts to 798.
    #[test]
    fn no_pixel_is_lost_when_the_compositor_multiplies_the_fraction_back() {
        let outputs = [output("WAYLAND-1", (0, 0), (4920, 1080))];
        for x in 0..4920 {
            let (ax, _, w, _) = absolute(&outputs, (x, 0)).unwrap();
            assert_eq!((f64::from(ax) / f64::from(w) * 4920.0) as i32, x);
        }
    }

    #[test]
    fn a_point_on_no_output_is_an_error() {
        let outputs = [output("WAYLAND-1", (0, 0), (800, 600)), output("H1", (3000, 0), (1920, 1080))];
        assert!(absolute(&outputs, (800, 0)).is_err());
        assert!(absolute(&outputs, (799, 599)).is_ok());
        assert!(absolute(&[], (0, 0)).is_err());
    }

    #[test]
    fn only_a_compositor_with_a_window_output_is_nested() {
        assert!(nested(&[output("WAYLAND-1", (0, 0), (1, 1)), output("H1", (1, 0), (1, 1))]));
        assert!(!nested(&[output("DP-2", (0, 0), (1, 1)), output("H1", (1, 0), (1, 1))]));
        assert!(!nested(&[]));
    }
}
