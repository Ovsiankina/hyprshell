//! The lock screen's state: what was typed, as shapes; the check and what
//! came of it; where every moving part is. No iced, no PAM, no Wayland: the
//! shell's `lock` mode feeds it keys, verdicts and the time, and draws its
//! [`LockView`], which holds the names of shapes and never a letter.
//!
//! The times are `docs/design/lock/HOWTO.md`, sections 2, 3 and 6, and `lock`
//! in `docs/design/motion.json` where the two differ. As
//! everywhere, a moving part is a number that is 1 away and 0 home, and it
//! turns around from where it is. Keys count from the first moment.
//!
//! The one way out is [`Lock::verdict`] with [`Verdict::Right`] for a check
//! that [`Lock::key`] started; [`Lock::unlocked`] says so and nothing else
//! may be taken for it.

pub mod auth;
pub mod faillock;
pub mod place;
pub mod readings;
#[cfg(test)]
mod tests;

pub use auth::{Authenticator, Password, Verdict};

use crate::config::{Colors, Mode};
use crate::mark::{Mark, MarkView, Which};
use crate::motion::{EASE, FAST, LINEAR, OUT, Pace, SHUT, SLOW, Tween};
use crate::view::{PAINT_PERIOD, PAINT_SPEED};
use std::time::Duration;

/// The shapes of `docs/design/lock/shapes/`.
pub const SHAPES: [&str; 20] = [
    "blob", "splat", "puddle", "drip", "bean", "pair", "trio", "clover", "petal", "slab", "leaf", "tri", "kite", "hex", "star",
    "burst", "arch", "pill", "step", "cross",
];
/// From one shape to the next.
pub const PITCH: f32 = 48.0;
/// A shape is not one of the last so many.
const APART: usize = 8;

/// The ground is flat after this.
const SHEET_MS: u64 = 640;
/// The last part has left after this.
const EXIT_MS: u64 = 500;
const SHIVER_MS: u64 = 420;
/// When date, clock and readings begin to come, and what is on the plates:
/// `lock` in `motion.json`, one cascade over all of them.
const TOP_MS: [u64; 6] = [440, 454, 468, 482, 495, 509];
const CONTENT_MS: [u64; 5] = [411, 425, 439, 452, 466];
const BREAK_MS: u64 = 120;

const WHOLE: Glitch = Glitch::WHOLE;
const fn torn(red: f32, cyan: f32, top: f32, bottom: f32) -> Glitch {
    Glitch { red, cyan, top, bottom }
}
/// Held frames: from when, and how the shape is drawn from then on.
const ARRIVE: [(u64, Glitch); 5] =
    [(0, torn(-9.0, 8.0, 0.10, 0.58)), (52, torn(-6.0, 7.0, 0.34, 0.0)), (100, torn(-4.0, 4.0, 0.0, 0.0)), (152, torn(-2.0, 2.0, 0.0, 0.0)), (200, WHOLE)];
const SHIVER: [(u64, Glitch); 3] = [(0, torn(-2.0, 2.0, 0.0, 0.0)), (139, torn(2.0, -3.0, 0.0, 0.0)), (277, torn(-3.0, 1.0, 0.0, 0.0))];
const BREAK: [(u64, Glitch); 3] = [(0, torn(-6.0, 6.0, 0.0, 0.38)), (41, torn(9.0, -9.0, 0.52, 0.12)), (80, torn(-12.0, 12.0, 0.22, 0.66))];

/// How a shape is drawn in one held frame: itself, a copy in `glitch-red`
/// moved by `red` px and one in `glitch-cyan` moved by `cyan`, all three cut
/// to a band: `top` and `bottom` are the parts of its height that are cut off.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glitch {
    pub red: f32,
    pub cyan: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Glitch {
    pub const WHOLE: Glitch = torn(0.0, 0.0, 0.0, 0.0);
}

/// A key, as far as the lock tells keys apart.
#[derive(Clone, Copy)]
pub enum Key<'a> {
    /// What the key types. It goes into the password and nowhere else.
    Text(&'a str),
    Backspace,
    /// Esc, or ctrl u: the field is emptied.
    Clear,
    /// Also the word `unlock`.
    Enter,
}

/// Not printed: a text is a part of the password.
impl std::fmt::Debug for Key<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key")
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Shape {
    name: &'static str,
    born: Duration,
}

