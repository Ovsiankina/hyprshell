//! The trace: a heartbeat on a dot matrix. The pen writes left to right, some
//! columns per step, and older dots shrink before the next pass.
//!
//! The pen, the resting line and the shrinking are `trace()` of
//! `docs/design/reference/src/2-dots-vitals.js`. The beat is not the
//! prototype's any more: it is lead II of an ecg, in seconds. A load that
//! rises takes it from rest over activity to a tachycardia, and at rest a few
//! beats now and then have the Brugada pattern.

use super::{Gauge, HEAVY, critical, stress};

/// Milliseconds between two steps: `setTimeout(trTick, 66)`, the "15 times
/// per second" of the specs.
pub const STEP_MS: u64 = 66;

/// A matrix: columns, rows, and the distance between dots in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub pitch: u32,
    /// Columns per step: how fast the paper runs.
    pub speed: usize,
}

/// The trace in a cell of the bar.
pub const CELL: Grid = Grid { cols: 30, rows: 10, pitch: 2, speed: 2 };
/// The trace in the readout above a cell, and in the system overlay.
pub const READOUT: Grid = Grid { cols: 114, rows: 36, pitch: 2, speed: 3 };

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

/// Beats per minute: at rest from the first to the second, active from the
/// third, in tachycardia from the fifth.
const REST: (f64, f64) = (60.0, 80.0);
const ACTIVE: (f64, f64) = (100.0, 130.0);
const TACHYCARDIA: (f64, f64) = (150.0, 180.0);

/// The heart rate of a value. `percent` is clamped to 0..=100.
pub fn rate(gauge: Gauge, percent: f32) -> f64 {
    let v = f64::from(stress(gauge, percent));
    let (heavy, critical) = (f64::from(HEAVY), f64::from(critical(gauge)));
    let between = |(low, high): (f64, f64), from: f64, to: f64| low + (high - low) * (v - from) / (to - from);
    if v < heavy {
        between(REST, 0.0, heavy)
    } else if v < critical {
        between(ACTIVE, heavy, critical)
    } else {
        between(TACHYCARDIA, critical, 100.0)
    }
}

/// A wave of the ecg: its height with the R of lead II as 1, its middle in
/// seconds from the R, its width, and whether it moves with the QT interval.
type Wave = (f64, f64, f64, bool);

/// Lead II: P, Q, R, S, T.
const LEAD_II: [Wave; 5] =
    [(0.14, -0.16, 0.022, false), (-0.12, -0.028, 0.008, false), (1.0, 0.0, 0.011, false), (-0.25, 0.028, 0.009, false), (0.28, 0.29, 0.042, true)];
/// Brugada, type 1, in V2: a small r, a deep S, then the coved ST segment
/// that falls from its high start into a T turned over.
const BRUGADA: [Wave; 7] = [
    (0.1, -0.16, 0.022, false), (0.4, -0.005, 0.012, false), (-0.62, 0.034, 0.013, false), (0.72, 0.09, 0.024, false),
    (0.5, 0.15, 0.04, false), (0.26, 0.22, 0.04, false), (-0.24, 0.35, 0.045, true),
];
/// The R comes this long after a beat begins.
const R_AT: f64 = 0.2;
/// The easter egg: so many beats in a row, one time in so many.
const EPISODE: u32 = 5;
const RARE: u32 = 60;

/// The pattern comes at rest only, as it does in people.
fn brugada(beat: u32, period: f64) -> bool {
    // Fibonacci hashing: no clock and no dice, so a trace can be replayed.
    period >= 60.0 / REST.1 && (beat / EPISODE).wrapping_mul(2_654_435_769) >> 16 < 65_536 / RARE && beat >= EPISODE
}

/// The heart. Two of them that take the same steps stay together.
#[derive(Clone, PartialEq, Debug)]
struct Heart {
    /// Seconds since this beat began, and how long it is.
    at: f64,
    period: f64,
    beat: u32,
}

impl Heart {
    fn volts(&self) -> f64 {
        let waves: &[Wave] = if brugada(self.beat, self.period) { &BRUGADA } else { &LEAD_II };
        // Bazett: the QT interval goes with the root of the period. So a fast
        // heart runs its T into the next P.
        let qt = self.period.sqrt();
        let wave = |&(height, middle, width, moves): &Wave| {
            let by = if moves { qt } else { 1.0 };
            let off = self.at - R_AT - middle * by;
            // The end of a beat reaches into the next one.
            let off = off - (off / self.period).round() * self.period;
            let d = off / (width * by);
            height * (-d * d / 2.0).exp()
        };
        waves.iter().map(wave).sum()
    }
}

/// What the pen left in one column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Column {
    /// Rows from the top, inclusive.
    top: usize,
    bottom: usize,
    /// How many columns were written before it.
    nth: u64,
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
    speed: usize,
    columns: Vec<Option<Column>>,
    heart: Heart,
    written: u64,
}

