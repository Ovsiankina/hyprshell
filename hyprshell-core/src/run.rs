//! Run, the launcher: a search field over five workspace previews. While
//! text is typed the previews fold away and the matches take their place.
//!
//! Like a side panel, every moving part is a number, 1 away and 0 home, and
//! opening and closing only retarget. The previews are the one control that
//! plays: their cascade is a function of the time since it started, and it
//! starts again only when they were out of sight.

use crate::apps::{self, App, CLIPS, Clips, EMOJI, Row};
use crate::hypr::{Client, Monitor};
use crate::motion::{EASE, Ease, FAST, OUT, Pace, SHUT, SLOW, Tween, cascade};
use std::collections::BTreeMap;
use std::time::Duration;

// shortcut: the engine and the terminal Quickshell uses, as constants; the
// design's slate.toml has no keys for them. Add `[run]` keys when David
// wants others.
/// The address of a web search, `%s` where the text goes.
pub const SEARCH: &str = "https://duckduckgo.com/?q=%s";
/// What an app that wants a terminal starts in.
pub const TERMINAL: &str = "kitty --";

/// How many workspaces the row shows.
pub const CELLS: usize = 5;

/// How many matches show at once: a sum, five apps, the command, the search.
/// Of a longer list, such as the emoji, this many follow the selected one.
pub const PAGE: usize = 8;
/// How many of them a notch of the wheel moves.
const NOTCH: f32 = 3.0;

/// The previews folding away under the matches.
const FOLD: Ease = Ease(0.4, 0.0, 0.8, 0.6);
/// A cell dropping in, the ring sliding over, an icon popping: all overshoot.
const DROP: Ease = Ease(0.2, 1.3, 0.4, 1.0);
const RING: Ease = Ease(0.3, 1.2, 0.4, 1.0);
const POP: Ease = Ease(0.2, 1.6, 0.4, 1.0);
/// `hs-out-top` and `hs-out-up`: how far up a part leaves, in its own heights.
const OUT_TOP: f32 = 1.8;
const OUT_UP: f32 = 1.01;
/// A part caught on its way out returns in this.
const RETURN_MS: u64 = 110;

/// The first of the workspaces shown: 1 to 5, and beyond 5 the row moves so
/// that the active one stays in it. `count` is how many the bar shows.
pub fn first(active: u32, count: u32) -> u32 {
    let cells = CELLS as u32;
    if active <= cells { 1 } else { (active - 2).min(count.max(active) + 1 - cells) }
}

/// A window in a preview, in parts of its monitor.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Mini {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The first letter of the app, when it has one.
    pub letter: Option<char>,
    /// What to capture it by.
    pub id: String,
    /// Its workspace is on a monitor, so what it shows can change. The others
    /// get no frame callbacks and stand still.
    pub live: bool,
}

impl Mini {
    /// Where it slides in from, in its own sizes: the side it is tiled on,
    /// above or below for a full-width one, below for a whole screen.
    pub fn enters(&self) -> (f32, f32) {
        const FAR: f32 = 1.15;
        let before = |at: f32, long: f32| if at + long / 2.0 < 0.5 { -FAR } else { FAR };
        match (self.w > 0.9, self.h > 0.9) {
            (true, true) => (0.0, FAR),
            (true, false) => (0.0, before(self.y, self.h)),
            (false, _) => (before(self.x, self.w), 0.0),
        }
    }
}

/// One workspace of the row.
#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub number: u32,
    pub windows: Vec<Mini>,
}

/// The `CELLS` workspaces from `first` on, with the windows `j/clients` put
/// on each, where they are on their monitor.
pub fn cells(first: u32, monitors: &[Monitor], clients: &[Client]) -> Vec<Cell> {
    let mini = |c: &Client| {
        let m = monitors.iter().find(|m| m.id == c.monitor).filter(|m| m.width > 0 && m.height > 0 && m.scale > 0.0)?;
        // A monitor's size is in its own pixels; windows are in the layout's.
        let (mut w, mut h) = (m.width as f32 / m.scale as f32, m.height as f32 / m.scale as f32);
        if m.transform % 2 == 1 {
            std::mem::swap(&mut w, &mut h);
        }
        // Cut to the monitor: a floating window may hang over its edge.
        let span = |at: i32, long: i32, origin: i32, whole: f32| {
            let from = ((at - origin) as f32 / whole).clamp(0.0, 1.0);
            let to = ((at - origin + long) as f32 / whole).clamp(0.0, 1.0);
            (from, to - from)
        };
        let (x, w) = span(c.at.0, c.size.0, m.x, w);
        let (y, h) = span(c.at.1, c.size.1, m.y, h);
        let name = if c.class.is_empty() { &c.title } else { &c.class };
        // `org.kde.dolphin` is dolphin.
        let letter = name.rsplit('.').next().and_then(|n| n.chars().find(|c| c.is_alphanumeric())).and_then(|c| c.to_lowercase().next());
        (w > 0.0 && h > 0.0).then(|| Mini {
            x,
            y,
            w,
            h,
            letter,
            id: c.stable_id.clone(),
            live: monitors.iter().any(|m| m.active_workspace.id == c.workspace.id),
        })
    };
    (first..first + CELLS as u32)
        .map(|number| Cell {
            number,
            windows: clients.iter().filter(|c| !c.hidden && c.workspace.id == i64::from(number)).filter_map(mini).collect(),
        })
        .collect()
}

