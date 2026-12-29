//! The system overlay: the screen dims, tabs hang from the top, and tools float
//! under them as cards. Which cards there are and where, what a key or the
//! pointer does, and where each moving part is right now.
//!
//! As in the side panels, every part is a number from 1 (away) to 0 (home),
//! and durations, delays and easings are `motion.json`'s.
//!
//! The menu exists while it is open, while it leaves, and for as long as a
//! tool is pinned. [`Kept`] is what outlives it.

mod kept;
mod log;
mod panel;

pub use kept::{Kept, Shape, path};
pub use log::{COLUMNS, LINES, Log, LogView};
pub use panel::{BarRow, CPU_DOTS, DOWN_DOTS, DetailView, Dots, GPU_DOTS, MEMORY_DOTS, Panel, ROWS, RowView, SystemView, ThreadView, UP_DOTS};

use crate::control::{Audio, Channel, Node};
use crate::motion::{EASE, FAST, OUT, Pace, SHUT, SLOW, Tween, cascade};
use crate::snip::Kind;
use crate::system::{Column, End, Order};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    Crosshair,
    Recorder,
    Mixer,
    System,
    /// The keys of the shell, see [`crate::keys::tagged`].
    Keys,
    /// What happens on the desktop, see [`crate::feed::History`].
    Log,
    /// The heartbeats of the bar, larger.
    Vitals,
}

impl Tool {
    pub const ALL: [Tool; 7] = [Tool::Crosshair, Tool::Recorder, Tool::Mixer, Tool::System, Tool::Keys, Tool::Log, Tool::Vitals];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Crosshair => "crosshair",
            Tool::Recorder => "recorder",
            Tool::Mixer => "mixer",
            Tool::System => "system",
            Tool::Keys => "keys",
            Tool::Log => "log",
            Tool::Vitals => "vitals",
        }
    }

    pub fn width(self) -> f32 {
        match self {
            Tool::System => 1376.0,
            Tool::Keys => 460.0,
            Tool::Log => 1000.0,
            _ => 380.0,
        }
    }

    /// Where it floats until somebody drags it.
    fn home(self, output: (u32, u32)) -> (f32, f32) {
        match self {
            Tool::Crosshair => (40.0, 624.0),
            Tool::Recorder => (40.0, 104.0),
            Tool::Mixer => (40.0, 348.0),
            Tool::System => ((output.0 as f32 - 1436.0).max(460.0), 104.0),
            Tool::Keys => (440.0, 104.0),
            // Under the crosshair, where a screen is high enough. Room for three
            // heartbeats and three fans.
            Tool::Vitals => (40.0, (output.1 as f32 - 424.0).clamp(104.0, 870.0)),
            // Its last line is the one to see: at the bottom right, whole.
            Tool::Log => ((output.0 as f32 - 1060.0).max(440.0), (output.1 as f32 - 560.0).max(104.0)),
        }
    }

    /// The parts of its body that drop into place one after the other.
    fn parts(self) -> usize {
        match self {
            Tool::Crosshair => 3,
            Tool::Recorder => 4,
            Tool::Mixer => 8,
            Tool::System => 6,
            Tool::Keys => 8,
            Tool::Log => 1,
            Tool::Vitals => 4,
        }
    }
}

/// What a picture or a video is taken of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extent {
    Area,
    Screen,
}

/// Everything in the menu that answers the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    /// The dimmed screen.
    Scrim,
    Tab(Tool),
    /// The header drags its card.
    Header(Tool),
    /// The rest of a card: it only comes to the front.
    Card(Tool),
    Pin(Tool),
    Close(Tool),
    Shape,
    Size,
    Capture(Kind, Extent),
    Recordings,
    /// The mixer's two sides: true for the inputs.
    Inputs(bool),
    Device,
    /// The slider of one app, from the top.
    App(usize),
    Column(Column),
    Process(i32),
    /// The lines of the log.
    Log,
    /// Tree, per core, reverse.
    Switch(usize),
    Filter,
    End(End),
    Nice,
    Signal,
    Send,
}