/// Shapes that break up where they stood.
#[derive(Clone, PartialEq, Debug)]
struct Broken {
    shapes: Vec<&'static str>,
    since: Duration,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Warn {
    None,
    Wrong(Option<u32>),
    Failed,
    /// Locked out, and nobody knows for how long.
    TooMany,
    /// Locked out until then.
    Wait(Duration),
}

/// Where the moving parts are. 1 is away, 0 is home.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Parts<T = f32> {
    /// The column, in heights of the screen above its place. It leaves a
    /// little further than it came from: 1.01.
    pub column: T,
    /// The title in the column: 1 is unseen.
    pub title: T,
    /// Password, player, day and night: in widths of the plate left of its
    /// place, under the rail. They leave to 1.3.
    pub plates: [T; 3],
    /// Date, clock and the four readings: 1 is unseen and 14px above.
    pub top: [T; 6],
    /// What is on the plates, the same way: the field, the player's text, its
    /// controls, its bar, the button.
    pub content: [T; 5],
    /// The dot field: 1 is unseen.
    pub field: T,
    /// The swirl above the title, covered from its bottom edge up.
    pub swirl_top: T,
    /// The swirl below it, covered from its top edge down.
    pub swirl_bottom: T,
    /// On the way out: the ground's left and right edges close in, 1 is as
    /// wide as the column.
    pub part: T,
    /// On the way out: the ground, in heights of the screen above its place.
    /// It leaves with the column, and stays home while that is still falling.
    pub ground: T,
    /// On the way out: date, clock, readings and dot field, 1 is unseen.
    pub fade: T,
}

/// The ground.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sheet {
    /// Dots that grow, `t_ms` of the design's 640 after the lock began. They
    /// stop where they are when the unlock comes first.
    Dots { t_ms: f32 },
    Flat,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ShapeView {
    /// One of [`SHAPES`].
    pub name: &'static str,
    /// From the first place of the row, px, before the row is shifted.
    pub x: f32,
    pub glitch: Glitch,
}

/// What a lock surface draws. The same on every output.
#[derive(Clone, PartialEq, Debug)]
pub struct LockView {
    pub sheet: Sheet,
    pub parts: Parts,
    /// The row. How many fit depends on the output: [`place::shift`] says
    /// how far the row is moved, [`place::caret`] where the caret stands.
    pub shapes: Vec<ShapeView>,
    /// Shapes that break up, in a layer nothing moves: the whole row as it was.
    pub broken: Vec<ShapeView>,
    /// The caret is shown.
    pub caret: bool,
    /// In the empty field.
    pub placeholder: &'static str,
    /// The caption above the password plate.
    pub warn: Option<String>,
    /// `caps lock is on`, beside it.
    pub caps: bool,
    /// Of both swirls of the column.
    pub phase: f32,
    pub emblem: Option<MarkView>,
    /// The way out has begun: this is drawn on the exit's surface.
    pub leaving: bool,
}

/// The paint's phase as the design's loop would have it, in closed form:
/// `phase += dt * 0.32 * (1 + boost)`, `boost *= exp(-2.6 * dt)`.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Paint {
    phase: f64,
    boost: f64,
    since: Duration,
}

const DECAY: f64 = 2.6;
const BOOST_LETTER: f64 = 3.0;
const BOOST_WRONG: f64 = -14.0;
const BOOST_RIGHT: f64 = 16.0;

impl Paint {
    fn boost(&self, now: Duration) -> f64 {
        self.boost * (-DECAY * now.saturating_sub(self.since).as_secs_f64()).exp()
    }

    fn phase(&self, now: Duration) -> f64 {
        let dt = now.saturating_sub(self.since).as_secs_f64();
        self.phase + PAINT_SPEED * (dt + self.boost * (1.0 - (-DECAY * dt).exp()) / DECAY)
    }

    fn push(&mut self, boost: f64, now: Duration) {
        *self = Paint { phase: self.phase(now).rem_euclid(PAINT_PERIOD), boost, since: now };
    }
}