/// What the keyboard or the pointer asks of run.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    /// Up or down a match: -1 or 1.
    Step(isize),
    /// Tab, left or right to the next workspace: -1 or 1.
    Across(isize),
    Enter,
    /// Take the selected match out of the clipboard history.
    Delete,
    /// The wheel: this many notches down, or up when negative.
    Scroll(f32),
    /// The pointer is over workspace or match `n`, whichever shows, at this
    /// place on the surface.
    Hover(usize, (i32, i32)),
    Press(usize),
}

/// What run wants done as it closes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    Launch(App),
    /// A line for `sh -c`.
    Command(String),
    /// An address for the browser.
    Open(String),
    /// The value of a sum or an emoji, for the clipboard.
    Copy(String),
    /// This entry of the clipboard history goes back on the clipboard.
    Clip(u64),
    /// This one is deleted. The one that does not close run.
    Forget(u64),
    Workspace(u32),
}

/// Run on one monitor. It exists while it is open and for as long as it
/// takes to leave.
#[derive(Clone, PartialEq, Debug)]
pub struct Run {
    pub output: String,
    pub open: bool,
    gone_at: Duration,
    pace: Pace,
    pub text: String,
    /// The matches show in place of the workspaces.
    pub listing: bool,
    pub rows: Vec<Row>,
    /// Among all the rows, as is the first of those that show.
    pub selected: usize,
    pub top_row: usize,
    /// The clipboard history, read once per opening and only when asked for.
    clips: Option<Clips>,
    asked: bool,
    /// What the wheel turned that is not a whole match yet.
    wheel: f32,
    /// Where the pointer was last seen on the surface.
    pointer: Option<(i32, i32)>,
    /// The number of the first workspace shown, and of the active one.
    pub first: u32,
    pub active: u32,
    /// Which of the cells the ring is on.
    pub chosen: usize,
    pub cells: Vec<Cell>,
    /// How many pictures came of each window, by its `id`.
    pub pictures: BTreeMap<String, u32>,
    /// The search bar, falling from above the screen.
    pub top: Tween,
    /// Its two swirl windows, opening downward.
    pub swirl: Tween,
    /// The field, dropping and fading in.
    pub field: Tween,
    /// What hangs under the bar, leaving upward when run closes.
    pub body: Tween,
    /// The previews, folding away upward under the matches.
    pub fold: Tween,
    /// Where the ring is, in cells.
    pub ring: Tween,
    /// When the previews and the matches last started to cascade.
    played_at: Duration,
    listed_at: Duration,
}

/// `by` places from `at` among `n`, around the ends.
fn around(at: usize, by: isize, n: usize) -> usize {
    (at as isize + by).rem_euclid(n as isize) as usize
}

/// A part of a cascade that started at `at`: 1 before its turn, 0 home.
fn part(at: Duration, delay_ms: u64, ms: u64, ease: Ease, now: Duration) -> f32 {
    let mut t = Tween::still(1.0);
    t.retarget(0.0, at, delay_ms, ms, ease);
    t.value(now)
}

impl Run {
    /// Run opening on a monitor: the previews play, the field holds the
    /// last search. `cells` gives the row that starts at a workspace.
    pub fn opening(output: &str, last: &str, active: u32, count: u32, cells: impl Fn(u32) -> Vec<Cell>, now: Duration, pace: Pace) -> Run {
        let away = Tween::still(1.0);
        let home = Tween::still(0.0);
        let first = first(active, count);
        let chosen = (active.saturating_sub(first) as usize).min(CELLS - 1);
        let mut run = Run {
            output: output.to_string(),
            open: false,
            gone_at: now,
            pace,
            text: last.to_string(),
            listing: false,
            rows: Vec::new(),
            selected: 0,
            top_row: 0,
            clips: None,
            asked: false,
            wheel: 0.0,
            pointer: None,
            first,
            active,
            chosen,
            cells: cells(first),
            pictures: BTreeMap::new(),
            top: away,
            swirl: away,
            field: away,
            body: home,
            fold: home,
            ring: Tween::still(chosen as f32),
            played_at: now,
            listed_at: now,
        };
        run.open(now);
        run
    }

    /// Open, from wherever the parts are.
    pub fn open(&mut self, now: Duration) {
        self.open = true;
        let p = self.pace;
        self.top.retarget(0.0, now, 0, p.control(90), FAST);
        self.swirl.retarget(0.0, now, p.decor(140), p.decor(560), SLOW);
        self.field.retarget(0.0, now, 0, p.control(90), FAST);
        self.body.retarget(0.0, now, 0, p.control(RETURN_MS), FAST);
    }

    /// Close, from wherever the parts are.
    pub fn close(&mut self, now: Duration) {
        self.open = false;
        let p = self.pace;
        self.gone_at = now + Duration::from_millis(p.control(100).max(p.decor(460)));
        self.top.retarget(OUT_UP, now, p.decor(160), p.decor(300), SHUT);
        self.swirl.retarget(1.0, now, 0, p.decor(260), SHUT);
        self.field.retarget(1.0, now, 0, p.control(70), EASE);
        self.body.retarget(OUT_TOP, now, 0, p.control(100), OUT);
    }

    /// Gone: closed, and every part has left.
    pub fn gone(&self, now: Duration) -> bool {
        !self.open && now >= self.gone_at
    }

