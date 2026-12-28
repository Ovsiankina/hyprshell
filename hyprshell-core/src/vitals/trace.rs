//! The trace: a heartbeat on a dot matrix. The pen writes left to right, one
//! column per step, and older dots shrink before the next pass.
//!
//! This is the logic of `trace()` in `docs/design/reference/src/2-dots-vitals.js`
//! without its canvas: every constant below is from that function unless it
//! says otherwise. The tests compare with what that code draws.

use super::Gauge;

/// Milliseconds between two steps: `setTimeout(trTick, 66)`, the "15 times
/// per second" of the specs.
pub const STEP_MS: u64 = 66;

/// A matrix: columns, rows, and the distance between dots in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub pitch: u32,
}

/// The trace in a cell of the bar (`vitals()` in `5-panels-run-bar.js`).
pub const CELL: Grid = Grid { cols: 15, rows: 6, pitch: 3 };
/// The trace in the readout above a cell (same place).
pub const READOUT: Grid = Grid { cols: 32, rows: 9, pitch: 7 };

/// Radius of a lit dot in pitches: `r = p * 0.42`.
pub const DOT_RADIUS: f32 = 0.42;
/// An unlit dot is this much of a lit one: `r * 0.42`.
pub const UNLIT_SCALE: f32 = 0.42;
/// A column keeps its full size until it is this old, in passes of the pen.
pub const SHRINK_AFTER: f32 = 0.55;
/// Then it loses this much of its size per pass: `1 - (age - 0.55) * 1.1`.
pub const SHRINK_RATE: f32 = 1.1;
/// The pen takes this many samples of the beat per column: `i < 24`.
const SAMPLES: u32 = 24;
/// A new trace is written up to this many columns before its end:
/// `i < o.cols - 3`.
const HEAD_ROOM: usize = 3;
/// The resting line sits at this share of the height: `Math.round(R * 0.7)`.
const BASELINE: f64 = 0.7;
/// A full beat overshoots the top row by this factor: `y * base * 1.02`.
const REACH: f64 = 1.02;

/// How a value turns into speed and height.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rhythm {
    /// Columns per heartbeat. Fewer is faster.
    pub period: f64,
    /// Height of the beat, 1 is the tallest.
    pub amplitude: f64,
}

/// Load: higher is faster and taller. Battery: lower is faster and flatter.
/// `percent` is clamped to 0..=100.
pub fn rhythm(gauge: Gauge, percent: f32) -> Rhythm {
    // Not `clamp`: `max` drops a NaN, `clamp` would pass it on.
    #[allow(clippy::manual_clamp)]
    let v = f64::from(percent.max(0.0).min(100.0)) / 100.0;
    match gauge {
        // `per = 20 - 13 * stress`, `amp = 0.5 + 0.5 * v`, stress is the load.
        Gauge::Load => Rhythm { period: 20.0 - 13.0 * v, amplitude: 0.5 + 0.5 * v },
        // `per = 17 - 5 * stress`, `amp = 0.45 + 0.55 * v`, stress is what is missing.
        Gauge::Battery => Rhythm { period: 17.0 - 5.0 * (1.0 - v), amplitude: 0.45 + 0.55 * v },
    }
}

/// One heartbeat over a phase of 0..1, about -0.33 to 1: five bumps, the
/// tall one at 0.4. Same numbers as `beat()` in the prototype.
pub fn beat(phase: f64) -> f64 {
    // A bell of height 1 around `centre`.
    let bump = |centre: f64, width: f64| {
        let d = (phase - centre) / width;
        (-d * d / 2.0).exp()
    };
    0.16 * bump(0.2, 0.035) - 0.16 * bump(0.345, 0.014) + bump(0.4, 0.017) - 0.34 * bump(0.45, 0.017)
        + 0.26 * bump(0.64, 0.05)
}

/// What the pen left in one column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Column {
    /// Rows from the top, inclusive.
    top: usize,
    bottom: usize,
    /// The step that wrote it.
    step: u64,
}

/// One dot of the matrix.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dot {
    pub lit: bool,
    /// In pitches.
    pub radius: f32,
}

/// The state of one trace. Plain data: step it on the shell's timer, read it
/// with `dot`.
#[derive(Clone, PartialEq, Debug)]
pub struct Trace {
    rows: usize,
    columns: Vec<Option<Column>>,
    phase: f64,
    steps: u64,
}

impl Trace {
    /// An empty matrix with the pen at the left.
    pub fn new(cols: usize, rows: usize) -> Trace {
        Trace { rows, columns: vec![None; cols], phase: 0.0, steps: 0 }
    }

    /// A trace as the prototype creates it: already written up to three
    /// columns before the end, so it never opens empty.
    pub fn primed(grid: Grid, gauge: Gauge, percent: f32) -> Trace {
        let mut trace = Trace::new(grid.cols, grid.rows);
        for _ in 0..grid.cols.saturating_sub(HEAD_ROOM) {
            trace.step(gauge, percent);
        }
        trace
    }