#[derive(Clone, Debug)]
pub struct Lock {
    pace: Pace,
    began: Duration,
    /// The compositor said `locked`.
    locked: bool,
    password: Password,
    shapes: Vec<Shape>,
    seed: u64,
    /// The shapes a letter can become.
    set: Vec<&'static str>,
    /// A check is under way since then.
    asked: Option<Duration>,
    /// The shapes on screen are those of the password that is being checked.
    held: bool,
    broken: Option<Broken>,
    warn: Warn,
    caps: bool,
    paint: Paint,
    parts: Parts<Tween>,
    emblem: Mark,
    /// It broke up over a wrong password and comes again once it is gone.
    emblem_again: bool,
    /// The right password came.
    right: bool,
    /// The way out began then.
    left: Option<Duration>,
}

impl Clone for Password {
    /// A copy of the lock's state carries no password.
    fn clone(&self) -> Self {
        Password::default()
    }
}

impl Lock {
    /// A lock that begins now. `seed` picks the shapes; any number that is
    /// not the same every time will do.
    pub fn new(now: Duration, pace: Pace, seed: u64) -> Lock {
        let away = Tween::still(1.0);
        let home = Tween::still(0.0);
        let mut parts =
            Parts { column: away, plates: [away; 3], top: [away; 6], content: [away; 5], field: away, swirl_top: away, swirl_bottom: away, part: home, ground: home, fade: home, title: away };
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        parts.column.retarget(0.0, now, d(320), d(420), SLOW);
        parts.title.retarget(0.0, now, d(260), d(320), EASE);
        for (i, plate) in parts.plates.iter_mut().enumerate() {
            plate.retarget(0.0, now, c(380 + 20 * i as u64), c(140), FAST);
        }
        for (i, unit) in parts.top.iter_mut().enumerate() {
            unit.retarget(0.0, now, c(TOP_MS[i]), c(90), FAST);
        }
        for (i, unit) in parts.content.iter_mut().enumerate() {
            unit.retarget(0.0, now, c(CONTENT_MS[i]), c(90), FAST);
        }
        parts.field.retarget(0.0, now, d(560), d(420), LINEAR);
        parts.swirl_top.retarget(0.0, now, d(640), d(460), SLOW);
        parts.swirl_bottom.retarget(0.0, now, d(650), d(620), SLOW);
        let mut emblem = Mark::new(Which::Lock);
        emblem.arrive(now, 560, pace);
        Lock {
            pace,
            began: now,
            locked: false,
            password: Password::default(),
            shapes: Vec::new(),
            // xorshift does not leave zero.
            seed: seed | 1,
            set: SHAPES.to_vec(),
            asked: None,
            held: false,
            broken: None,
            warn: Warn::None,
            caps: false,
            paint: Paint { phase: 0.0, boost: 0.0, since: now },
            parts,
            emblem,
            emblem_again: false,
            right: false,
            left: None,
        }
    }

    /// Only these stand for letters. One is enough; none is not.
    pub fn with_shapes(mut self, set: Vec<&'static str>) -> Lock {
        self.set = set;
        self
    }

    /// The first frame is on its way: the arrival counts from now. The first
    /// frame is built with the pipelines, which takes 100 ms and more, and the
    /// design's times count from what is seen. What was typed stays.
    pub fn begin(&mut self, now: Duration) {
        if self.left.is_some() {
            return;
        }
        let fresh = Lock::new(now, self.pace, self.seed);
        self.began = fresh.began;
        self.paint = fresh.paint;
        self.parts = fresh.parts;
        self.emblem = fresh.emblem;
    }

