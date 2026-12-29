//! The bottom of the control menu: a month, a to do list and the timer, one at
//! a time, or none of them. The tasks live in `agenda.toml` next to the config,
//! and with them the [`crate::pomodoro`] and the [`crate::stopwatch`] of the
//! timer; the month is only looked at.
//!
//! Every call takes the time: nothing here reads a clock. After every change:
//! [`Agenda::save`], on the blocking pool, one at a time and in order (they
//! replace one file).

use crate::config::{Config, Rhythm, real, write_atomic};
use crate::controls::{Field, Order};
use crate::jotter;
use crate::notify::{CardText, Note};
use crate::clocks::{self, Clock, ClockView, Do};
use crate::pomodoro::Pomodoro;
use crate::side::Side;
use crate::state::State;
use crate::stopwatch::Stopwatch;
use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The header of the calendar. The week starts on monday.
pub const WEEKDAYS: [&str; 7] = ["mo", "tu", "we", "th", "fr", "sa", "su"];
const MONTHS: [&str; 12] = [
    "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
];
/// On a screen lower than this only the tabs show at first, so that the
/// notifications have room.
const LOW: u32 = 1200;

/// The month on show, counted from the current one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Month(i32);

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MonthView {
    /// `december 2026`. Pressing it is [`Month::today`].
    pub title: String,
    /// Always six rows, so the plate keeps its height.
    pub weeks: [[Day; 7]; 6],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Day {
    pub number: u32,
    pub kind: DayKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DayKind {
    Today,
    In,
    /// Of the month before or after.
    Out,
}

impl Month {
    pub fn previous(&mut self) {
        self.0 -= 1;
    }

    pub fn next(&mut self) {
        self.0 += 1;
    }

    pub fn today(&mut self) {
        self.0 = 0;
    }

    pub fn view(self, today: NaiveDate) -> MonthView {
        let months = today.year() * 12 + today.month0() as i32 + self.0;
        let (year, month0) = (months.div_euclid(12), months.rem_euclid(12) as u32);
        // chrono ends 260,000 years from now; past that the grid stays on today's month.
        let first = NaiveDate::from_ymd_opt(year, month0 + 1, 1).unwrap_or(today);
        let start = first - Days::new(u64::from(first.weekday().num_days_from_monday()));
        let day = |cell: usize| {
            let date = start + Days::new(cell as u64);
            let kind = if date == today {
                DayKind::Today
            } else if date.month0() == month0 {
                DayKind::In
            } else {
                DayKind::Out
            };
            Day { number: date.day(), kind }
        };
        MonthView {
            title: format!("{} {year}", MONTHS[month0 as usize]),
            weeks: std::array::from_fn(|w| std::array::from_fn(|d| day(w * 7 + d))),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Agenda {
    /// The page on show.
    pub tab: Tab,
    /// Newest first.
    pub tasks: Vec<Task>,
    /// The clock on the timer's page, and the one used last.
    pub clock: Clock,
    pub pomodoro: Pomodoro,
    pub stopwatch: Stopwatch,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub text: String,
    pub done: bool,
}

/// `agenda.toml` in the folder of the config.
pub fn path() -> PathBuf {
    Config::default_path().with_file_name("agenda.toml")
}

impl Agenda {
    /// `false`, and no task, when there is nothing but space in it.
    pub fn add(&mut self, text: &str) -> bool {
        let text = text.trim().to_string();
        let real = !text.is_empty();
        if real {
            self.tasks.insert(0, Task { text, done: false });
        }
        real
    }

    /// Done, or not done after all.
    pub fn tick(&mut self, task: usize) {
        if let Some(t) = self.tasks.get_mut(task) {
            t.done = !t.done;
        }
    }

    pub fn remove(&mut self, task: usize) {
        if task < self.tasks.len() {
            self.tasks.remove(task);
        }
    }

    /// What the file has, or an empty agenda when it is missing or broken.
    /// Changes nothing on disk.
    pub fn load(path: &Path) -> Self {
        let mut agenda = Self::read(path).unwrap_or_else(|problem| {
            tracing::warn!("{}: {problem}; starting with an empty agenda", path.display());
            Self::default()
        });
        agenda.pomodoro.put_right();
        if !Tab::ALL.contains(&agenda.tab) {
            agenda.tab = Tab::default();
        }
        agenda
    }

    fn read(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Replaces the file in one step. One that cannot be read is moved to
    /// `agenda.toml.broken` first: somebody's tasks may be in it. Blocking.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if Self::read(path).is_err() {
            let path = real(path);
            std::fs::rename(&path, path.with_extension("toml.broken"))?;
        }
        write_atomic(path, &toml::to_string(self).map_err(std::io::Error::other)?)
    }
}

/// A countdown. Running, it is only the moment it ends, so it goes on while the
/// shell restarts or the machine sleeps.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    minutes: u32,
    /// What is left while it does not run.
    left_ms: u64,
    /// When it ends, in unix time, while it runs.
    ends_ms: Option<u64>,
}

impl Default for Timer {
    fn default() -> Self {
        let minutes = 25;
        Self { minutes, left_ms: full(minutes), ends_ms: None }
    }
}

fn full(minutes: u32) -> u64 {
    u64::from(minutes) * 60_000
}

pub(crate) fn unix_ms(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

impl Timer {
    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    /// It has rung, and was not filled again.
    pub fn over(&self) -> bool {
        !self.running() && self.left_ms == 0
    }

    pub fn running(&self) -> bool {
        self.ends_ms.is_some()
    }

    /// Full, and it stands.
    pub(crate) fn fresh(&self) -> bool {
        !self.running() && self.left_ms == full(self.minutes)
    }

    /// Another length: stops, and is full. From a minute to a day.
    pub fn set(&mut self, minutes: u32) {
        self.minutes = minutes.clamp(1, 24 * 60);
        self.left_ms = full(self.minutes);
        self.ends_ms = None;
    }

    /// Goes on from where it was paused, or from the start after it ended.
    pub fn start(&mut self, now: SystemTime) {
        if self.running() {
            return;
        }
        if self.left_ms == 0 {
            self.left_ms = full(self.minutes);
        }
        self.ends_ms = Some(unix_ms(now) + self.left_ms);
    }

    /// Does nothing to a countdown that is over and has not rung yet.
    pub fn pause(&mut self, now: SystemTime) {
        let left = self.left_ms_at(now);
        if left > 0 {
            self.left_ms = left;
            self.ends_ms = None;
        }
    }


    fn left_ms_at(&self, now: SystemTime) -> u64 {
        // Never more than the length, also when the clock was set back.
        self.ends_ms.map_or(self.left_ms, |end| end.saturating_sub(unix_ms(now)).min(full(self.minutes)))
    }

    /// What is left. A second that has begun counts.
    pub fn seconds(&self, now: SystemTime) -> u64 {
        self.left_ms_at(now).div_ceil(1000)
    }

    /// `24:59`.
    pub fn face(&self, now: SystemTime) -> String {
        let s = self.seconds(now);
        format!("{:02}:{:02}", s / 60, s % 60)
    }

    /// When it ends, or when the face changes if that is seen, in unix time.
    /// `None` when it does not run.
    pub(crate) fn next_change(&self, now: SystemTime, seen: bool) -> Option<u64> {
        let end = self.ends_ms?;
        Some(if seen { end - self.seconds(now).saturating_sub(1) * 1000 } else { end })
    }

    /// When it ended, once: it has only just been noticed.
    pub fn ring(&mut self, now: SystemTime) -> Option<SystemTime> {
        let end = self.ends_ms.filter(|_| self.left_ms_at(now) == 0)?;
        self.left_ms = 0;
        self.ends_ms = None;
        Some(UNIX_EPOCH + Duration::from_millis(end))
    }

    /// Bounds for what a hand-edited file may say.
    pub(crate) fn put_right(&mut self) {
        self.minutes = self.minutes.clamp(1, 24 * 60);
        self.left_ms = self.left_ms.min(full(self.minutes));
    }
}

/// The pages of the agenda.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tab {
    #[default]
    // What it was called in a file from before.
    #[serde(alias = "calendar")]
    Days,
    ToDo,
    #[serde(alias = "pomodoro", alias = "stopwatch")]
    Timer,
    Notes,
}

impl Tab {
    /// The ones with a tab. The notes are ready and wait for their design:
    /// nothing turns to them before they are here.
    pub const ALL: &[Tab] = &[Tab::Days, Tab::ToDo, Tab::Timer];

    pub const fn name(self) -> &'static str {
        match self {
            Tab::Days => "days",
            Tab::ToDo => "to do",
            Tab::Timer => "timer",
            Tab::Notes => "notes",
        }
    }
}

/// What a hand did on the agenda. The numbers count tasks.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    /// To this page, or fold the plate when it is there already.
    Turn(Tab),
    Previous,
    Next,
    Today,
    /// The wheel over the month: notches, up is positive.
    Scroll(f32),
    /// A click on the empty field.
    Type,
    Draft(String),
    Add,
    Tick(usize),
    Remove(usize),
    Clock(clocks::Hand),
    /// All of the notes, as they are now.
    Write(String),
    /// Copy this bullet of the notes, by its line.
    Copy(usize),
}

/// A key on the control menu, while nothing is typed there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    /// Page down is 1, page up -1; with ctrl it is the next tab.
    Page(i32),
    Tab(i32),
    /// `n`: a new task.
    New,
    /// Space or `s`.
    Run,
    /// `r`.
    Reset,
    /// `l`.
    Lap,
}