    pub fn cols(&self) -> usize {
        self.columns.len()
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The column the next step writes.
    pub fn pen(&self) -> usize {
        self.steps.checked_rem(self.columns.len() as u64).unwrap_or(0) as usize
    }

    /// Move the pen one column, drawing the value as it is now.
    pub fn step(&mut self, gauge: Gauge, percent: f32) {
        let Rhythm { period, amplitude } = rhythm(gauge, percent);
        // The column holds everything the beat did while the pen crossed it.
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for _ in 0..SAMPLES {
            self.phase += 1.0 / period / f64::from(SAMPLES);
            if self.phase > 1.0 {
                self.phase -= 1.0;
            }
            let y = beat(self.phase) * amplitude;
            low = low.min(y);
            high = high.max(y);
        }
        if self.rows > 0 && !self.columns.is_empty() {
            let last = (self.rows - 1) as f64;
            let base = (last * BASELINE).round();
            let row = |y: f64| (base - y * base * REACH).round().clamp(0.0, last) as usize;
            let pen = self.pen();
            self.columns[pen] = Some(Column { top: row(high), bottom: row(low), step: self.steps });
        }
        self.steps += 1;
    }

    /// The dot at a column and a row, counted from the top left. Outside the
    /// matrix it is an unlit dot.
    pub fn dot(&self, col: usize, row: usize) -> Dot {
        let unlit = Dot { lit: false, radius: DOT_RADIUS * UNLIT_SCALE };
        let Some(Some(column)) = self.columns.get(col) else { return unlit };
        if row < column.top || row > column.bottom {
            return unlit;
        }
        // In passes of the pen: 0 for the column just written.
        let age = (self.steps - 1 - column.step) as f32 / self.columns.len() as f32;
        let scale = if age < SHRINK_AFTER { 1.0 } else { 1.0 - (age - SHRINK_AFTER) * SHRINK_RATE };
        Dot { lit: true, radius: DOT_RADIUS * scale }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One column as the golden lines spell it: `top..bottom@radius`, or `-`
    /// for a column with no lit dot.
    fn render(t: &Trace) -> String {
        let column = |c: usize| {
            let lit: Vec<usize> = (0..t.rows()).filter(|&r| t.dot(c, r).lit).collect();
            match (lit.first(), lit.last()) {
                (Some(&top), Some(&bottom)) => {
                    assert_eq!(lit.len(), bottom - top + 1, "a column is one run of dots");
                    format!("{top}..{bottom}@{:.4}", t.dot(c, top).radius)
                }
                _ => "-".to_string(),
            }
        };
        (0..t.cols()).map(column).collect::<Vec<_>>().join(" ")
    }

    /// `trace(canvas, …)` then `draws` calls of `draw()`, at a fixed value.
    fn drawn(grid: Grid, gauge: Gauge, percent: f32, draws: usize) -> Trace {
        let mut t = Trace::primed(grid, gauge, percent);
        for _ in 0..draws {
            t.step(gauge, percent);
        }
        t
    }

    // The golden lines are what the prototype's own `trace()` drew under node
    // with a recording canvas (2026-12-28): per column the lit rows and the
    // radius of its dots over the pitch.

    #[test]
    fn a_new_trace_stops_short_of_its_end() {
        assert_eq!(
            render(&drawn(CELL, Gauge::Load, 34.0, 1)),
            "4..4@0.3045 4..4@0.3353 4..4@0.3661 4..4@0.3969 4..4@0.4200 2..4@0.4200 1..5@0.4200 4..5@0.4200 \
             4..4@0.4200 3..4@0.4200 3..4@0.4200 4..4@0.4200 4..4@0.4200 - -"
        );
    }

    #[test]
    fn the_pen_wraps_and_old_columns_shrink() {
        assert_eq!(
            render(&drawn(CELL, Gauge::Load, 34.0, 40)),
            "4..4@0.4200 4..4@0.4200 4..4@0.4200 4..4@0.4200 4..4@0.4200 4..4@0.4200 4..4@0.4200 1..5@0.2429 \
             4..5@0.2737 4..4@0.3045 3..4@0.3353 3..4@0.3661 4..4@0.3969 4..4@0.4200 4..4@0.4200"
        );
    }

    #[test]
    fn a_heavy_load_beats_fast_and_tall() {
        assert_eq!(
            render(&drawn(CELL, Gauge::Load, 95.0, 40)),
            "4..4@0.4200 4..4@0.4200 3..4@0.4200 0..5@0.4200 1..5@0.4200 3..4@0.4200 3..4@0.4200 4..4@0.2429 \
             4..4@0.2737 3..4@0.3045 4..5@0.3353 0..5@0.3661 3..4@0.3969 3..4@0.4200 4..4@0.4200"
        );
    }

    #[test]
    fn an_idle_load_still_beats() {
        assert_eq!(
            render(&drawn(CELL, Gauge::Load, 0.0, 20)),
            "4..4@0.4200 4..4@0.4200 4..4@0.2429 4..4@0.2737 4..4@0.3045 4..4@0.3353 4..4@0.3661 4..4@0.3969 \
             4..4@0.4200 4..4@0.4200 4..4@0.4200 4..4@0.4200 2..4@0.4200 2..5@0.4200 4..5@0.4200"
        );
    }

    #[test]
    fn a_battery_in_the_cell() {
        assert_eq!(
            render(&drawn(CELL, Gauge::Battery, 36.0, 40)),
            "4..4@0.4200 1..4@0.4200 2..5@0.4200 4..4@0.4200 3..4@0.4200 3..4@0.4200 4..4@0.4200 4..4@0.2429 \
             4..4@0.2737 4..4@0.3045 4..4@0.3353 4..4@0.3661 4..4@0.3969 4..4@0.4200 4..4@0.4200"
        );
    }

    #[test]
    fn a_low_battery_in_the_readout() {
        assert_eq!(
            render(&drawn(READOUT, Gauge::Battery, 10.0, 50)),
            "6..6@0.4200 6..6@0.4200 6..6@0.4200 3..7@0.4200 6..7@0.4200 5..6@0.4200 5..5@0.4200 5..6@0.4200 \
             6..6@0.4200 6..6@0.4200 6..6@0.4200 6..6@0.4200 6..6@0.4200 6..6@0.4200 6..6@0.4200 6..6@0.2265 \
             6..6@0.2410 6..6@0.2554 6..6@0.2699 6..6@0.2843 6..6@0.2987 6..6@0.3132 3..6@0.3276 3..7@0.3420 \
             6..6@0.3565 5..6@0.3709 5..6@0.3853 6..6@0.3998 6..6@0.4142 6..6@0.4200 6..6@0.4200 6..6@0.4200"
        );
    }

    #[test]
    fn the_beat_matches_the_prototype() {
        // `beat()` under node at these phases.
        let golden =
            [(0.0, 0.0), (0.2, 0.16), (0.345, -0.154636), (0.4, 0.995433), (0.45, -0.32658), (0.64, 0.26), (1.0, 0.0)];
        for (phase, y) in golden {
            assert!((beat(phase) - y).abs() < 1e-6, "beat({phase}) = {}", beat(phase));
        }
    }

    #[test]
    fn load_higher_is_faster_and_taller() {
        assert_eq!(rhythm(Gauge::Load, 0.0), Rhythm { period: 20.0, amplitude: 0.5 });
        assert_eq!(rhythm(Gauge::Load, 100.0), Rhythm { period: 7.0, amplitude: 1.0 });
        let (calm, busy) = (rhythm(Gauge::Load, 20.0), rhythm(Gauge::Load, 80.0));
        assert!(busy.period < calm.period && busy.amplitude > calm.amplitude);
    }

    #[test]
    fn battery_lower_is_faster_and_flatter() {
        assert_eq!(rhythm(Gauge::Battery, 100.0), Rhythm { period: 17.0, amplitude: 1.0 });
        assert_eq!(rhythm(Gauge::Battery, 0.0), Rhythm { period: 12.0, amplitude: 0.45 });
        let (full, low) = (rhythm(Gauge::Battery, 90.0), rhythm(Gauge::Battery, 10.0));
        assert!(low.period < full.period && low.amplitude < full.amplitude);
    }

    #[test]
    fn a_value_out_of_range_is_clamped() {
        assert_eq!(rhythm(Gauge::Load, 250.0), rhythm(Gauge::Load, 100.0));
        assert_eq!(rhythm(Gauge::Load, -3.0), rhythm(Gauge::Load, 0.0));
        assert_eq!(rhythm(Gauge::Load, f32::NAN), rhythm(Gauge::Load, 0.0));
    }

    #[test]
    fn the_pen_moves_one_column_per_step_and_wraps() {
        let mut t = Trace::new(4, 6);
        assert_eq!(t.pen(), 0);
        for want in [1, 2, 3, 0, 1] {
            t.step(Gauge::Load, 50.0);
            assert_eq!(t.pen(), want);
        }
        assert_eq!(Trace::primed(CELL, Gauge::Load, 50.0).pen(), 12);
    }

    #[test]
    fn an_empty_trace_is_all_unlit() {
        let t = Trace::new(3, 2);
        let unlit = Dot { lit: false, radius: DOT_RADIUS * UNLIT_SCALE };
        assert!((0..3).all(|c| (0..2).all(|r| t.dot(c, r) == unlit)));
        assert_eq!(render(&t), "- - -");
        // Outside the matrix: unlit, not a panic.
        assert_eq!(t.dot(9, 9), unlit);
    }

    #[test]
    fn a_matrix_without_columns_or_rows_does_not_panic() {
        for (cols, rows) in [(0, 6), (5, 0), (0, 0), (5, 1)] {
            let mut t = Trace::new(cols, rows);
            t.step(Gauge::Load, 50.0);
            assert_eq!(t.pen(), if cols == 0 { 0 } else { 1 });
            let _ = Trace::primed(Grid { cols, rows, pitch: 3 }, Gauge::Battery, 50.0);
        }
    }
}