    /// The compositor's `locked` event came. Before it nothing is checked.
    pub fn locked(&mut self) {
        self.locked = true;
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// A check is under way.
    pub fn checking(&self) -> bool {
        self.asked.is_some()
    }

    /// The right password came. The session may be unlocked, and only then.
    pub fn unlocked(&self) -> bool {
        self.right
    }

    /// Unlocked, and every part has left.
    pub fn gone(&self, now: Duration) -> bool {
        self.left.is_some_and(|at| now >= at + self.exit())
    }

    fn exit(&self) -> Duration {
        Duration::from_millis(self.pace.control(100).max(self.pace.decor(EXIT_MS)))
    }

    pub fn set_caps(&mut self, on: bool) {
        self.caps = on;
    }

    fn waiting(&self, now: Duration) -> bool {
        matches!(self.warn, Warn::Wait(until) if now < until)
    }

    /// A key. `Some` is a password to check: hand it to the authenticator and
    /// bring its answer to [`Lock::verdict`].
    pub fn key(&mut self, key: Key, now: Duration) -> Option<Password> {
        if self.unlocked() || self.waiting(now) {
            return None;
        }
        match key {
            Key::Text(text) => {
                for letter in text.chars().filter(|c| !c.is_control()) {
                    if self.held {
                        self.wipe(now);
                    }
                    if !self.password.push(letter.encode_utf8(&mut [0; 4])) {
                        break;
                    }
                    let name = self.pick();
                    self.shapes.push(Shape { name, born: now });
                    if self.asked.is_none() {
                        self.warn = Warn::None;
                    }
                    self.paint.push(BOOST_LETTER, now);
                }
            }
            Key::Backspace if !self.held => {
                self.password.pop();
                self.shapes.pop();
            }
            Key::Clear if !self.held => {
                self.wipe(now);
                self.password.wipe();
            }
            Key::Enter if self.locked && self.asked.is_none() && !self.password.is_empty() => {
                self.asked = Some(now);
                self.held = true;
                self.warn = Warn::None;
                return Some(std::mem::take(&mut self.password));
            }
            _ => {}
        }
        None
    }

    /// What the authenticator said. True when the session is to be unlocked:
    /// only for [`Verdict::Right`], and only when a check was under way.
    pub fn verdict(&mut self, verdict: Verdict, now: Duration) -> bool {
        if self.asked.is_none() || self.unlocked() {
            return false;
        }
        if verdict == Verdict::Right {
            // The shapes shiver on until `leave`: the look of the check.
            self.right = true;
            self.password.wipe();
            return true;
        }
        self.asked = None;
        if self.held || matches!(verdict, Verdict::LockedOut { .. }) {
            self.wipe(now);
            self.password.wipe();
        }
        self.paint.push(BOOST_WRONG, now);
        self.emblem.leave(now, self.pace);
        self.emblem_again = true;
        self.warn = match verdict {
            Verdict::Wrong { left } => Warn::Wrong(left.filter(|n| *n > 0)),
            Verdict::LockedOut { secs: Some(secs) } => Warn::Wait(now + Duration::from_secs(secs)),
            Verdict::LockedOut { secs: None } => Warn::TooMany,
            Verdict::Failed | Verdict::Right => Warn::Failed,
        };
        false
    }

    /// Every part leaves, from where it is. The shell calls it when the
    /// session is being unlocked; before the right password it does nothing.
    pub fn leave(&mut self, now: Duration) {
        if !self.right || self.left.is_some() {
            return;
        }
        self.wipe(now);
        self.asked = None;
        self.paint.push(BOOST_RIGHT, now);
        self.left = Some(now);
        self.warn = Warn::None;
        self.emblem_again = false;
        self.emblem.leave(now, self.pace);
        let (c, d) = (|ms| self.pace.control(ms), |ms| self.pace.decor(ms));
        let p = &mut self.parts;
        for plate in &mut p.plates {
            plate.retarget(1.3, now, 0, c(100), OUT);
        }
        p.fade.retarget(1.0, now, 0, c(80), LINEAR);
        p.part.retarget(1.0, now, 0, d(140), SHUT);
        p.swirl_top.retarget(1.0, now, 0, d(220), SHUT);
        p.swirl_bottom.retarget(1.0, now, 0, d(300), SHUT);
        p.column.retarget(1.01, now, d(200), d(300), SHUT);
        p.ground.retarget(1.01, now, d(200), d(300), SHUT);
        // Whatever of the rest was still arriving stops where it is.
        for unit in p.top.iter_mut().chain(&mut p.content).chain([&mut p.field, &mut p.title]) {
            *unit = Tween::still(unit.value(now));
        }
    }

    /// The shapes break up where they stand.
    fn wipe(&mut self, now: Duration) {
        let shapes: Vec<_> = self.shapes.drain(..).map(|s| s.name).collect();
        self.held = false;
        if !shapes.is_empty() && self.pace.decor(BREAK_MS) > 0 {
            self.broken = Some(Broken { shapes, since: now });
        }
    }

    /// Any shape but the last eight. The key has no part in it.
    fn pick(&mut self) -> &'static str {
        // Of a short list as many as leave a choice.
        let apart = APART.min(self.set.len().saturating_sub(1));
        loop {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;
            let name = self.set[(self.seed >> 32) as usize % self.set.len()];
            let recent = &self.shapes[self.shapes.len().saturating_sub(apart)..];
            if recent.iter().all(|s| s.name != name) {
                return name;
            }
        }
    }