impl Spot {
    fn tool(self) -> Option<Tool> {
        match self {
            Spot::Scrim | Spot::Tab(_) => None,
            Spot::Header(tool) | Spot::Card(tool) | Spot::Pin(tool) | Spot::Close(tool) => Some(tool),
            Spot::Shape | Spot::Size => Some(Tool::Crosshair),
            Spot::Capture(..) | Spot::Recordings => Some(Tool::Recorder),
            Spot::Inputs(_) | Spot::Device | Spot::App(_) => Some(Tool::Mixer),
            Spot::Log => Some(Tool::Log),
            _ => Some(Tool::System),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Escape,
    Enter,
    /// 1 to the next control, -1 back.
    Tab(isize),
    Up,
    Down,
    Left,
    Right,
    Char(char),
}

/// What the shell has to do now.
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Volume(Node, f32),
    Choose(Node),
    /// The menu has closed; snip takes over.
    Capture(Kind, Extent),
    /// Show the folder of the videos.
    Recordings,
    Order(Order),
    /// The filter wants the keyboard.
    Filter,
}

/// How wide the dots of a slider are, and where in its row they begin.
pub const DASH: f32 = 130.0;
pub const DOTS: f32 = 210.0;
/// Steps of 5%.
const STEPS: f32 = 20.0;
/// A card can be pushed down until this much of it is left.
const LEFT: f32 = 80.0;
/// The last part of the menu has left after this.
const CLOSE_MS: u64 = 260;
/// A slider shows its own value for this long after it moved: the reading
/// that is on its way may be older.
const HOLD: Duration = Duration::from_millis(600);

/// One tool's card.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub tool: Tool,
    pub pinned: bool,
    shown: bool,
    gone_at: Duration,
    /// Rolled up, from its bottom edge.
    pub roll: Tween,
    pub swirl: Tween,
    pub title: Tween,
    /// Faded away.
    pub fade: Tween,
    /// The pin, the cross, then the parts of the body.
    pub parts: Vec<Tween>,
}

impl Card {
    fn new(tool: Tool) -> Card {
        let away = Tween::still(1.0);
        Card {
            tool,
            pinned: false,
            shown: false,
            gone_at: Duration::ZERO,
            roll: away,
            swirl: away,
            title: away,
            fade: Tween::still(0.0),
            parts: vec![away; tool.parts() + 2],
        }
    }

    fn show(&mut self, now: Duration, pace: Pace) {
        if self.shown {
            return;
        }
        if self.gone(now) {
            *self = Card { pinned: self.pinned, ..Card::new(self.tool) };
        }
        self.shown = true;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        self.roll.retarget(0.0, now, 0, c(130), FAST);
        self.swirl.retarget(0.0, now, d(160), d(620), SLOW);
        self.title.retarget(0.0, now, d(260), d(320), EASE);
        self.fade.retarget(0.0, now, 0, c(90), EASE);
        let n = self.parts.len();
        for (i, part) in self.parts.iter_mut().enumerate() {
            part.retarget(0.0, now, c(cascade(i, n)), c(90), FAST);
        }
    }

    fn hide(&mut self, now: Duration, pace: Pace) {
        if std::mem::take(&mut self.shown) {
            self.fade.retarget(1.0, now, 0, pace.control(90), EASE);
            self.gone_at = now + Duration::from_millis(pace.control(90));
        }
    }

    pub fn gone(&self, now: Duration) -> bool {
        !self.shown && now >= self.gone_at
    }

    fn running(&self, now: Duration) -> bool {
        match self.shown {
            true => [self.roll, self.swirl, self.title, self.fade].iter().chain(&self.parts).any(|t| t.running(now)),
            false => !self.gone(now),
        }
    }
}