/// The page on show, with what is on it.
#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    /// None: the plate is folded to its tabs.
    Folded,
    Days(MonthView),
    ToDo { tasks: Vec<Task>, draft: String, typing: bool },
    Timer { clock: ClockView, rhythm: Rhythm },
    /// The text, and the bullets in it.
    Notes { text: String, bullets: Vec<(usize, String)> },
}

impl State {
    /// The plate shows only its tabs. By the height of the screen, until a
    /// press on a tab says otherwise.
    pub fn agenda_folded(&self) -> bool {
        self.agenda_folds.unwrap_or_else(|| {
            let screen = self.sides.get(&Side::Right).and_then(|p| self.monitors.get(&p.output));
            screen.is_some_and(|m| m.size.1 < LOW)
        })
    }

    pub fn page(&self) -> Page {
        let agenda = &self.agenda;
        match agenda.tab {
            _ if self.agenda_folded() => Page::Folded,
            Tab::Days => Page::Days(self.month.view(self.date)),
            Tab::ToDo => Page::ToDo { tasks: agenda.tasks.clone(), draft: self.draft.clone(), typing: self.typing },
            Tab::Timer => Page::Timer { clock: self.clock_view(), rhythm: self.config.timer.rhythm },
            Tab::Notes => Page::Notes {
                text: self.jotter.clone(),
                bullets: jotter::bullets(&self.jotter).into_iter().map(|(i, text)| (i, text.into())).collect(),
            },
        }
    }