    /// Something is still on its way.
    pub fn running(&self, now: Duration) -> bool {
        let until = |at: Duration, ms: u64| now < at + Duration::from_millis(self.pace.control(ms));
        // The last letter pops 400 ms in, 60 per cell and 70 per window later.
        let windows = self.cells.iter().map(|c| c.windows.len()).max().unwrap_or(0).saturating_sub(1) as u64;
        (!self.open && !self.gone(now))
            || [self.top, self.swirl, self.field, self.body, self.fold, self.ring].iter().any(|t| t.running(now))
            || (self.previews(now) && until(self.played_at, 1000.max(940 + 70 * windows)))
            || (self.listing && until(self.listed_at, 270))
    }

    /// The field's text changed.
    pub fn input(&mut self, text: &str, apps: &[App], now: Duration) {
        self.text = text.to_string();
        self.search(apps, now);
    }

    /// Open on one place to look in, with nothing asked for yet: the previews
    /// do not show, the list comes down with the bar.
    pub fn begin(&mut self, place: char, apps: &[App], now: Duration) {
        if self.played_at == now {
            self.fold = Tween::still(OUT_TOP);
            self.body = Tween::still(OUT_TOP);
            self.body.retarget(0.0, now, 0, self.pace.control(RETURN_MS), FAST);
        }
        self.input(&place.to_string(), apps, now);
    }

    /// Look for what is typed in this place, instead of where it was looked
    /// for.
    pub fn look_in(&mut self, place: char, apps: &[App], now: Duration) {
        let text = self.text.trim_start_matches(['>', '=', '$', '?', EMOJI, CLIPS]);
        self.input(&format!("{place}{text}"), apps, now);
    }

    pub fn looks_in(&self, place: char) -> bool {
        self.text.trim_start().starts_with(place)
    }

    /// Whether to read the clipboard history now. Says so once per opening.
    pub fn wants_clips(&mut self) -> bool {
        self.open && self.looks_in(CLIPS) && !std::mem::replace(&mut self.asked, true)
    }

    pub fn clips_came(&mut self, clips: Clips, apps: &[App], now: Duration) {
        self.clips = Some(clips);
        if self.listing && self.looks_in(CLIPS) {
            self.search(apps, now);
        }
    }

    /// The matches in sight.
    pub fn page(&self) -> &[Row] {
        &self.rows[self.top_row..(self.top_row + PAGE).min(self.rows.len())]
    }

    /// Select a match, and move the page as little as it takes to show it.
    fn select(&mut self, row: usize) {
        self.selected = row;
        self.top_row = self.top_row.clamp((row + 1).saturating_sub(PAGE), row);
    }

    fn scroll(&mut self, by: isize) {
        let last = self.rows.len().saturating_sub(PAGE);
        self.top_row = self.top_row.saturating_add_signed(by).min(last);
        self.selected = self.selected.clamp(self.top_row, self.top_row + self.page().len().saturating_sub(1));
    }

    /// The selected entry of the history leaves the list, and its neighbour
    /// is selected.
    fn forget(&mut self) -> Option<Action> {
        let Some(Row::Clip(clip)) = self.rows.get(self.selected) else { return None };
        let id = clip.id;
        if let Some(Ok(clips)) = &mut self.clips {
            clips.retain(|c| c.id != id);
        }
        self.rows.remove(self.selected);
        if self.rows.is_empty() {
            // Only the history has such rows, so no apps are needed.
            self.rows = apps::only(&self.text, &[], self.clips.as_ref(), SEARCH).unwrap_or_default();
        }
        self.scroll(0);
        self.select(self.selected);
        Some(Action::Forget(id))
    }

    /// List what the text matches, or go back to the previews for none.
    fn search(&mut self, apps: &[App], now: Duration) {
        let was = self.listing;
        let only = apps::only(&self.text, apps, self.clips.as_ref(), SEARCH);
        // The history may still be on its way: the list waits for it.
        self.listing = only.is_some();
        self.rows = only.unwrap_or_else(|| apps::results(&self.text, apps, SEARCH));
        self.listing |= !self.rows.is_empty();
        (self.selected, self.top_row) = (0, 0);
        let p = self.pace;
        if self.listing && !was {
            self.listed_at = now;
            self.fold.retarget(OUT_TOP, now, 0, p.control(170), FOLD);
        } else if was && !self.listing {
            if self.fold.running(now) {
                // Caught on their way out, the previews turn around as they are.
                self.fold.retarget(0.0, now, 0, p.control(RETURN_MS), FAST);
            } else {
                self.fold = Tween::still(0.0);
                self.played_at = now;
            }
        }
    }

    /// A key or the pointer. An action means: do it, and close.
    pub fn act(&mut self, what: Do, apps: &[App], now: Duration) -> Option<Action> {
        if let Do::Hover(_, at) = what
            && !self.pointed(at)
        {
            return None;
        }
        if self.listing {
            let n = self.rows.len();
            match what {
                Do::Step(by) if n > 0 => self.select(around(self.selected, by, n)),
                Do::Hover(i, _) if i < self.page().len() => self.selected = self.top_row + i,
                Do::Scroll(by) => {
                    self.wheel += by * NOTCH;
                    let rows = self.wheel.trunc();
                    self.wheel -= rows;
                    self.scroll(rows as isize);
                }
                Do::Delete => return self.forget(),
                Do::Enter => return self.chosen_row(self.selected),
                Do::Press(i) => return self.chosen_row(self.top_row + i),
                _ => {}
            }
            return None;
        }
        // shortcut: left and right always choose a workspace here; the
        // prototype leaves them to the field unless its whole text is
        // selected, which is how the last search stands in it.
        match what {
            Do::Across(by) => self.choose(around(self.chosen, by, CELLS), now),
            Do::Hover(i, _) if i < CELLS => self.choose(i, now),
            Do::Press(i) if i < CELLS => return Some(Action::Workspace(self.first + i as u32)),
            Do::Enter => {
                let number = self.first + self.chosen as u32;
                if number != self.active {
                    return Some(Action::Workspace(number));
                }
                // On the workspace we are on, enter opens the last search.
                self.search(apps, now);
                return self.chosen_row(0);
            }
            Do::Step(1) => self.search(apps, now),
            _ => {}
        }
        None
    }