impl Trace {
    /// An empty matrix with the pen at the left.
    pub fn new(grid: Grid) -> Trace {
        // Its first beat begins with the first step.
        Trace { rows: grid.rows, speed: grid.speed, columns: vec![None; grid.cols], heart: Heart { at: 0.0, period: 0.0, beat: 0 }, written: 0 }
    }

    /// The same with another count of beats, so that the hearts beside each
    /// other do not have the same episode at the same time.
    pub fn from_beat(self, beat: u32) -> Trace {
        Trace { heart: Heart { beat, ..self.heart }, ..self }
    }

    /// A trace as the prototype creates it: already written up to three
    /// columns before the end, so it never opens empty.
    pub fn primed(grid: Grid, gauge: Gauge, percent: f32) -> Trace {
        let mut trace = Trace::new(grid);
        for _ in 0..grid.cols.saturating_sub(HEAD_ROOM) / grid.speed {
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

    /// The column that is written next.
    pub fn pen(&self) -> usize {
        self.written.checked_rem(self.columns.len() as u64).unwrap_or(0) as usize
    }

    /// One step of the timer, with the value as it is now. A beat that has
    /// begun keeps its length.
    pub fn step(&mut self, gauge: Gauge, percent: f32) {
        let period = 60.0 / rate(gauge, percent);
        let sample = STEP_MS as f64 / 1000.0 / self.speed as f64 / f64::from(SAMPLES);
        for _ in 0..self.speed {
            // The column holds everything the beat did while the pen crossed it.
            let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
            for _ in 0..SAMPLES {
                self.heart.at += sample;
                if self.heart.at >= self.heart.period {
                    self.heart = Heart { at: self.heart.at - self.heart.period, period, beat: self.heart.beat.wrapping_add(1) };
                }
                let y = self.heart.volts();
                low = low.min(y);
                high = high.max(y);
            }
            if self.rows > 0 && !self.columns.is_empty() {
                let last = (self.rows - 1) as f64;
                let base = (last * BASELINE).round();
                let row = |y: f64| (base - y * base).round().clamp(0.0, last) as usize;
                let pen = self.pen();
                self.columns[pen] = Some(Column { top: row(high), bottom: row(low), nth: self.written });
            }
            self.written += 1;
        }
    }

    /// The lit rows of a column from the top, the last one included, and how
    /// large they are: 1 when new.
    pub fn column(&self, col: usize) -> Option<(usize, usize, f32)> {
        let column = self.columns.get(col)?.as_ref()?;
        // In passes of the pen: 0 for the column just written.
        let age = (self.written - 1 - column.nth) as f32 / self.columns.len() as f32;
        let scale = if age < SHRINK_AFTER { 1.0 } else { 1.0 - (age - SHRINK_AFTER) * SHRINK_RATE };
        Some((column.top, column.bottom, scale))
    }

    /// The dot at a column and a row, counted from the top left. Outside the
    /// matrix it is an unlit dot.
    pub fn dot(&self, col: usize, row: usize) -> Dot {
        match self.column(col) {
            Some((top, bottom, scale)) if (top..=bottom).contains(&row) => Dot { lit: true, radius: DOT_RADIUS * scale },
            _ => Dot { lit: false, radius: DOT_RADIUS * UNLIT_SCALE },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: Grid = Grid { cols: 40, rows: 6, pitch: 6, speed: 1 };

    fn drawing(t: &Trace) -> String {
        let row = |r| (0..t.cols()).map(|c| if t.dot(c, r).lit { '#' } else { '.' }).collect::<String>();
        (0..t.rows()).map(row).collect::<Vec<_>>().join("\n")
    }

    /// How many beats begin in a minute at a fixed value.
    fn beats(gauge: Gauge, percent: f32) -> u32 {
        let mut t = Trace::new(LINE);
        (0..60_000 / STEP_MS).for_each(|_| t.step(gauge, percent));
        t.heart.beat
    }

    #[test]
    fn a_load_goes_from_rest_over_activity_to_a_tachycardia() {
        for (percent, low, high) in [(0.0, 59, 61), (69.0, 78, 81), (70.0, 99, 102), (89.0, 127, 131), (90.0, 149, 152), (100.0, 178, 182)] {
            let n = beats(Gauge::Load, percent);
            assert!((low..=high).contains(&n), "{n} a minute at {percent}");
        }
        assert!((0..100).all(|v| rate(Gauge::Load, v as f32) < rate(Gauge::Load, v as f32 + 1.0)));
    }

    #[test]
    fn a_battery_is_calm_when_it_is_full() {
        assert_eq!(rate(Gauge::Battery, 100.0), 60.0);
        assert!(rate(Gauge::Battery, 31.0) < 80.0);
        assert_eq!(rate(Gauge::Battery, 30.0), 100.0);
        assert_eq!(rate(Gauge::Battery, 15.0), 150.0);
        assert_eq!(rate(Gauge::Battery, 0.0), 180.0);
    }

    #[test]
    fn a_value_out_of_range_is_clamped() {
        assert_eq!(rate(Gauge::Load, 250.0), rate(Gauge::Load, 100.0));
        assert_eq!(rate(Gauge::Load, -3.0), rate(Gauge::Load, 0.0));
        assert_eq!(rate(Gauge::Load, f32::NAN), rate(Gauge::Load, 0.0));
    }

    #[test]
    fn every_wave_of_the_beat_is_where_a_doctor_looks_for_it() {
        let volts = |beat, after_r: f64| Heart { at: R_AT + after_r, period: 1.0, beat }.volts();
        let normal = |t| volts(1, t);
        assert!(normal(-0.16) > 0.1 && normal(-0.03) < -0.05 && normal(0.0) > 0.9 && normal(0.03) < -0.1);
        assert!(normal(0.12).abs() < 0.02, "the ST segment lies on the line");
        assert!(normal(0.29) > 0.25, "T stands up");
        let odd = (EPISODE..100_000).find(|b| brugada(*b, 1.0)).expect("it comes");
        assert!(volts(odd, 0.034) < -0.3, "a deep S");
        assert!(volts(odd, 0.1) > 0.7 && volts(odd, 0.1) > volts(odd, 0.18) && volts(odd, 0.18) > volts(odd, 0.26), "ST is up and falls");
        assert!(volts(odd, 0.35) < -0.15, "T is turned over");
    }

    #[test]
    fn brugada_comes_from_time_to_time_and_only_at_rest() {
        let found = (0..60_000).filter(|b| brugada(*b, 1.0)).count();
        assert!((600..1500).contains(&found), "{found} of 60000 beats");
        assert!((0..60_000).all(|b| !brugada(b, 0.6)));
        assert!((0..EPISODE).all(|b| !brugada(b, 1.0)), "never at the start");
    }

    #[test]
    fn both_sizes_of_one_heart_beat_together() {
        let (mut small, mut large) = (Trace::new(CELL), Trace::new(READOUT));
        for i in 0..5_000 {
            let v = (i / 7 % 100) as f32;
            small.step(Gauge::Load, v);
            large.step(Gauge::Load, v);
            assert!(small.heart.beat.abs_diff(large.heart.beat) <= 1, "at {i}");
        }
        assert!((small.heart.at - large.heart.at).abs() < 0.01);
    }

    #[test]
    fn a_beat_fills_the_height_and_a_primed_trace_stops_short_of_its_end() {
        for grid in [CELL, READOUT, LINE] {
            let t = Trace::primed(grid, Gauge::Load, 40.0);
            assert!((0..grid.cols).any(|c| t.dot(c, 0).lit || t.dot(c, 1).lit), "{grid:?}\n{}", drawing(&t));
            assert!((grid.cols - HEAD_ROOM..grid.cols).all(|c| t.column(c).is_none()));
        }
    }

    #[test]
    fn old_columns_shrink() {
        let mut t = Trace::new(LINE);
        (0..60).for_each(|_| t.step(Gauge::Load, 50.0));
        assert_eq!(t.pen(), 20);
        assert_eq!(t.column(19).unwrap().2, 1.0);
        assert!(t.column(20).unwrap().2 < 0.6 && t.column(20).unwrap().2 < t.column(30).unwrap().2);
    }

    #[test]
    fn an_empty_trace_is_all_unlit() {
        let t = Trace::new(Grid { cols: 3, rows: 2, ..CELL });
        let unlit = Dot { lit: false, radius: DOT_RADIUS * UNLIT_SCALE };
        assert!((0..3).all(|c| (0..2).all(|r| t.dot(c, r) == unlit)));
        // Outside the matrix: unlit, not a panic.
        assert_eq!(t.dot(9, 9), unlit);
    }

    #[test]
    fn a_matrix_without_columns_or_rows_does_not_panic() {
        for (cols, rows) in [(0, 6), (5, 0), (0, 0), (5, 1)] {
            let grid = Grid { cols, rows, pitch: 3, speed: 1 };
            let mut t = Trace::new(grid);
            t.step(Gauge::Load, 50.0);
            assert_eq!(t.pen(), if cols == 0 { 0 } else { 1 });
            let _ = Trace::primed(grid, Gauge::Battery, 50.0);
        }
    }

    /// `cargo test -p hyprshell-core ecg -- --ignored --nocapture`
    #[test]
    #[ignore = "a picture, to be looked at"]
    fn ecg() {
        for v in [10.0, 80.0, 98.0] {
            println!("{v}\n{}\n", drawing(&Trace::primed(READOUT, Gauge::Load, v)));
        }
        let odd = (EPISODE..).find(|b| brugada(*b, 0.8)).unwrap();
        let mut t = Trace::new(READOUT).from_beat(odd - 1);
        (0..37).for_each(|_| t.step(Gauge::Load, 60.0));
        println!("brugada\n{}\n", drawing(&t));
    }
}