    /// Call with every message, before anything else.
    pub fn advance(&mut self, now: Duration) {
        self.emblem.advance(now);
        if self.emblem_again && self.emblem.view().is_none() {
            self.emblem_again = false;
            self.emblem.arrive(now, 0, self.pace);
        }
        if self.broken.as_ref().is_some_and(|b| now >= b.since + self.ms(BREAK_MS)) {
            self.broken = None;
        }
        if matches!(self.warn, Warn::Wait(until) if now >= until) {
            self.warn = Warn::None;
        }
    }

    /// The impulse of the paint right now.
    pub fn boost(&self, now: Duration) -> f32 {
        self.paint.boost(now) as f32
    }

    /// The phase of the column's paint. It stands still without motion.
    pub fn phase(&self, now: Duration) -> f32 {
        match self.pace.decor == 0.0 {
            true => 0.0,
            false => self.paint.phase(now).rem_euclid(PAINT_PERIOD) as f32,
        }
    }

    /// A decoration's time at this pace.
    fn ms(&self, ms: u64) -> Duration {
        Duration::from_millis(self.pace.decor(ms))
    }

    /// The frame of `frames` that holds `since` after its start, and when
    /// the next one comes.
    fn frame(&self, frames: &[(u64, Glitch)], since: Duration) -> (Glitch, Option<Duration>) {
        let now = frames.iter().rposition(|(from, _)| since >= self.ms(*from)).unwrap_or(0);
        (frames[now].1, frames.get(now + 1).map(|(from, _)| self.ms(*from)))
    }

    fn glitch(&self, shape: &Shape, now: Duration) -> (Glitch, Option<Duration>) {
        if self.pace.decor == 0.0 {
            return (WHOLE, None);
        }
        if let (true, Some(asked)) = (self.held, self.asked) {
            // Not stretched by the pace: the design's loop has one length.
            let since = now.saturating_sub(asked);
            let turn = Duration::from_millis(SHIVER_MS);
            let turns = (since.as_millis() / turn.as_millis()) as u32;
            let into = since - turn * turns;
            let at = SHIVER.iter().rposition(|(from, _)| into >= Duration::from_millis(*from)).unwrap_or(0);
            let next = SHIVER.get(at + 1).map_or(turn, |(from, _)| Duration::from_millis(*from));
            return (SHIVER[at].1, Some(asked + turn * turns + next));
        }
        let (glitch, next) = self.frame(&ARRIVE, now.saturating_sub(shape.born));
        (glitch, next.map(|at| shape.born + at))
    }

    /// When the picture changes next without a tween running: a held frame
    /// of a shape, a second of the countdown, a beat of the emblem.
    pub fn wake(&self, now: Duration) -> Option<Duration> {
        let shapes = self.shapes.iter().filter_map(|s| self.glitch(s, now).1);
        let broken = self.broken.as_ref().map(|b| {
            let next = self.frame(&BREAK, now.saturating_sub(b.since)).1.unwrap_or(self.ms(BREAK_MS));
            b.since + next
        });
        let second = match self.warn {
            Warn::Wait(until) if now < until => {
                let left = until - now;
                let whole = Duration::from_secs(left.as_secs());
                Some(now + if left == whole { Duration::from_secs(1) } else { left - whole })
            }
            _ => None,
        };
        shapes.chain(broken).chain(second).chain(self.emblem.next_deadline()).min()
    }

    /// Something moves from frame to frame.
    pub fn running(&self, now: Duration) -> bool {
        if let Some(left) = self.left {
            return now < left + self.exit();
        }
        let p = &self.parts;
        let tweens = [p.column, p.title, p.field, p.swirl_top, p.swirl_bottom].into_iter().chain(p.plates).chain(p.top).chain(p.content);
        matches!(self.sheet(now), Sheet::Dots { .. }) || tweens.into_iter().any(|t| t.running(now))
    }

    fn sheet(&self, now: Duration) -> Sheet {
        // On the way out the dots stand where the unlock found them.
        let at = self.left.unwrap_or(now).saturating_sub(self.began);
        match self.pace.decor > 0.0 && at < self.ms(SHEET_MS) {
            true => Sheet::Dots { t_ms: at.as_secs_f32() * 1000.0 / self.pace.decor },
            false => Sheet::Flat,
        }
    }