    /// The pointer has moved. iced reports it also when a match or a workspace
    /// comes to lie under it, and where it rests means nothing.
    fn pointed(&mut self, at: (i32, i32)) -> bool {
        // One pixel is how far two sums of the same place can round apart.
        if self.pointer.is_some_and(|was| was.0.abs_diff(at.0) <= 1 && was.1.abs_diff(at.1) <= 1) {
            return false;
        }
        self.pointer.replace(at).is_some()
    }

    fn choose(&mut self, cell: usize, now: Duration) {
        if cell != self.chosen {
            self.chosen = cell;
            self.ring.retarget(cell as f32, now, 0, self.pace.control(240), RING);
        }
    }

    fn chosen_row(&self, i: usize) -> Option<Action> {
        Some(match self.rows.get(i)? {
            Row::Sum(value) => Action::Copy(value.clone()),
            Row::App(found) => Action::Launch(found.app.clone()),
            Row::Command(text) => Action::Command(text.clone()),
            Row::Search { url, .. } => Action::Open(url.clone()),
            Row::Emoji { emoji, .. } => Action::Copy(emoji.text.to_string()),
            Row::Clip(clip) => Action::Clip(clip.id),
            Row::Nothing { .. } => return None,
        })
    }

    /// The previews are in sight, at least in part.
    pub fn previews(&self, now: Duration) -> bool {
        !self.listing || self.fold.value(now) < OUT_TOP
    }

    fn played(&self, delay_ms: u64, ms: u64, ease: Ease, now: Duration) -> f32 {
        part(self.played_at, self.pace.control(delay_ms), self.pace.control(ms), ease, now)
    }

    /// How far above its place the row of previews is, in its own heights.
    pub fn row_away(&self, now: Duration) -> f32 {
        self.played(0, 180, FAST, now) + self.fold.value(now) + self.body.value(now)
    }

    /// Cell `i`: how far it still has to drop, 1 to 0 and a little beyond.
    pub fn cell_drop(&self, i: usize, now: Duration) -> f32 {
        self.played(60 * i as u64, 420, DROP, now)
    }

    /// Window `j` of cell `i`: how far it still is from its place.
    pub fn mini_slide(&self, i: usize, j: usize, now: Duration) -> f32 {
        self.played(160 + 60 * i as u64 + 70 * j as u64, 440, SLOW, now)
    }

    /// Its letter: how much is still missing from its full size.
    pub fn tile_pop(&self, i: usize, j: usize, now: Duration) -> f32 {
        self.played(400 + 60 * i as u64 + 70 * j as u64, 300, POP, now)
    }

    /// The number of an empty cell `i`: how much is still hidden, in steps.
    pub fn wipe(&self, i: usize, now: Duration) -> f32 {
        const STEPS: f32 = 7.0;
        let hidden = self.played(260 + 60 * i as u64, 500, crate::motion::LINEAR, now);
        1.0 - ((1.0 - hidden) * STEPS).floor() / STEPS
    }

    /// How faint the ring still is.
    pub fn ring_faint(&self, now: Duration) -> f32 {
        self.played(500, 200, EASE, now)
    }