    pub fn agenda(&mut self, hand: Hand) -> Order {
        if !self.side_open(Side::Right) {
            return Order::Nothing;
        }
        let folded = self.agenda_folded();
        let agenda = &mut self.agenda;
        // A press on anything else takes the keyboard from the field.
        let stays = matches!(hand, Hand::Type | Hand::Draft(_) | Hand::Add);
        self.typing &= stays;
        match hand {
            Hand::Turn(tab) => {
                self.agenda_folds = Some(!folded && agenda.tab == tab);
                agenda.tab = tab;
                return Order::Keep;
            }
            Hand::Previous => self.month.previous(),
            Hand::Next => self.month.next(),
            Hand::Today => self.month.today(),
            Hand::Scroll(up) => {
                self.month_scroll += up;
                let whole = self.month_scroll.trunc();
                self.month_scroll -= whole;
                self.month.0 -= whole as i32;
            }
            Hand::Draft(text) => self.draft = text,
            Hand::Type => {
                self.typing = true;
                return Order::Type(Field::Task);
            }
            Hand::Add => {
                agenda.add(&std::mem::take(&mut self.draft));
                self.typing = true;
                return Order::Type(Field::Task);
            }
            Hand::Tick(task) => {
                agenda.tick(task);
                return Order::Keep;
            }
            Hand::Remove(task) => {
                agenda.remove(task);
                return Order::Keep;
            }
            Hand::Clock(hand) => return self.clock_hand(hand),
            Hand::Write(text) => {
                self.jotter = text;
                return Order::Keep;
            }
            Hand::Copy(line) => {
                let bullet = jotter::bullets(&self.jotter).into_iter().find(|(i, _)| *i == line);
                return bullet.map_or(Order::Nothing, |(_, text)| Order::Copy(text.into()));
            }
        }
        Order::Nothing
    }