/// What the pointer holds.
#[derive(Clone, PartialEq, Debug)]
struct Held {
    spot: Spot,
    /// Whose slider it is: an app's place in the list can become another's.
    node: Option<Node>,
    /// The corner of the spot on the surface; for a header, how far the
    /// pointer is from the corner of the card.
    from: (f32, f32),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Game {
    pub output: String,
    size: (u32, u32),
    pub open: bool,
    gone_at: Duration,
    /// The scrim, not there.
    pub scrim: Tween,
    /// The strip opens downward and outward, and shuts upward.
    pub wide: Tween,
    pub shut: Tween,
    /// The tabs, above the edge of the screen.
    pub out: Tween,
    /// Each tab, then the title.
    pub tabs: Vec<Tween>,
    /// From the lowest to the one on top.
    pub cards: Vec<Card>,
    held: Option<Held>,
    /// The control the arrows act on. `None`: the process list.
    pub focus: Option<Spot>,
    /// What the pointer is over.
    pub over: Option<Spot>,
    /// The mixer shows the inputs.
    pub inputs: bool,
    /// A slider of the mixer that was just moved: which app, its value, and
    /// until when it counts.
    moved: Option<(String, f32, Duration)>,
    pub panel: Panel,
    pub log: Log,
    /// Paint time that passed while the menu was closed, and when it closed:
    /// a pinned card's swirl stands still and goes on from there.
    skipped: Duration,
    stopped: Option<Duration>,
}

/// The tools of the config, in its order, and everything the menu needs to
/// know of the shell.
pub struct Around<'a> {
    pub tools: &'a [Tool],
    pub kept: &'a mut Kept,
    pub audio: Option<&'a Audio>,
    pub now: Duration,
    /// The time of the paint.
    pub paint: Duration,
    pub pace: Pace,
}

impl Game {
    pub fn new(output: &str, size: (u32, u32)) -> Game {
        let away = Tween::still(1.0);
        Game {
            output: output.to_string(),
            size,
            open: false,
            gone_at: Duration::ZERO,
            scrim: away,
            wide: away,
            shut: Tween::still(0.0),
            out: Tween::still(0.0),
            tabs: Vec::new(),
            cards: Tool::ALL.map(Card::new).into(),
            held: None,
            focus: None,
            over: None,
            inputs: false,
            moved: None,
            panel: Panel::default(),
            log: Log::default(),
            skipped: Duration::ZERO,
            stopped: None,
        }
    }

    /// The same menu on another monitor: what is pinned comes along.
    pub fn moved_to(self, output: &str, size: (u32, u32)) -> Game {
        Game { output: output.to_string(), size, ..self }
    }