    fn caption(&self, now: Duration) -> Option<String> {
        match self.warn {
            Warn::None => None,
            Warn::Wrong(None) => Some("wrong password".into()),
            Warn::Wrong(Some(1)) => Some("wrong password, 1 try left".into()),
            Warn::Wrong(Some(n)) => Some(format!("wrong password, {n} tries left")),
            Warn::Failed => Some("could not check the password".into()),
            Warn::TooMany => Some("too many tries".into()),
            Warn::Wait(until) if now < until => {
                let secs = (until - now).as_millis().div_ceil(1000);
                Some(format!("too many tries. again in {}:{:02}", secs / 60, secs % 60))
            }
            Warn::Wait(_) => None,
        }
    }

    pub fn view(&self, now: Duration) -> LockView {
        let p = &self.parts;
        let at = |t: &Tween| t.value(now);
        let waiting = self.waiting(now);
        let broken = self.broken.as_ref().filter(|b| now < b.since + self.ms(BREAK_MS));
        LockView {
            sheet: self.sheet(now),
            parts: Parts {
                column: at(&p.column),
                plates: p.plates.map(|t| at(&t)),
                top: p.top.map(|t| at(&t)),
                content: p.content.map(|t| at(&t)),
                field: at(&p.field),
                swirl_top: at(&p.swirl_top),
                swirl_bottom: at(&p.swirl_bottom),
                part: at(&p.part),
                ground: at(&p.ground),
                title: at(&p.title),
                fade: at(&p.fade),
            },
            shapes: self.shapes.iter().enumerate().map(|(i, s)| ShapeView { name: s.name, x: i as f32 * PITCH, glitch: self.glitch(s, now).0 }).collect(),
            broken: broken.map_or_else(Vec::new, |b| {
                let glitch = self.frame(&BREAK, now.saturating_sub(b.since)).0;
                b.shapes.iter().enumerate().map(|(i, &name)| ShapeView { name, x: i as f32 * PITCH, glitch }).collect()
            }),
            caret: !(self.held || waiting || self.unlocked()),
            placeholder: match (self.held || self.unlocked(), waiting) {
                (true, _) => "",
                (false, true) => "wait",
                (false, false) => "password",
            },
            warn: self.caption(now),
            caps: self.caps,
            phase: self.phase(now),
            emblem: self.emblem.view(),
            leaving: self.left.is_some(),
        }
    }
}

/// Whether the surface on this output has the field, the day and night button
/// and the emblem. One output does: `main`, the one that had the focus, or the
/// first one while that is not there. A surface whose output is not known yet
/// has them: a field too many is better than none. Keys count on every output.
pub fn has_field<'a>(main: Option<&str>, mut outputs: impl Iterator<Item = &'a str> + Clone, here: Option<&str>) -> bool {
    let Some(here) = here else { return true };
    match main.filter(|main| outputs.clone().any(|o| o == *main)).or_else(|| outputs.next()) {
        Some(one) => one == here,
        None => true,
    }
}

/// Nobody can see the lock: every monitor that is in use is switched off
/// (dpms). Hyprland 0.57 has no event for it, so the shell asks once a minute.
pub fn asleep(monitors: &[crate::hypr::Monitor]) -> bool {
    let mut used = monitors.iter().filter(|m| !m.disabled).peekable();
    used.peek().is_some() && used.all(|m| !m.dpms_status)
}

/// The day and night button: the other mode. The shell writes the config as
/// the control menu does, and every color changes in the same frame.
pub fn press_mode(colors: &mut Colors) {
    colors.mode = match colors.mode {
        Mode::Day => Mode::Night,
        Mode::Night => Mode::Day,
    };
}

/// `up 6 h 20 min`, beside the date. Nothing in the first minute.
pub fn uptime(secs: u64) -> String {
    match (secs / 3600, secs / 60 % 60) {
        (0, 0) => String::new(),
        (0, m) => format!("up {m} min"),
        (h, m) => format!("up {h} h {m} min"),
    }
}

/// The name of the user with this id, from the text of `/etc/passwd`.
// shortcut: an account that is not in the file (LDAP, systemd-homed) is not
// found, and the lock then refuses to start; ask the system when one is used.
pub fn user_of(passwd: &str, uid: u32) -> Option<&str> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        (fields.nth(1)?.parse() == Ok(uid) && !name.is_empty()).then_some(name)
    })
}

/// The button names the mode it brings.
pub fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Day => "night mode",
        Mode::Night => "day mode",
    }
}