    /// What the file had, at start.
    pub fn load_agenda(&mut self, agenda: Agenda) {
        self.agenda = agenda;
        self.agenda.pomodoro.tune(self.config.timer.rhythm);
    }

    /// A key on the control menu. It is the page's, unless something over it
    /// or a field has the keyboard.
    pub fn agenda_key(&mut self, key: Key) -> Order {
        if self.typing || self.color_open() || self.controls.menu.is_some() {
            return Order::Nothing;
        }
        let tab = self.agenda.tab;
        let folded = self.agenda_folded();
        let clock = |what| Hand::Clock(clocks::Hand::Do(what));
        let hand = match (key, tab) {
            (Key::Tab(_), _) if folded => Hand::Turn(tab),
            (Key::Tab(by), _) => {
                let at = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0) as i32;
                Hand::Turn(Tab::ALL[(at + by).rem_euclid(Tab::ALL.len() as i32) as usize])
            }
            _ if folded => return Order::Nothing,
            (Key::Page(by), Tab::Days) => if by < 0 { Hand::Previous } else { Hand::Next },
            (Key::New, Tab::ToDo) => Hand::Type,
            (Key::Run, Tab::Timer) => clock(Do::Toggle),
            (Key::Reset, Tab::Timer) => clock(Do::Reset),
            (Key::Lap, Tab::Timer) if self.agenda.clock == Clock::Stopwatch => clock(Do::Lap),
            _ => return Order::Nothing,
        };
        self.agenda(hand)
    }

}