    pub fn open(&mut self, a: &mut Around) {
        if self.open {
            return;
        }
        let (now, pace) = (a.now, a.pace);
        if now >= self.gone_at {
            let away = Tween::still(1.0);
            (self.scrim, self.wide) = (away, away);
            (self.shut, self.out) = (Tween::still(0.0), Tween::still(0.0));
            self.tabs = vec![away; a.tools.len() + 1];
        }
        self.tabs.resize(a.tools.len() + 1, Tween::still(1.0));
        self.open = true;
        self.focus = None;
        if let Some(at) = self.stopped.take() {
            self.skipped += a.paint.saturating_sub(at);
        }
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        self.scrim.retarget(0.0, now, 0, d(320), EASE);
        self.wide.retarget(0.0, now, d(120), d(620), SLOW);
        self.shut.retarget(0.0, now, 0, d(260), SLOW);
        self.out.retarget(0.0, now, 0, c(90), FAST);
        let n = self.tabs.len();
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            tab.retarget(0.0, now, c(cascade(i, n)), c(90), FAST);
        }
        self.settle(a);
    }

    /// The menu leaves; what is pinned stays, and stands still.
    pub fn close(&mut self, a: &mut Around) {
        if !self.open {
            return;
        }
        let (now, pace) = (a.now, a.pace);
        self.open = false;
        self.held = None;
        self.focus = None;
        self.stopped = Some(a.paint);
        self.gone_at = now + Duration::from_millis(pace.decor(CLOSE_MS).max(pace.control(90)));
        self.scrim.retarget(1.0, now, 0, pace.decor(260), EASE);
        self.shut.retarget(1.0, now, 0, pace.decor(260), SHUT);
        self.out.retarget(1.0, now, 0, pace.control(90), OUT);
        self.settle(a);
    }

    /// Show the cards that belong on screen now and hide the others. A
    /// pinned crosshair is the crosshair alone, without its card.
    fn settle(&mut self, a: &mut Around) {
        for card in &mut self.cards {
            let on = a.tools.contains(&card.tool) && a.kept.is_on(card.tool);
            let was = card.shown;
            match on && (self.open || card.pinned && card.tool != Tool::Crosshair) {
                true => card.show(a.now, a.pace),
                false => card.hide(a.now, a.pace),
            }
            // It opens at its end.
            if card.tool == Tool::Log && card.shown && !was {
                self.log = Log::default();
                self.log.refresh();
            }
            if card.tool != Tool::System || was == card.shown {
                continue;
            }
            // A panel nobody sees keeps no history: it would have a hole.
            if card.shown {
                self.panel = Panel::again(std::mem::take(&mut self.panel));
            }
            self.panel.typing = false;
        }
    }

    /// The config or the monitor changed.
    pub fn changed(&mut self, size: (u32, u32), a: &mut Around) {
        self.size = size;
        self.tabs.resize(a.tools.len() + 1, Tween::still(if self.open { 0.0 } else { 1.0 }));
        self.settle(a);
    }

    fn card(&self, tool: Tool) -> &Card {
        self.cards.iter().find(|c| c.tool == tool).expect("every tool has a card")
    }

    /// A tool's card is on screen and stays there.
    pub fn shows(&self, tool: Tool) -> bool {
        self.card(tool).shown
    }

    /// The crosshair in the middle of the screen.
    pub fn aims(&self, tools: &[Tool], kept: &Kept) -> bool {
        tools.contains(&Tool::Crosshair) && kept.is_on(Tool::Crosshair) && (self.open || self.card(Tool::Crosshair).pinned)
    }

    /// Closed, everything has left, and nothing is pinned.
    pub fn gone(&self, tools: &[Tool], kept: &Kept, now: Duration) -> bool {
        !self.open && now >= self.gone_at && !self.aims(tools, kept) && self.cards.iter().all(|c| c.gone(now))
    }

    pub fn running(&self, now: Duration) -> bool {
        let own = match self.open {
            true => [self.scrim, self.wide, self.shut, self.out].iter().chain(&self.tabs).any(|t| t.running(now)),
            false => now < self.gone_at,
        };
        let joins = self.shows(Tool::System) && self.panel.joins.iter().any(|t| t.running(now));
        own || joins || self.cards.iter().any(|c| c.running(now))
    }

    /// The scrim, the strip and the tabs are still in sight.
    pub fn framed(&self, now: Duration) -> bool {
        self.open || now < self.gone_at
    }

    /// The time of the swirls, which stand still while the menu is closed.
    pub fn paint(&self, paint: Duration) -> Duration {
        self.stopped.unwrap_or(paint).saturating_sub(self.skipped)
    }

    /// Where a card is. It never leaves the screen by the left, the top or
    /// the right, whatever the file or a smaller monitor says.
    pub fn place(&self, tool: Tool, kept: &Kept) -> (f32, f32) {
        let (x, y) = kept.at.get(&tool).copied().unwrap_or_else(|| tool.home(self.size));
        self.inside(tool, (x, y))
    }

    fn inside(&self, tool: Tool, (x, y): (f32, f32)) -> (f32, f32) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        (x.min(w - tool.width()).max(0.0).round(), y.min(h - LEFT).max(0.0).round())
    }

    fn flip(&mut self, tool: Tool, a: &mut Around) {
        a.kept.flip(tool);
        self.settle(a);
        self.focus = None;
        // The last one switched on is on top.
        self.raise(tool);
    }

    fn raise(&mut self, tool: Tool) {
        if let Some(i) = self.cards.iter().position(|c| c.tool == tool) {
            let card = self.cards.remove(i);
            self.cards.push(card);
        }
    }

    /// The pointer holds something that follows it.
    pub fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// A press on a spot: where on the spot, and where on the surface.
    pub fn press(&mut self, spot: Spot, on: (f32, f32), at: (f32, f32), a: &mut Around) -> Option<Ask> {
        if let Some(tool) = spot.tool() {
            self.raise(tool);
        }
        self.panel.typing = false;
        // A click takes the arrows with it, and back to the list.
        self.focus = None;
        let corner = (at.0 - on.0, at.1 - on.1);
        match spot {
            Spot::Header(tool) => {
                let (x, y) = self.place(tool, a.kept);
                self.held = Some(Held { spot, node: None, from: (at.0 - x, at.1 - y) });
                None
            }
            // The row lifts as a whole; only its dots are a handle.
            Spot::Size | Spot::App(_) if !(DOTS..DOTS + DASH).contains(&on.0) => None,
            Spot::Size | Spot::App(_) => {
                let node = match spot {
                    Spot::App(i) => Some(self.apps(a.audio).get(i)?.node.clone()),
                    _ => None,
                };
                self.held = Some(Held { spot, node, from: (corner.0 + DOTS, corner.1) });
                self.slide(spot, (on.0 - DOTS) / DASH, a)
            }
            _ => self.act(spot, 1, a),
        }
    }

    /// The pointer moved while it holds something.
    pub fn drag(&mut self, at: (f32, f32), a: &mut Around) -> Option<Ask> {
        let Held { spot, node, from } = self.held.clone()?;
        let spot = match node {
            Some(node) => Spot::App(self.apps(a.audio).iter().position(|c| node.is_still(&c.node))?),
            None => spot,
        };
        match spot {
            Spot::Header(tool) => {
                let place = self.inside(tool, (at.0 - from.0, at.1 - from.1));
                a.kept.at.insert(tool, place);
                None
            }
            _ => self.slide(spot, (at.0 - from.0) / DASH, a),
        }
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    /// The wheel over a spot; up is positive.
    pub fn scroll(&mut self, spot: Spot, up: f32, a: &mut Around) -> Option<Ask> {
        match spot {
            Spot::Size | Spot::App(_) => self.nudge(spot, if up > 0.0 { 1 } else { -1 }, a),
            Spot::Process(_) => {
                self.panel.scroll(if up > 0.0 { -3 } else { 3 });
                self.panel.refresh(a.now);
                None
            }
            Spot::Log => {
                self.log.scroll(if up > 0.0 { -3 } else { 3 });
                None
            }
            _ => None,
        }
    }

    /// The apps of the side of the mixer that is shown.
    pub fn apps<'a>(&self, audio: Option<&'a Audio>) -> &'a [Channel] {
        audio.map_or(&[], |a| if self.inputs { &a.recording } else { &a.playing })
    }

    /// What an app's slider shows.
    pub fn volume(&self, channel: &Channel, now: Duration) -> f32 {
        match &self.moved {
            Some((label, v, until)) if *label == channel.label && (now < *until || self.held.is_some()) => *v,
            _ => channel.volume.clamp(0.0, 1.0),
        }
    }

    fn slide(&mut self, spot: Spot, to: f32, a: &mut Around) -> Option<Ask> {
        let to = ((to * STEPS).round() / STEPS).clamp(0.0, 1.0);
        match spot {
            Spot::Size => {
                a.kept.size = to;
                None
            }
            Spot::App(i) => {
                let channel = self.apps(a.audio).get(i)?;
                if self.volume(channel, a.now) == to {
                    return None;
                }
                self.moved = Some((channel.label.clone(), to, a.now + HOLD));
                Some(Ask::Volume(channel.node.clone(), to))
            }
            _ => None,
        }
    }

    fn nudge(&mut self, spot: Spot, by: isize, a: &mut Around) -> Option<Ask> {
        let from = match spot {
            Spot::App(i) => self.volume(self.apps(a.audio).get(i)?, a.now),
            _ => a.kept.size,
        };
        self.slide(spot, from + by as f32 / STEPS, a)
    }

    /// A click, enter, or an arrow to one side: `by` is -1 for the value
    /// before.
    fn act(&mut self, spot: Spot, by: isize, a: &mut Around) -> Option<Ask> {
        let round = |at: usize, n: usize| (at as isize + by).rem_euclid(n.max(1) as isize) as usize;
        let ask = match spot {
            Spot::Scrim => {
                self.close(a);
                None
            }
            Spot::Tab(tool) | Spot::Close(tool) => {
                self.flip(tool, a);
                None
            }
            Spot::Pin(tool) => {
                if let Some(card) = self.cards.iter_mut().find(|c| c.tool == tool) {
                    card.pinned = !card.pinned;
                }
                self.settle(a);
                None
            }
            Spot::Shape => {
                let at = Shape::ALL.iter().position(|s| *s == a.kept.shape).unwrap_or(0);
                a.kept.shape = Shape::ALL[round(at, 3)];
                None
            }
            Spot::Capture(kind, extent) => {
                self.close(a);
                Some(Ask::Capture(kind, extent))
            }
            Spot::Recordings => {
                self.close(a);
                Some(Ask::Recordings)
            }
            Spot::Inputs(inputs) => {
                self.inputs = inputs;
                None
            }
            Spot::Device => {
                let audio = a.audio?;
                let (all, used) = if self.inputs { (&audio.inputs, audio.input()) } else { (&audio.outputs, audio.output()) };
                let next = match used.and_then(|u| all.iter().position(|c| c.node == u.node)) {
                    Some(at) => all.get(round(at, all.len())),
                    None => all.first(),
                }?;
                (Some(&next.node) != used.map(|u| &u.node)).then(|| Ask::Choose(next.node.clone()))
            }
            Spot::Column(column) => {
                self.panel.click_column(column, a.now, a.pace);
                None
            }
            Spot::Process(pid) => {
                self.panel.select(|t| t.select(pid));
                None
            }
            Spot::Switch(which) => {
                self.panel.switch(which, a.now, a.pace);
                None
            }
            // Without the keyboard there is nothing to type with.
            Spot::Filter if !self.open => None,
            Spot::Filter => {
                self.panel.typing = true;
                Some(Ask::Filter)
            }
            Spot::End(end) => self.panel.system.table.press(end, a.now).map(Ask::Order),
            Spot::Nice => self.panel.renice().map(Ask::Order),
            Spot::Signal => {
                self.panel.next_signal();
                None
            }
            Spot::Send => self.panel.send().map(Ask::Order),
            Spot::Header(_) | Spot::Card(_) | Spot::Size | Spot::App(_) | Spot::Log => None,
        };
        if spot.tool() == Some(Tool::System) {
            self.panel.refresh(a.now);
        }
        ask
    }

    /// The controls tab walks through: the small tools, from the top down.
    fn controls(&self, a: &Around) -> Vec<Spot> {
        let of = |tool| match tool {
            Tool::Recorder => {
                let all = [Kind::Picture, Kind::Video].into_iter().flat_map(|k| [Extent::Area, Extent::Screen].map(|e| Spot::Capture(k, e)));
                all.chain([Spot::Recordings]).collect()
            }
            Tool::Mixer => {
                let apps = (0..self.apps(a.audio).len()).map(Spot::App);
                [Spot::Inputs(false), Spot::Inputs(true), Spot::Device].into_iter().chain(apps).collect()
            }
            Tool::Crosshair => vec![Spot::Shape, Spot::Size],
            Tool::Log => vec![Spot::Log],
            Tool::System | Tool::Keys | Tool::Vitals => Vec::new(),
        };
        [Tool::Recorder, Tool::Mixer, Tool::Crosshair, Tool::Log].into_iter().filter(|t| self.shows(*t)).flat_map(of).collect()
    }

    pub fn key(&mut self, key: Key, a: &mut Around) -> Option<Ask> {
        if !self.open {
            return None;
        }
        let list = self.shows(Tool::System);
        if self.panel.typing {
            // Letters go to the field. These leave it.
            match key {
                Key::Enter | Key::Down => self.panel.select(|t| t.first()),
                Key::Escape => self.filter(String::new(), a.now),
                Key::Tab(_) => {}
                _ => return None,
            }
            self.panel.typing = false;
            self.panel.refresh(a.now);
            return None;
        }
        // The arrows are the log's when tab chose it, or without the list.
        if self.focus == Some(Spot::Log) || self.focus.is_none() && !list && self.shows(Tool::Log) {
            let by = match key {
                Key::Up | Key::Char('k') => -1,
                Key::Down | Key::Char('j') => 1,
                Key::Char('g') => isize::MIN,
                Key::Char('G') => isize::MAX,
                _ => 0,
            };
            if by != 0 {
                self.log.scroll(by);
                return None;
            }
        }
        match (key, self.focus) {
            (Key::Escape, _) => {
                self.close(a);
                return None;
            }
            (Key::Tab(by), focus) => {
                // The list is one stop on the way round.
                let all = self.controls(a);
                let stops = all.len() as isize + 1;
                let at = focus.and_then(|f| all.iter().position(|s| *s == f)).map_or(0, |i| i as isize + 1);
                self.focus = match (at + by).rem_euclid(stops) {
                    0 => None,
                    i => Some(all[i as usize - 1]),
                };
                return None;
            }
            (Key::Enter, Some(spot)) => return self.act(spot, 1, a),
            (Key::Left | Key::Down, Some(spot @ (Spot::Size | Spot::App(_)))) => return self.nudge(spot, -1, a),
            (Key::Right | Key::Up, Some(spot @ (Spot::Size | Spot::App(_)))) => return self.nudge(spot, 1, a),
            (Key::Left, Some(spot @ (Spot::Shape | Spot::Device))) => return self.act(spot, -1, a),
            (Key::Right, Some(spot @ (Spot::Shape | Spot::Device))) => return self.act(spot, 1, a),
            (_, Some(_)) => return None,
            _ if !list => return None,
            _ => {}
        }
        match key {
            Key::Down | Key::Char('j') => self.panel.select(|t| t.step(1)),
            Key::Up | Key::Char('k') => self.panel.select(|t| t.step(-1)),
            Key::Char('g') => self.panel.select(|t| t.first()),
            Key::Char('G') => self.panel.select(|t| t.last()),
            Key::Left | Key::Char('h') => self.panel.system.table.shift_column(-1),
            Key::Right | Key::Char('l') => self.panel.system.table.shift_column(1),
            Key::Char('f' | '/') => return self.act(Spot::Filter, 1, a),
            Key::Char('e') => return self.act(Spot::Switch(0), 1, a),
            Key::Char('c') => return self.act(Spot::Switch(1), 1, a),
            Key::Char('r') => return self.act(Spot::Switch(2), 1, a),
            Key::Char('t') => return self.act(Spot::End(End::Terminate), 1, a),
            Key::Char('K') => return self.act(Spot::End(End::Kill), 1, a),
            _ => return None,
        }
        self.panel.refresh(a.now);
        None
    }

    /// The words in the filter.
    pub fn filter(&mut self, text: String, now: Duration) {
        self.panel.system.table.set_filter(text);
        self.panel.scroll(0);
        self.panel.refresh(now);
    }
}

#[cfg(test)]
mod tests;