    /// Match `i` of those in sight: how far it still has to drop. Only the first list cascades.
    pub fn row_drop(&self, i: usize, now: Duration) -> f32 {
        part(self.listed_at, self.pace.control(cascade(i, self.page().len())), self.pace.control(90), FAST, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::WorkspaceRef;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn apps() -> Vec<App> {
        ["kitty", "zen browser", "kiwix"]
            .iter()
            .map(|name| App { id: format!("{name}.desktop"), name: name.to_string(), exec: name.to_string(), ..Default::default() })
            .collect()
    }

    fn run(last: &str, active: u32) -> Run {
        Run::opening("DP-3", last, active, 8, |first| cells(first, &[], &[]), ms(0), Pace::DESIGN)
    }

    /// The pointer comes to a match or a workspace.
    fn point(r: &mut Run, i: usize) {
        for x in [10, 20] {
            r.act(Do::Hover(i, (x, 50 * i as i32)), &apps(), ms(1300));
        }
    }

    #[test]
    fn a_pointer_at_rest_chooses_nothing() {
        // The third workspace drops in under it.
        let mut r = run("zen", 1);
        for _ in 0..3 {
            r.act(Do::Hover(2, (500, 90)), &apps(), ms(100));
        }
        assert_eq!(r.chosen, 0);
        assert_eq!(r.act(Do::Enter, &apps(), ms(200)), Some(Action::Launch(apps()[1].clone())));

        // So do the matches; and the arrows leave the row it rests on.
        r.input("ki", &apps(), ms(1000));
        r.act(Do::Hover(1, (500, 90)), &apps(), ms(1010));
        // Added up along another way, the same place can round to the next pixel.
        r.act(Do::Hover(2, (500, 91)), &apps(), ms(1020));
        assert_eq!(r.selected, 0);
        r.act(Do::Step(1), &apps(), ms(1100));
        r.act(Do::Hover(0, (500, 90)), &apps(), ms(1110));
        assert_eq!(r.selected, 1);

        // One that moves, however slowly, chooses.
        for y in 91..=93 {
            r.act(Do::Hover(2, (500, y)), &apps(), ms(1200));
        }
        assert_eq!(r.selected, 2);
    }

    #[test]
    fn the_row_moves_so_that_the_active_workspace_stays_in_it() {
        assert_eq!([1, 3, 5].map(|a| first(a, 8)), [1, 1, 1]);
        assert_eq!([6, 7, 8].map(|a| first(a, 8)), [4, 4, 4]);
        assert_eq!(first(6, 10), 4);
        assert_eq!(first(9, 10), 6);
        // A workspace beyond the bar's count is still shown.
        assert_eq!(first(12, 8), 8);
        assert_eq!(first(0, 8), 1);
    }

    fn monitor(id: i64, x: i32, width: u32, height: u32, scale: f64, transform: i32) -> Monitor {
        Monitor { id, x, width, height, scale, transform, ..Default::default() }
    }

    fn client(class: &str, workspace: i64, monitor: i64, at: (i32, i32), size: (i32, i32)) -> Client {
        Client { class: class.into(), workspace: WorkspaceRef { id: workspace, ..Default::default() }, monitor, at, size, ..Default::default() }
    }

    #[test]
    fn windows_sit_where_they_are_on_their_own_monitor() {
        let monitors = [monitor(0, 0, 2560, 1440, 1.0, 0), monitor(1, 2560, 3840, 2160, 2.0, 0)];
        let clients = [
            client("kitty", 1, 0, (0, 0), (1280, 1440)),
            client("org.kde.dolphin", 1, 0, (1280, 720), (1280, 720)),
            // On the second monitor, which is 1920 x 1080 in the layout.
            client("Code", 3, 1, (2560 + 960, 0), (960, 1080)),
            client("hidden", 3, 1, (2560, 0), (960, 1080)),
            client("far", 9, 0, (0, 0), (10, 10)),
        ];
        let mut clients = clients.to_vec();
        clients[3].hidden = true;
        let cells = cells(1, &monitors, &clients);
        assert_eq!(cells.iter().map(|c| c.number).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
        assert_eq!(
            cells[0].windows,
            [
                Mini { x: 0.0, y: 0.0, w: 0.5, h: 1.0, letter: Some('k'), ..Default::default() },
                Mini { x: 0.5, y: 0.5, w: 0.5, h: 0.5, letter: Some('d'), ..Default::default() },
            ]
        );
        assert!(cells[1].windows.is_empty());
        assert_eq!(cells[2].windows, [Mini { x: 0.5, y: 0.0, w: 0.5, h: 1.0, letter: Some('c'), ..Default::default() }]);
    }

    #[test]
    fn only_a_window_on_a_workspace_in_sight_is_live() {
        let mut left = monitor(0, 0, 1000, 1000, 1.0, 0);
        left.active_workspace.id = 2;
        let mut right = monitor(1, 1000, 1000, 1000, 1.0, 0);
        right.active_workspace.id = 3;
        let mut clients = [1, 2, 3].map(|n| client("a", n, i64::from(n == 3), (n as i32 / 3 * 1000, 0), (500, 500)));
        clients[0].stable_id = "18000002".into();
        let cells = cells(1, &[left, right], &clients);
        assert_eq!(cells[0].windows[0].id, "18000002");
        assert_eq!([0, 1, 2].map(|i| cells[i].windows[0].live), [false, true, true]);
    }

    #[test]
    fn a_window_is_cut_to_its_monitor_and_a_turned_monitor_is_tall() {
        let turned = [monitor(0, 0, 1920, 1080, 1.0, 1)];
        let half = cells(1, &turned, &[client("a", 1, 0, (0, 960), (1080, 960))]);
        assert_eq!(half[0].windows, [Mini { x: 0.0, y: 0.5, w: 1.0, h: 0.5, letter: Some('a'), ..Default::default() }]);
        let off = cells(1, &[monitor(0, 0, 1000, 1000, 1.0, 0)], &[client("", 1, 0, (-500, 500), (1000, 1000))]);
        assert_eq!(off[0].windows, [Mini { x: 0.0, y: 0.5, w: 0.5, h: 0.5, letter: None, ..Default::default() }]);
        // No monitor to measure against: no picture rather than a wrong one.
        assert!(cells(1, &[], &[client("a", 1, 7, (0, 0), (10, 10))])[0].windows.is_empty());
    }

    #[test]
    fn a_window_enters_from_the_side_it_is_tiled_on() {
        let mini = |x, y, w, h| Mini { x, y, w, h, ..Default::default() };
        assert_eq!(mini(0.0, 0.0, 0.5, 1.0).enters(), (-1.15, 0.0));
        assert_eq!(mini(0.5, 0.0, 0.5, 0.5).enters(), (1.15, 0.0));
        assert_eq!(mini(0.0, 0.0, 1.0, 0.5).enters(), (0.0, -1.15));
        assert_eq!(mini(0.0, 0.5, 1.0, 0.5).enters(), (0.0, 1.15));
        assert_eq!(mini(0.0, 0.0, 1.0, 1.0).enters(), (0.0, 1.15));
    }

    #[test]
    fn it_opens_on_the_previews_with_the_last_search_in_the_field() {
        let r = run("ki", 7);
        assert_eq!((r.text.as_str(), r.listing, r.first, r.chosen), ("ki", false, 4, 3));
        assert!(r.open && r.previews(ms(0)) && r.running(ms(0)));
        assert_eq!((r.top.value(ms(0)), r.swirl.value(ms(0)), r.field.value(ms(0)), r.row_away(ms(0))), (1.0, 1.0, 1.0, 1.0));
        // The field and the bar are controls: home in 90 ms. The swirl takes its time.
        assert_eq!((r.top.value(ms(90)), r.field.value(ms(90))), (0.0, 0.0));
        assert_eq!(r.swirl.value(ms(140)), 1.0);
        assert_eq!(r.swirl.value(ms(700)), 0.0);
        // The row falls in 180 ms; the last cell starts 240 ms in and overshoots.
        assert_eq!(r.row_away(ms(180)), 0.0);
        assert_eq!((r.cell_drop(0, ms(0)), r.cell_drop(4, ms(240)), r.cell_drop(4, ms(660))), (1.0, 1.0, 0.0));
        assert!(r.cell_drop(0, ms(300)) < 0.0);
        assert_eq!((r.ring_faint(ms(500)), r.ring_faint(ms(700))), (1.0, 0.0));
        assert_eq!((r.wipe(1, ms(320)), r.wipe(1, ms(820))), (1.0, 0.0));
    }

    #[test]
    fn a_window_slides_in_and_then_its_letter_pops() {
        let monitors = [monitor(0, 0, 1000, 1000, 1.0, 0)];
        let clients = [client("a", 2, 0, (0, 0), (500, 1000)), client("b", 2, 0, (500, 0), (500, 1000))];
        let r = Run::opening("DP-3", "", 1, 8, |first| cells(first, &monitors, &clients), ms(0), Pace::DESIGN);
        // Cell 1, window 1: 160 + 60 + 70 ms, then 440 ms on its way.
        assert_eq!((r.mini_slide(1, 1, ms(290)), r.mini_slide(1, 1, ms(730))), (1.0, 0.0));
        assert_eq!((r.tile_pop(1, 1, ms(530)), r.tile_pop(1, 1, ms(830))), (1.0, 0.0));
        assert!(r.running(ms(800)));
        assert!(!r.running(ms(1200)), "a row that stands asks for no frames");
    }

    #[test]
    fn typing_lists_the_matches_and_folds_the_previews_away() {
        let mut r = run("", 1);
        r.input("ki", &apps(), ms(1000));
        assert!(r.listing);
        assert_eq!(r.rows.len(), 4, "two apps, the command, the search");
        assert_eq!(r.selected, 0);
        assert!(r.previews(ms(1000)), "the previews are still leaving");
        assert_eq!(r.row_away(ms(1000)), 0.0);
        assert!(!r.previews(ms(1170)));
        // Only the first list cascades: its second row waits its turn.
        assert_eq!((r.row_drop(0, ms(1000)), r.row_drop(1, ms(1000))), (1.0, 1.0));
        assert_eq!(r.row_drop(3, ms(1200)), 0.0);
        r.input("kit", &apps(), ms(1010));
        assert_eq!(r.rows.len(), 3);
        assert!(r.row_drop(0, ms(1010)) < 1.0, "the list follows the typing where it is");
    }

    #[test]
    fn clearing_the_field_plays_the_previews_again_or_turns_them_around() {
        let mut r = run("", 1);
        r.input("k", &apps(), ms(1000));
        // Caught halfway out, the row turns around from where it is.
        let before = r.row_away(ms(1080));
        assert!(before > 0.0 && before < OUT_TOP);
        r.input("", &apps(), ms(1080));
        assert!(!r.listing && r.rows.is_empty());
        assert_eq!(r.row_away(ms(1080)), before);
        assert_eq!(r.cell_drop(4, ms(1080)), 0.0, "and its cells stay put");
        assert_eq!(r.row_away(ms(1300)), 0.0);
        // Out of sight, it plays again from the start.
        r.input("k", &apps(), ms(2000));
        r.input(" ", &apps(), ms(3000));
        assert_eq!((r.row_away(ms(3000)), r.cell_drop(0, ms(3000))), (1.0, 1.0));
        assert!(r.previews(ms(3000)));
    }

    #[test]
    fn keys_move_through_the_matches_and_enter_opens_the_selected_one() {
        let mut r = run("", 1);
        r.input("ki", &apps(), ms(0));
        let names = |r: &Run| match &r.rows[r.selected] {
            Row::App(m) => m.app.name.clone(),
            other => format!("{other:?}"),
        };
        assert_eq!(names(&r), "kitty");
        assert_eq!(r.act(Do::Step(1), &apps(), ms(0)), None);
        assert_eq!(names(&r), "kiwix");
        r.act(Do::Step(-1), &apps(), ms(0));
        r.act(Do::Step(-1), &apps(), ms(0));
        assert_eq!(r.rows[r.selected], Row::Search { text: "ki".into(), url: "https://duckduckgo.com/?q=ki".into() });
        assert_eq!(r.act(Do::Enter, &apps(), ms(0)), Some(Action::Open("https://duckduckgo.com/?q=ki".into())));
        point(&mut r, 2);
        assert_eq!(r.act(Do::Enter, &apps(), ms(0)), Some(Action::Command("ki".into())));
        assert_eq!(r.act(Do::Press(0), &apps(), ms(0)), Some(Action::Launch(apps()[0].clone())));
        assert_eq!(r.act(Do::Press(9), &apps(), ms(0)), None);
        // Left and right belong to the field while it holds a search.
        assert_eq!((r.act(Do::Across(-1), &apps(), ms(0)), r.chosen), (None, 0));
    }

    #[test]
    fn a_sum_comes_first_and_enter_copies_its_value() {
        let mut r = run("", 1);
        r.input("12*(3+4.5)", &apps(), ms(0));
        assert_eq!(r.rows[0], Row::Sum("90".into()));
        assert_eq!(r.act(Do::Enter, &apps(), ms(0)), Some(Action::Copy("90".into())));
    }

    fn clips(n: u64) -> Clips {
        Ok((1..=n).rev().map(|id| apps::Clip { id, text: format!("entry {id}"), image: false, hidden: false }).collect())
    }

    /// The numbers of the entries in sight, and which of them is selected.
    fn sight(r: &Run) -> (Vec<u64>, usize) {
        let ids = r.page().iter().filter_map(|row| if let Row::Clip(c) = row { Some(c.id) } else { None }).collect();
        (ids, r.selected - r.top_row)
    }

    #[test]
    fn the_history_is_asked_for_once_and_listed_when_it_comes() {
        let mut r = run("", 1);
        r.input("vim", &apps(), ms(0));
        assert!(!r.wants_clips());
        r.input(";", &apps(), ms(0));
        assert!(r.wants_clips() && !r.wants_clips());
        assert!(r.listing && r.page().is_empty());
        for key in [Do::Step(1), Do::Step(-1), Do::Enter, Do::Delete, Do::Scroll(1.0), Do::Press(0)] {
            assert_eq!(r.act(key, &apps(), ms(0)), None, "nothing is there yet");
        }
        r.clips_came(clips(3), &apps(), ms(5));
        assert_eq!(sight(&r), (vec![3, 2, 1], 0));
        assert_eq!(r.act(Do::Press(1), &apps(), ms(9)), Some(Action::Clip(2)));
        // It comes too late to matter to what is typed now.
        r.input("kit", &apps(), ms(10));
        r.clips_came(clips(3), &apps(), ms(11));
        assert!(matches!(r.rows[0], Row::App(_)));
        assert!(!r.wants_clips());
    }

    #[test]
    fn a_long_list_follows_the_selected_match() {
        let mut r = run("", 1);
        r.input(";", &apps(), ms(0));
        r.clips_came(clips(20), &apps(), ms(0));
        assert_eq!(sight(&r), ((13..=20).rev().collect(), 0));
        r.act(Do::Step(-1), &apps(), ms(0));
        assert_eq!(sight(&r), ((1..=8).rev().collect(), 7), "around the end");
        r.act(Do::Step(-1), &apps(), ms(0));
        assert_eq!(sight(&r), ((1..=8).rev().collect(), 6), "and the page stays");
        r.act(Do::Step(1), &apps(), ms(0));
        r.act(Do::Step(1), &apps(), ms(0));
        assert_eq!(sight(&r), ((13..=20).rev().collect(), 0));
        // The wheel moves the page; what is selected stays in sight.
        r.act(Do::Scroll(0.5), &apps(), ms(0));
        r.act(Do::Scroll(0.5), &apps(), ms(0));
        assert_eq!(sight(&r), ((10..=17).rev().collect(), 0));
        assert_eq!(r.act(Do::Press(2), &apps(), ms(0)), Some(Action::Clip(15)));
        point(&mut r, 7);
        assert_eq!(sight(&r).1, 7);
        r.act(Do::Scroll(-99.0), &apps(), ms(0));
        assert_eq!(sight(&r), ((13..=20).rev().collect(), 7));
        r.act(Do::Scroll(99.0), &apps(), ms(0));
        assert_eq!(sight(&r), ((1..=8).rev().collect(), 0));
        // Typing starts from the first again.
        r.input(";entry 1", &apps(), ms(0));
        assert_eq!((r.top_row, r.selected, r.rows.len()), (0, 0, 11));
    }

    #[test]
    fn a_deleted_entry_leaves_the_list_and_its_neighbour_is_selected() {
        let mut r = run("", 1);
        r.input("ki", &apps(), ms(0));
        assert_eq!(r.act(Do::Delete, &apps(), ms(0)), None, "an app is not deleted");
        r.input(";", &apps(), ms(0));
        r.clips_came(clips(9), &apps(), ms(0));
        r.act(Do::Step(-1), &apps(), ms(0));
        assert_eq!(r.act(Do::Delete, &apps(), ms(0)), Some(Action::Forget(1)));
        assert_eq!(sight(&r), ((2..=9).rev().collect(), 7));
        r.act(Do::Step(1), &apps(), ms(0));
        assert_eq!(r.act(Do::Delete, &apps(), ms(0)), Some(Action::Forget(9)));
        assert_eq!(sight(&r), ((2..=8).rev().collect(), 0));
        // It does not come back with another search.
        r.input(";entry 9", &apps(), ms(0));
        assert_eq!(r.rows, [Row::Nothing { place: "clipboard", why: "nothing found".into() }]);
        r.input(";entry 2", &apps(), ms(0));
        assert_eq!(r.act(Do::Delete, &apps(), ms(0)), Some(Action::Forget(2)));
        assert!(matches!(r.rows[..], [Row::Nothing { .. }]));
        assert_eq!(r.act(Do::Delete, &apps(), ms(0)), None);
    }

    #[test]
    fn it_opens_on_the_emoji_without_the_previews() {
        let mut r = run("kit", 1);
        r.begin(EMOJI, &apps(), ms(0));
        assert_eq!((r.text.as_str(), r.listing, r.page().len()), (":", true, PAGE));
        assert!(!r.previews(ms(0)));
        assert_eq!((r.body.value(ms(0)), r.body.value(ms(110))), (OUT_TOP, 0.0));
        assert_eq!(r.act(Do::Enter, &apps(), ms(0)), Some(Action::Copy("😀".into())));
        // What is typed stays when the place changes.
        r.input(":fire", &apps(), ms(200));
        r.look_in(CLIPS, &apps(), ms(200));
        assert_eq!((r.text.as_str(), r.looks_in(CLIPS), r.looks_in(EMOJI)), (";fire", true, false));
        // Without the character it is run again, previews and all.
        r.input("", &apps(), ms(900));
        assert!(!r.listing && r.previews(ms(900)));
        assert_eq!(r.row_away(ms(900)), 1.0);
    }

    #[test]
    fn keys_choose_a_workspace_and_enter_goes_there() {
        let mut r = run("", 2);
        assert_eq!(r.chosen, 1);
        assert_eq!(r.act(Do::Enter, &apps(), ms(0)), None, "already there, nothing typed");
        r.act(Do::Across(1), &apps(), ms(1000));
        assert_eq!(r.chosen, 2);
        // The ring slides over; it does not jump.
        assert_eq!(r.ring.value(ms(1000)), 1.0);
        assert_eq!(r.ring.value(ms(1240)), 2.0);
        assert_eq!(r.act(Do::Enter, &apps(), ms(1300)), Some(Action::Workspace(3)));
        for key in [Do::Across(1), Do::Across(1), Do::Across(1)] {
            r.act(key, &apps(), ms(1300));
        }
        assert_eq!(r.chosen, 0, "it wraps");
        r.act(Do::Across(-1), &apps(), ms(1300));
        r.act(Do::Across(-1), &apps(), ms(1300));
        assert_eq!(r.chosen, 3);
        point(&mut r, 1);
        assert_eq!(r.chosen, 1);
        assert_eq!(r.act(Do::Press(4), &apps(), ms(1300)), Some(Action::Workspace(5)));
    }

    #[test]
    fn enter_on_the_last_search_opens_its_first_match_and_down_lists_it() {
        let mut r = run("zen", 1);
        assert!(!r.listing);
        assert_eq!(r.act(Do::Enter, &apps(), ms(0)), Some(Action::Launch(apps()[1].clone())));
        let mut r = run("zen", 1);
        assert_eq!(r.act(Do::Step(1), &apps(), ms(0)), None);
        assert!(r.listing);
        assert_eq!(r.selected, 0);
    }

    fn parts(r: &Run, now: Duration) -> Vec<f32> {
        [r.top, r.swirl, r.field, r.body, r.fold, r.ring].iter().map(|t| t.value(now)).collect()
    }

    #[test]
    fn closing_and_reopening_turn_around_from_what_is_on_screen() {
        let mut r = run("", 1);
        for cut in [0, 40, 200, 2000] {
            let before = parts(&r, ms(cut));
            r.close(ms(cut));
            assert_eq!(before, parts(&r, ms(cut)), "closing after {cut} ms");
            assert!(!r.open && !r.gone(ms(cut + 100)) && r.running(ms(cut + 100)));
            let before = parts(&r, ms(cut + 100));
            r.open(ms(cut + 100));
            assert_eq!(before, parts(&r, ms(cut + 100)), "reopening 100 ms later");
            assert!(r.open);
        }
        r.close(ms(5000));
        // Controls leave in 100 ms; the bar goes last, 160 + 300 ms.
        assert_eq!((r.body.value(ms(5100)), r.field.value(ms(5070))), (OUT_TOP, 1.0));
        assert!(!r.gone(ms(5459)));
        assert!(r.gone(ms(5460)) && !r.running(ms(5460)));
        assert_eq!(r.top.value(ms(5460)), OUT_UP);
    }

    #[test]
    fn the_pace_stretches_controls_and_decoration_apart() {
        let slow = Pace { controls: 6.0, decor: 6.0 };
        let r = Run::opening("DP-3", "", 1, 8, |first| cells(first, &[], &[]), ms(0), slow);
        assert!(r.top.value(ms(500)) > 0.0);
        assert_eq!(r.top.value(ms(540)), 0.0);
        assert_eq!(r.swirl.value(ms(840)), 1.0);
        let still = Run::opening("DP-3", "", 1, 8, |first| cells(first, &[], &[]), ms(0), Pace { controls: 0.0, decor: 0.0 });
        assert!(parts(&still, ms(0)).iter().take(5).all(|v| *v == 0.0), "no motion: everything is home at once");
        assert!(!still.running(ms(0)));
    }
}