/// A note of the shell's own.
pub(crate) fn own_note(app: &str, id: u32, title: String, body: String, now: SystemTime) -> Note {
    Note {
        id,
        app: app.into(),
        time: now.into(),
        title,
        body,
        urgent: false,
        critical: false,
        actions: Vec::new(),
        resident: false,
        transient: false,
        timeout: None,
        icon: None,
        card: CardText::default(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    pub fn at(ms: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(1_800_000_000_000 + ms)
    }

    pub const MIN: u64 = 60_000;

    #[test]
    fn the_month_is_the_reference_s() {
        // `reference/geometry/control.txt` was measured on 2026-12-28.
        let v = Month::default().view(day(2026, 12, 28));
        assert_eq!(v.title, "december 2026");
        let row = |w: usize| v.weeks[w].map(|d| d.number);
        assert_eq!(row(0), [30, 1, 2, 3, 4, 5, 6]);
        assert_eq!(row(4), [28, 29, 30, 31, 1, 2, 3]);
        assert_eq!(row(5), [4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(v.weeks[4][0].kind, DayKind::Today);
        let kinds = |k| v.weeks.iter().flatten().filter(|d| d.kind == k).count();
        assert_eq!((kinds(DayKind::Today), kinds(DayKind::In), kinds(DayKind::Out)), (1, 30, 11));
    }

    #[test]
    fn a_month_that_starts_on_monday_starts_in_the_first_cell() {
        let v = Month::default().view(day(2027, 2, 10));
        assert_eq!((v.weeks[0][0].number, v.weeks[0][0].kind), (1, DayKind::In));
        assert_eq!((v.weeks[4][0].number, v.weeks[4][0].kind), (1, DayKind::Out));
    }

    #[test]
    fn months_go_over_the_year_and_back_to_today() {
        let today = day(2026, 12, 31);
        let mut m = Month::default();
        m.next();
        assert_eq!(m.view(today).title, "january 2027");
        m.next();
        assert_eq!(m.view(today).title, "february 2027", "no 31st in february");
        m.today();
        assert_eq!(m, Month::default());
        for _ in 0..13 {
            m.previous();
        }
        assert_eq!(m.view(today).title, "november 2025");
        // Today shows in a neighbour month's grid too.
        m.today();
        m.next();
        assert_eq!(m.view(today).weeks[0][3], Day { number: 31, kind: DayKind::Today });
    }

    #[test]
    fn tasks_are_added_on_top_ticked_and_removed() {
        let mut a = Agenda::default();
        assert!(a.add("  call the dentist "));
        assert!(!a.add("   "));
        assert!(a.add("sync the decks"));
        a.tick(1);
        let task = |text: &str, done| Task { text: text.into(), done };
        assert_eq!(a.tasks, [task("sync the decks", false), task("call the dentist", true)]);
        a.tick(1);
        assert!(!a.tasks[1].done);
        a.remove(0);
        // A second click on a row that is gone.
        a.remove(7);
        a.tick(7);
        assert_eq!(a.tasks, [task("call the dentist", false)]);
    }

    #[test]
    fn the_timer_counts_down_and_rings_once() {
        let mut t = Timer::default();
        assert_eq!((t.face(at(0)).as_str(), t.running(), t.next_change(at(0), true)), ("25:00", false, None));
        t.set(5);
        t.start(at(0));
        assert_eq!(t.face(at(0)), "05:00");
        let next = |t: &Timer, now, seen| t.next_change(at(now), seen).map(|ms| ms - unix_ms(at(0)));
        assert_eq!((next(&t, 0, true), next(&t, 300, true), next(&t, 1000, true)), (Some(1000), Some(1000), Some(2000)));
        assert_eq!(next(&t, 300, false), Some(5 * MIN), "only the end matters");
        assert_eq!(t.face(at(1000)), "04:59");
        assert_eq!(t.face(at(5 * MIN - 1)), "00:01");
        assert_eq!(t.ring(at(5 * MIN - 1)), None);
        assert!(t.running());
        assert_eq!(t.ring(at(9 * MIN)), Some(at(5 * MIN)), "it says when that was");
        assert!(t.ring(at(9 * MIN)).is_none() && t.over());
        assert_eq!((t.face(at(10 * MIN)).as_str(), next(&t, 10 * MIN, true)), ("00:00", None));
        // Starting an ended timer runs its whole length again.
        t.start(at(10 * MIN));
        assert_eq!(t.face(at(10 * MIN)), "05:00");
    }

    #[test]
    fn the_timer_pauses_and_is_set_anew() {
        let mut t = Timer::default();
        t.start(at(0));
        t.start(at(MIN));
        assert_eq!(t.face(at(MIN)), "24:00", "starting twice is starting once");
        t.pause(at(MIN));
        assert!(!t.running());
        assert_eq!(t.face(at(60 * MIN)), "24:00");
        t.pause(at(70 * MIN));
        t.start(at(60 * MIN));
        assert_eq!(t.face(at(61 * MIN)), "23:00");
        t.set(50);
        assert_eq!((t.running(), t.minutes(), t.face(at(0)).as_str()), (false, 50, "50:00"));
    }

    #[test]
    fn a_pause_after_the_end_still_rings() {
        let mut t = Timer::default();
        t.start(at(0));
        t.pause(at(26 * MIN));
        assert!(t.ring(at(26 * MIN)).is_some());
    }

    #[test]
    fn a_clock_set_back_does_not_lengthen_the_timer() {
        let mut t = Timer::default();
        t.start(at(60 * MIN));
        assert_eq!(t.face(at(0)), "25:00");
    }

    pub fn state() -> State {
        let mut s = State::new(Config::default(), crate::clock::ClockTime::hms(10, 9, 30), day(2026, 12, 28));
        s.monitor_added("DP-2", (2560, 1440));
        s.open_side(Side::Right, "DP-2");
        s.unix = at(0);
        s
    }

    #[test]
    fn a_task_is_typed_ticked_and_removed() {
        let mut s = state();
        assert_eq!(s.agenda(Hand::Turn(Tab::ToDo)), Order::Keep);
        assert_eq!(s.agenda(Hand::Type), Order::Type(Field::Task));
        assert!(s.view_model().sides.values().all(|v| v.typing));
        assert_eq!(s.agenda(Hand::Draft("  ".into())), Order::Nothing);
        assert_eq!(s.agenda(Hand::Add), Order::Type(Field::Task), "nothing but space");
        assert!(s.agenda.tasks.is_empty());
        s.agenda(Hand::Draft("call the dentist".into()));
        assert_eq!(s.agenda(Hand::Add), Order::Type(Field::Task), "the next one can be typed at once");
        let Page::ToDo { tasks, draft, typing: true } = s.page() else { panic!("the field keeps the keyboard") };
        assert_eq!((tasks.len(), draft.as_str()), (1, ""));
        assert!(s.back() && !s.typing, "esc leaves the field first");
        s.agenda(Hand::Type);
        assert_eq!(s.agenda(Hand::Tick(0)), Order::Keep);
        assert!(s.agenda.tasks[0].done && !s.typing, "a press elsewhere takes the keyboard from it");
        assert_eq!(s.agenda(Hand::Remove(0)), Order::Keep);
        assert!(s.agenda.tasks.is_empty());
        s.agenda(Hand::Type);
        s.close_side(Side::Right);
        assert!(!s.typing);
        assert_eq!(s.agenda(Hand::Add), Order::Nothing, "a leaving panel takes nothing");
    }

    #[test]
    fn a_second_press_folds_it_and_a_low_screen_starts_so() {
        let mut s = state();
        assert!(matches!(s.page(), Page::Days(_)));
        s.agenda(Hand::Turn(Tab::Days));
        assert_eq!(s.page(), Page::Folded);
        assert_eq!((s.agenda_key(Key::Page(1)), s.agenda_key(Key::Run)), (Order::Nothing, Order::Nothing), "what is not there takes no keys");
        s.agenda_key(Key::Tab(1));
        assert!(matches!(s.page(), Page::Days(_)), "the keys open it too");
        s.agenda(Hand::Turn(Tab::Timer));
        assert!(matches!(s.page(), Page::Timer { .. }));

        s.agenda_folds = None;
        s.monitor_added("HDMI-9", (1920, 1080));
        s.open_side(Side::Right, "HDMI-9");
        assert_eq!(s.page(), Page::Folded);
        s.agenda(Hand::Turn(Tab::Timer));
        assert!(matches!(s.page(), Page::Timer { .. }), "one press opens it");
        s.close_side(Side::Right);
        s.open_side(Side::Right, "HDMI-9");
        assert!(matches!(s.page(), Page::Timer { .. }), "and that holds");
    }

    #[test]
    fn keys_turn_the_pages_and_do_what_the_page_is_for() {
        let mut s = state();
        let title = |s: &State| match s.page() {
            Page::Days(month) => month.title,
            other => panic!("{other:?}"),
        };
        s.agenda_key(Key::Page(1));
        assert_eq!(title(&s), "january 2027");
        s.agenda_key(Key::Page(-1));
        s.agenda_key(Key::Page(-1));
        assert_eq!(title(&s), "november 2026");
        for up in [-1.0, 0.4, 0.4] {
            s.agenda(Hand::Scroll(up));
        }
        assert_eq!(title(&s), "december 2026", "a part of a notch is kept");
        s.agenda(Hand::Scroll(0.4));
        assert_eq!(title(&s), "november 2026");
        assert_eq!(s.agenda_key(Key::Run), Order::Nothing, "a month does not run");
        s.agenda_key(Key::Tab(-1));
        assert_eq!(s.agenda.tab, Tab::Timer, "round and round");
        assert_eq!(s.agenda_key(Key::Run), Order::Keep);
        assert!(s.agenda.pomodoro.timer.running());
        s.agenda_key(Key::Reset);
        assert!(!s.agenda.pomodoro.timer.running());
        s.agenda_key(Key::Tab(-1));
        assert_eq!(s.agenda_key(Key::New), Order::Type(Field::Task));
        assert_eq!((s.agenda_key(Key::Tab(1)), s.agenda.tab), (Order::Nothing, Tab::ToDo), "the letters are the field's");
        s.back();
        s.open_little(crate::controls::Tile::NightLight);
        assert_eq!((s.agenda_key(Key::Tab(1)), s.agenda.tab), (Order::Nothing, Tab::ToDo), "it lies under the little menu");
    }

    #[test]
    fn the_notes_work_without_a_tab_and_are_not_turned_to() {
        let mut s = state();
        for _ in 0..Tab::ALL.len() {
            s.agenda_key(Key::Tab(1));
            assert!(Tab::ALL.contains(&s.agenda.tab));
        }
        s.agenda(Hand::Turn(Tab::Notes));
        assert_eq!(s.agenda(Hand::Write("buy\n- milk".into())), Order::Keep);
        assert!(matches!(s.page(), Page::Notes { bullets, .. } if bullets == [(1, "milk".to_string())]));
        assert_eq!((s.agenda(Hand::Copy(1)), s.agenda(Hand::Copy(0))), (Order::Copy("milk".into()), Order::Nothing));
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hyprshell-agenda-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_file_keeps_tasks_and_clocks_that_run() {
        let dir = folder("keeps");
        let file = dir.join("agenda.toml");
        assert_eq!(Agenda::load(&file), Agenda::default(), "no file yet");
        let mut a = Agenda::default();
        a.add("a \"quoted\" ünïcode task");
        a.tick(0);
        a.save(&file).unwrap();
        assert_eq!(Agenda::load(&file), a, "a stopped timer");
        a.tab = Tab::Timer;
        a.clock = Clock::Stopwatch;
        a.pomodoro.start(at(0), Rhythm::Usual);
        a.stopwatch.start(at(0));
        a.stopwatch.lap(at(MIN));
        a.save(&file).unwrap();
        let back = Agenda::load(&file);
        assert_eq!(back, a);
        assert_eq!(back.pomodoro.timer.face(at(5 * MIN)), "20:00");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file stays");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_broken_file_is_an_empty_agenda_and_is_kept_aside() {
        let dir = folder("broken");
        let (file, aside) = (dir.join("agenda.toml"), dir.join("agenda.toml.broken"));
        for broken in [&b"[[tasks]\ntext = \"mine\"\n"[..], b"\xff\xfe", b"tasks = 3"] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(Agenda::load(&file), Agenda::default());
            assert_eq!(std::fs::read(&file).unwrap(), broken, "loading changes nothing");
            Agenda::default().save(&file).unwrap();
            assert_eq!(std::fs::read(&aside).unwrap(), broken);
            assert_eq!(Agenda::load(&file), Agenda::default());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_linked_file_stays_a_link_whatever_is_in_it() {
        let dir = folder("link");
        let (link, real) = (dir.join("agenda.toml"), dir.join("real.toml"));
        std::os::unix::fs::symlink("real.toml", &link).unwrap();
        let mut a = Agenda::default();
        a.add("a task");
        for before in [None, Some("tasks = 3"), Some("")] {
            let _ = std::fs::remove_file(&real);
            if let Some(text) = before {
                std::fs::write(&real, text).unwrap();
            }
            a.save(&link).unwrap();
            assert!(link.is_symlink(), "{before:?}");
            assert_eq!(Agenda::load(&real), a);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_from_before_the_rounds_keeps_its_tasks() {
        let dir = folder("before");
        let file = dir.join("agenda.toml");
        let old = "tab = \"calendar\"\n[[tasks]]\ntext = \"a\"\ndone = true\n[timer]\nminutes = 5\nleft_ms = 300000\n[pomodoro]\non_break = false\nround = 2\n[pomodoro.timer]\nminutes = 25\nleft_ms = 1500000\n[stopwatch]\nbefore_ms = 0\nlaps = []\n";
        std::fs::write(&file, old).unwrap();
        let a = Agenda::load(&file);
        assert_eq!((a.tab, a.tasks.len(), a.pomodoro.live()), (Tab::Days, 1, false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_and_senseless_values_are_put_right() {
        let dir = folder("sense");
        let file = dir.join("agenda.toml");
        std::fs::write(&file, "[[tasks]]\ntext = \"a\"\n[pomodoro]\nstep = 11\n[pomodoro.timer]\nminutes = 0\nleft_ms = 99999999999\n").unwrap();
        let a = Agenda::load(&file);
        assert_eq!((a.tasks[0].done, a.pomodoro.timer.minutes(), a.pomodoro.round()), (false, 1, 1));
        assert_eq!(a.pomodoro.timer.face(at(0)), "01:00");
        std::fs::write(&file, "tab = \"notes\"\n").unwrap();
        assert_eq!(Agenda::load(&file).tab, Tab::Days, "it has no tab to leave it by");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
