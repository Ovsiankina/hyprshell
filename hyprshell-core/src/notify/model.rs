//! Which notes pop up, for how long, and what the control menu lists. Reads
//! no clock: `now` is the shell's own time, as for [`crate::motion::Tween`].

use std::collections::VecDeque;
use std::time::Duration;

use super::{DEFAULT_ACTION, Note, Reason, Signal, card};
use crate::config::Config;
use crate::motion::{FAST, Pace, Tween};
use crate::theme::motion::NOTIFICATION_LIFE;

/// The row of dots under a note that has a life, when it is full.
pub const DOTS: u32 = 42;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limits {
    /// At most this many cards on screen, those that are leaving included.
    pub max: usize,
    /// The list never grows past this: any program can add to it.
    pub keep: usize,
    pub life: Duration,
    pub pace: Pace,
}

impl Limits {
    pub fn of(config: &Config) -> Self {
        let n = &config.notifications;
        Self { max: n.max as usize, keep: n.keep as usize, life: Duration::from_millis(n.life_ms.into()), pace: config.motion.pace() }
    }

    /// How long a card takes to leave. It keeps its place until then.
    fn leave(&self) -> Duration {
        Duration::from_millis(self.pace.control(100).max(self.pace.decor(380)))
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self { max: 3, keep: 200, life: Duration::from_millis(NOTIFICATION_LIFE), pace: Pace::DESIGN }
    }
}

/// A card on screen.
#[derive(Clone, PartialEq, Debug)]
pub struct Popup {
    /// What it says: the last of its notes.
    pub note: Note,
    /// Every note of its program that went into it, the last one last.
    ids: Vec<u32>,
    /// When it last got a text.
    pub said: Duration,
    /// When it came on screen: its motion in starts here.
    pub since: Duration,
    /// When it began to leave: its motion out starts here, and it takes no
    /// more input.
    pub leaving: Option<Duration>,
    /// Its own among the cards on screen, for as long as it is there.
    pub slot: usize,
    /// Which card it is, counted from 1. Its paint goes by it, not by what it
    /// says.
    pub nth: u32,
    /// How far it still is from its place, after a change above it.
    pub(super) shift: Tween,
    life: Option<Life>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Life {
    total: Duration,
    /// Used up before `running`.
    spent: Duration,
    /// Counting since then; `None` while held.
    running: Option<Duration>,
}

impl Life {
    fn of(note: &Note, default: Duration, running: Option<Duration>) -> Option<Self> {
        let total = note.timeout.unwrap_or(default);
        (!note.urgent && !total.is_zero()).then_some(Self { total, spent: Duration::ZERO, running })
    }

    fn spent(&self, now: Duration) -> Duration {
        let running = self.running.map_or(Duration::ZERO, |since| now.saturating_sub(since));
        (self.spent + running).min(self.total)
    }

    fn dots_gone(&self, now: Duration) -> u32 {
        (self.spent(now).as_nanos() * u128::from(DOTS) / self.total.as_nanos()) as u32
    }

    /// When the next dot goes; the last one goes with the card.
    fn next_dot(&self, now: Duration) -> Option<Duration> {
        let gone = self.dots_gone(now);
        self.running.filter(|_| gone < DOTS)?;
        let at = (u128::from(gone + 1) * self.total.as_nanos()).div_ceil(u128::from(DOTS));
        Some(now + Duration::from_nanos_u128(at) - self.spent(now))
    }

    fn hold(&mut self, held: bool, now: Duration) {
        self.spent = self.spent(now);
        self.running = (!held).then_some(now);
    }
}

impl Popup {
    /// How many notes of its program are in it.
    pub fn count(&self) -> usize {
        self.ids.len()
    }

    /// What is left of its life, 1 to 0. `None` for one that stays.
    pub fn left(&self, now: Duration) -> Option<f32> {
        self.life.map(|l| 1.0 - l.spent(now).as_secs_f32() / l.total.as_secs_f32())
    }

    /// How many of the [`DOTS`] are left. `None` for one that stays.
    pub fn dots(&self, now: Duration) -> Option<u32> {
        self.life.map(|l| DOTS - l.dots_gone(now))
    }

    fn leave(&mut self, now: Duration) {
        if self.leaving.is_none() {
            self.leaving = Some(now);
            if let Some(life) = &mut self.life {
                life.hold(true, now);
            }
        }
    }
}

/// Let go further out than this and a pulled note is dismissed, in logical
/// pixels to either side.
pub const DRAG_OUT: f32 = 70.0;

/// A note pulled sideways, and where it is after it was let go.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Drag {
    id: u32,
    /// Where the pointer would be if the note were in its place.
    grip: f32,
    at: Tween,
    held: bool,
}

/// The notes of one app, newest first.
#[derive(Clone, PartialEq, Debug)]
pub struct Group<'a> {
    pub app: &'a str,
    pub notes: Vec<&'a Note>,
    /// Unfolded: all of them are shown, not only the newest.
    pub open: bool,
}

/// Every note the shell has. Methods that can end a note return what its
/// sender must be told; hand that to [`super::Server::emit`].
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Notes {
    /// The shell sets these from the config; a change counts from the next
    /// note that shows.
    pub limits: Limits,
    /// Newest first.
    history: Vec<Note>,
    /// Oldest first, which is top to bottom on screen.
    popups: Vec<Popup>,
    /// How many cards there were.
    made: u32,
    /// Ids that wait for a slot, all of them in `history`.
    waiting: VecDeque<u32>,
    quiet: bool,
    menu_open: bool,
    /// How far down the pointer is, while it is over the cards.
    pointer: Option<f32>,
    /// Counts the changes of `history`.
    changes: u64,
    /// The apps whose group is unfolded.
    unfolded: Vec<String>,
    drag: Option<Drag>,
}

impl Notes {
    /// Another number whenever the history is another one.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    fn changed(&mut self) {
        self.changes += 1;
        self.unfolded.retain(|app| self.history.iter().any(|n| n.app == *app));
    }

    /// The history of before a restart, newest first. It goes under what has
    /// come since, and none of it pops up.
    pub fn restore(&mut self, old: Vec<Note>) {
        self.history.extend(old);
        self.history.truncate(self.limits.keep);
    }

    /// The history by app: those with something urgent, then the one that said
    /// something last.
    pub fn groups(&self) -> Vec<Group<'_>> {
        let mut groups: Vec<Group> = Vec::new();
        for note in &self.history {
            match groups.iter_mut().find(|g| g.app == note.app) {
                Some(group) => group.notes.push(note),
                None => groups.push(Group { app: &note.app, notes: vec![note], open: self.unfolded.contains(&note.app) }),
            }
        }
        groups.sort_by_key(|g| !g.notes.iter().any(|n| n.urgent));
        groups
    }

    /// How many cards the list has: one for each app, or all of one that is
    /// unfolded.
    pub fn cards(&self) -> usize {
        self.groups().iter().map(|g| if g.open { g.notes.len() } else { 1 }).sum()
    }

    /// Fold an app's group, or unfold it.
    pub fn fold(&mut self, app: &str) {
        match self.unfolded.iter().position(|a| a == app) {
            Some(at) => drop(self.unfolded.remove(at)),
            None if self.history.iter().any(|n| n.app == app) => self.unfolded.push(app.into()),
            None => {}
        }
    }

    /// The cross of a whole group.
    pub fn dismiss_app(&mut self, app: &str, now: Duration) -> Vec<Signal> {
        let ids: Vec<u32> = self.history.iter().filter(|n| n.app == app).map(|n| n.id).collect();
        ids.into_iter().flat_map(|id| self.dismiss(id, now)).collect()
    }

    /// The button went down on a note, on a card or in the list, with the
    /// pointer at `x`. One that is still on its way back is caught there.
    pub fn grab(&mut self, id: u32, x: f32, now: Duration) {
        if self.history.iter().any(|n| n.id == id) {
            let at = self.pulled(id, now);
            self.drag = Some(Drag { id, grip: x - at, at: Tween::still(at), held: true });
            self.follow_pointer(now);
        }
    }

    /// The pointer is at `x`, with the button still down.
    pub fn pull(&mut self, x: f32) {
        if let Some(drag) = self.drag.as_mut().filter(|d| d.held) {
            drag.at = Tween::still(x - drag.grip);
        }
    }

    /// The button is up: far enough out the note is dismissed and stays where
    /// it is while its card leaves, before that it goes back to its place.
    pub fn let_go(&mut self, now: Duration) -> Vec<Signal> {
        let back = self.limits.pace.control(110);
        let Some(drag) = self.drag.as_mut().filter(|d| d.held) else { return Vec::new() };
        drag.held = false;
        let firm = self.history.iter().any(|n| n.id == drag.id && n.firm());
        if drag.at.value(now).abs() > DRAG_OUT && !firm {
            let id = drag.id;
            return self.dismiss(id, now);
        }
        drag.at.retarget(0.0, now, 0, back, FAST);
        self.follow_pointer(now);
        Vec::new()
    }

    /// How far a note is from its place, to the right.
    pub fn pulled(&self, id: u32, now: Duration) -> f32 {
        self.drag.filter(|d| d.id == id).map_or(0.0, |d| d.at.value(now))
    }

    /// A note is on its way back.
    pub fn returning(&self, now: Duration) -> bool {
        self.drag.is_some_and(|d| d.at.running(now))
    }

    pub fn history(&self) -> &[Note] {
        &self.history
    }

    /// The cards on screen, top to bottom. One that is leaving can carry the
    /// same id as one that just came.
    pub fn popups(&self) -> &[Popup] {
        &self.popups
    }

    /// The cards with how far down each one is right now.
    pub fn places(&self, now: Duration) -> impl Iterator<Item = (&Popup, f32)> {
        let mut y = card::TOP;
        self.popups.iter().map(move |p| {
            let at = y + p.shift.value(now);
            y += p.note.card_height() + card::GAP;
            (p, at)
        })
    }

    /// What is above card `from` got shorter by this much: it and the ones
    /// below it move there.
    fn move_up(&mut self, from: usize, by: f32, now: Duration) {
        let duration = self.limits.pace.control(110);
        for popup in &mut self.popups[from..] {
            popup.shift = Tween::still(popup.shift.value(now) + by);
            popup.shift.retarget(0.0, now, 0, duration, FAST);
        }
    }

    pub fn quiet(&self) -> bool {
        self.quiet
    }

    pub fn any_urgent(&self) -> bool {
        self.history.iter().any(|n| n.urgent)
    }

    fn note(&self, id: u32) -> Option<&Note> {
        self.history.iter().find(|n| n.id == id)
    }

    /// The card a note is in.
    fn card(&self, id: u32) -> Option<usize> {
        self.popups.iter().position(|p| p.leaving.is_none() && p.ids.contains(&id))
    }

    /// The card a new note goes into: that of its program. A chat never fills
    /// the screen.
    fn joins(&self, note: &Note) -> Option<usize> {
        let same = |p: &Note| p.app == note.app && p.urgent == note.urgent && p.alarm.is_none() && note.alarm.is_none();
        self.popups.iter().position(|p| p.leaving.is_none() && same(&p.note))
    }

    /// Card `at` says this now, in the same place, and its time starts over.
    fn say(&mut self, at: usize, note: Note, now: Duration) {
        let popup = &mut self.popups[at];
        let held = popup.life.is_some_and(|l| l.running.is_none());
        popup.life = Life::of(&note, self.limits.life, (!held).then_some(now));
        popup.said = now;
        popup.ids.retain(|id| *id != note.id);
        popup.ids.push(note.id);
        self.write(at, note, now);
    }

    fn write(&mut self, at: usize, note: Note, now: Duration) {
        let shorter = self.popups[at].note.card_height() - note.card_height();
        self.popups[at].note = note;
        if shorter != 0.0 {
            self.move_up(at + 1, shorter, now);
        }
    }

    /// A note is gone: its card says the one before it, or leaves.
    fn take_out(&mut self, id: u32, now: Duration) {
        let Some(at) = self.card(id) else { return };
        let popup = &mut self.popups[at];
        popup.ids.retain(|i| *i != id);
        match popup.ids.last().copied() {
            None => popup.leave(now),
            Some(last) if popup.note.id == id => {
                if let Some(note) = self.note(last).cloned() {
                    self.write(at, note, now);
                }
            }
            Some(_) => {}
        }
    }

    /// Send the card of a note away. What was in it comes back.
    fn send_away(&mut self, id: u32, now: Duration) -> Vec<u32> {
        let Some(at) = self.card(id) else { return vec![id] };
        self.popups[at].leave(now);
        self.popups[at].ids.clone()
    }

    /// A new note, or a new text for one with the same id.
    pub fn arrive(&mut self, note: Note, now: Duration) -> Vec<Signal> {
        let id = note.id;
        let shows = note.counts() || !self.menu_open && (!self.quiet || note.urgent);
        self.history.retain(|n| n.id != id);
        self.history.insert(0, note.clone());
        self.changed();
        if let Some(at) = self.card(id) {
            self.say(at, note, now);
        } else if !shows {
            self.waiting.retain(|w| *w != id);
        } else if !self.waiting.contains(&id) {
            self.waiting.push_back(id);
        }
        self.advance(now);

        let mut signals = Vec::new();
        while self.history.len() > self.limits.keep {
            // Rather one that no card shows.
            let shown = |id: &u32| self.popups.iter().any(|p| p.note.id == *id);
            let mut oldest = self.history.iter().rev().map(|n| n.id);
            let Some(id) = oldest.find(|id| !shown(id)).or(self.history.last().map(|n| n.id)) else { break };
            signals.extend(self.end(id, Reason::Expired, now));
        }
        signals
    }

    /// Another text for a countdown: one line, and nothing new.
    pub fn reword(&mut self, id: u32, body: String) {
        let popup = self.popups.iter_mut().filter(|p| p.leaving.is_none()).map(|p| &mut p.note);
        for note in self.history.iter_mut().chain(popup).filter(|n| n.id == id && n.body != body) {
            (note.card.body, note.body) = (vec![body.clone()], body.clone());
        }
    }

    /// The sender closed its own note: `CloseNotification`.
    pub fn withdraw(&mut self, id: u32, now: Duration) -> Vec<Signal> {
        self.end(id, Reason::Withdrawn, now)
    }

    /// The cross, in the list or on a card: there it is for all it has said. A
    /// firm one has none.
    pub fn dismiss(&mut self, id: u32, now: Duration) -> Vec<Signal> {
        if self.note(id).is_some_and(Note::firm) {
            return Vec::new();
        }
        let ids = self.send_away(id, now);
        ids.into_iter().flat_map(|id| self.end(id, Reason::Dismissed, now)).collect()
    }

    /// A button's `key`, or [`super::DEFAULT_ACTION`] for a click on the title,
    /// which on a card is for all it has said. The note is dealt with then,
    /// unless its sender asked to keep it.
    pub fn act(&mut self, id: u32, key: &str, now: Duration) -> Vec<Signal> {
        // The title of an alarm is no button.
        if key == DEFAULT_ACTION && self.note(id).is_some_and(|n| n.alarm.is_some()) {
            return Vec::new();
        }
        let all = self.send_away(id, now);
        let ids = if key == DEFAULT_ACTION { all } else { vec![id] };
        ids.into_iter().flat_map(|id| self.act_on(id, key, now)).collect()
    }

    fn act_on(&mut self, id: u32, key: &str, now: Duration) -> Vec<Signal> {
        let Some(note) = self.note(id) else { return Vec::new() };
        let resident = note.resident;
        let mut signals = Vec::new();
        if note.actions.iter().any(|a| a.key == key) {
            signals.push(Signal::Action { id, key: key.into() });
        }
        if resident {
            self.waiting.retain(|w| *w != id);
            self.advance(now);
        } else {
            signals.extend(self.end(id, Reason::Dismissed, now));
        }
        signals
    }

    /// Clear all, except what the battery says.
    pub fn clear(&mut self, now: Duration) -> Vec<Signal> {
        self.drop_popups(now);
        let gone = self.history.extract_if(.., |n| n.alarm.is_none());
        let signals = gone.map(|n| Signal::Closed { id: n.id, reason: Reason::Dismissed }).collect();
        self.changed();
        signals
    }

    fn end(&mut self, id: u32, reason: Reason, now: Duration) -> Vec<Signal> {
        let Some(at) = self.history.iter().position(|n| n.id == id) else { return Vec::new() };
        self.history.remove(at);
        self.changed();
        self.waiting.retain(|w| *w != id);
        self.take_out(id, now);
        self.advance(now);
        vec![Signal::Closed { id, reason }]
    }

    fn drop_popups(&mut self, now: Duration) {
        self.waiting.clear();
        self.popups.iter_mut().filter(|p| !p.note.counts()).for_each(|p| p.leave(now));
        self.advance(now);
    }

    /// The pointer is this far down over the cards, or not over them. The
    /// card under it does not age.
    pub fn point(&mut self, y: Option<f32>, now: Duration) {
        self.pointer = y;
        self.advance(now);
    }

    /// Cards also move under a pointer that rests.
    fn follow_pointer(&mut self, now: Duration) {
        let under = self.pointer.and_then(|at| {
            self.places(now).position(|(p, y)| (y..y + p.note.card_height()).contains(&at))
        });
        let held = self.drag.filter(|d| d.held).map(|d| d.id);
        for (i, popup) in self.popups.iter_mut().enumerate().filter(|(_, p)| p.leaving.is_none()) {
            if let Some(life) = &mut popup.life {
                life.hold(under == Some(i) || held == Some(popup.note.id), now);
            }
        }
    }

    /// Opening the control menu sends every card away, it lists them all. A
    /// countdown stays.
    pub fn set_menu_open(&mut self, open: bool, now: Duration) {
        self.menu_open = open;
        if open {
            self.drop_popups(now);
        }
    }

    pub fn set_quiet(&mut self, quiet: bool) {
        self.quiet = quiet;
        if quiet {
            let history = &self.history;
            self.waiting.retain(|id| history.iter().any(|n| n.id == *id && n.urgent));
        }
    }

    /// Bring everything up to `now`: lives end, cards that left make room,
    /// and the next ones come.
    pub fn advance(&mut self, now: Duration) {
        for popup in &mut self.popups {
            if popup.life.is_some_and(|l| l.spent(now) >= l.total) {
                popup.leave(now);
            }
        }
        let leave = self.limits.leave();
        while let Some(at) = self.popups.iter().position(|p| p.leaving.is_some_and(|at| now >= at + leave)) {
            let gone = self.popups.remove(at);
            self.move_up(at, gone.note.card_height() + card::GAP, now);
        }
        // In turn while there is room. Without it only what goes into a card
        // that is there, and what is urgent.
        let passes = |n: &Self, id: &u32| n.popups.len() < n.limits.max || n.note(*id).is_none_or(|note| note.urgent || n.joins(note).is_some());
        while let Some(at) = self.waiting.iter().position(|id| passes(self, id)) {
            let Some(note) = self.waiting.remove(at).and_then(|id| self.note(id).cloned()) else { continue };
            let id = note.id;
            if let Some(at) = self.joins(&note) {
                self.say(at, note, now);
            } else {
                let life = Life::of(&note, self.limits.life, Some(now));
                let slot = (0..).find(|s| !self.popups.iter().any(|p| p.slot == *s)).unwrap_or_default();
                // The card that was pulled away under this id is another one.
                self.drag.take_if(|d| d.id == id && !d.held);
                self.made += 1;
                self.popups.push(Popup { note, nth: self.made, ids: vec![id], said: now, since: now, leaving: None, slot, shift: Tween::still(0.0), life });
            }
        }
        if self.popups.is_empty() {
            // Their surface goes, and nobody will say that the pointer left.
            self.pointer = None;
        }
        self.follow_pointer(now);
    }

    /// When [`Notes::advance`] next has something to do: a dot goes, a card
    /// has left. `None` means nothing will change by itself.
    pub fn next_deadline(&self, now: Duration) -> Option<Duration> {
        let next = |p: &Popup| match p.leaving {
            Some(at) => Some(at + self.limits.leave()),
            None => p.life.and_then(|l| l.next_dot(now)),
        };
        self.popups.iter().filter_map(next).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::{Action, Alarm, CardText};

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn note(id: u32) -> Note {
        Note {
            id,
            app: format!("app {id}"),
            time: chrono::DateTime::UNIX_EPOCH.into(),
            title: format!("note {id}"),
            body: String::new(),
            urgent: false,
            actions: vec![],
            resident: false,
            transient: false,
            timeout: None,
            icon: None,
            alarm: None,
            card: CardText::default(),
        }
    }

    fn urgent(id: u32) -> Note {
        Note { urgent: true, ..note(id) }
    }

    fn with_action(id: u32) -> Note {
        Note { actions: vec![Action { key: "open".into(), label: "open folder".into() }], ..note(id) }
    }

    fn up(n: &Notes) -> Vec<u32> {
        n.popups().iter().filter(|p| p.leaving.is_none()).map(|p| p.note.id).collect()
    }

    fn list(n: &Notes) -> Vec<u32> {
        n.history().iter().map(|n| n.id).collect()
    }

    fn closed(id: u32, reason: Reason) -> Signal {
        Signal::Closed { id, reason }
    }

    /// Notes 1 to `count`, all arrived at 0.
    fn filled(count: u32) -> Notes {
        let mut n = Notes::default();
        for id in 1..=count {
            assert_eq!(n.arrive(note(id), ms(0)), []);
        }
        n
    }

    #[test]
    fn three_show_and_the_rest_wait_their_turn() {
        let mut n = filled(5);
        assert_eq!(up(&n), [1, 2, 3]);
        assert_eq!(list(&n), [5, 4, 3, 2, 1]);
        n.dismiss(2, ms(1000));
        // Its slot is free only once it has left the screen.
        n.advance(ms(1379));
        assert_eq!(up(&n), [1, 3]);
        assert_eq!(n.popups()[1].leaving, Some(ms(1000)));
        n.advance(ms(1380));
        assert_eq!(up(&n), [1, 3, 4]);
        assert_eq!(n.popups()[2].since, ms(1380));
    }

    #[test]
    fn a_popup_leaves_after_its_life_and_stays_in_the_history() {
        let mut n = filled(1);
        n.advance(ms(5999));
        assert_eq!(up(&n), [1]);
        n.advance(ms(6000));
        assert!(up(&n).is_empty());
        n.advance(ms(6380));
        assert_eq!(n.popups(), []);
        assert_eq!(list(&n), [1]);
        assert_eq!(n.next_deadline(ms(6380)), None);
    }

    #[test]
    fn a_held_popup_does_not_age() {
        let mut n = filled(1);
        n.point(Some(20.0), ms(3000));
        n.point(Some(21.0), ms(4000));
        assert_eq!(n.next_deadline(ms(4000)), None);
        n.advance(ms(60_000));
        assert_eq!(n.popups()[0].left(ms(60_000)), Some(0.5));
        n.point(None, ms(60_000));
        n.advance(ms(62_999));
        assert_eq!(up(&n), [1]);
        n.advance(ms(63_000));
        assert!(up(&n).is_empty());
    }

    #[test]
    fn sleeping_until_each_deadline_drops_one_dot_at_a_time() {
        let mut n = filled(1);
        let (mut now, mut seen) = (ms(0), vec![n.popups()[0].dots(ms(0)).unwrap()]);
        while let Some(at) = n.next_deadline(now) {
            assert!(at > now);
            now = at;
            n.advance(now);
            if let Some(p) = n.popups().first() {
                seen.push(p.dots(now).unwrap());
            }
        }
        assert_eq!(seen, (0..=DOTS).rev().collect::<Vec<_>>());
        assert_eq!(now, ms(6380));
    }

    #[test]
    fn an_urgent_one_has_no_life_and_stays() {
        let mut n = Notes::default();
        n.arrive(Note { timeout: Some(ms(10)), ..urgent(1) }, ms(0));
        assert_eq!(n.next_deadline(ms(0)), None);
        n.advance(ms(1_000_000));
        assert_eq!(up(&n), [1]);
        assert_eq!((n.popups()[0].left(ms(9)), n.popups()[0].dots(ms(9))), (None, None));
    }

    #[test]
    fn the_senders_timeout_wins_and_zero_means_never() {
        let mut n = Notes::default();
        n.arrive(Note { timeout: Some(ms(10_000)), ..note(1) }, ms(0));
        n.arrive(Note { timeout: Some(ms(0)), ..note(2) }, ms(0));
        n.advance(ms(9_999));
        assert_eq!(up(&n), [1, 2]);
        n.advance(ms(10_000));
        assert_eq!(up(&n), [2]);
        assert_eq!(n.popups()[1].left(ms(10_000)), None);
    }

    #[test]
    fn a_waiting_one_starts_its_life_when_it_shows() {
        let mut n = filled(4);
        n.advance(ms(6000));
        n.advance(ms(6380));
        assert_eq!(up(&n), [4]);
        assert_eq!(n.popups()[0].left(ms(6380)), Some(1.0));
    }

    #[test]
    fn nothing_pops_up_over_the_control_menu() {
        let mut n = filled(4);
        n.arrive(urgent(5), ms(0));
        n.set_menu_open(true, ms(100));
        assert!(up(&n).is_empty());
        n.arrive(urgent(6), ms(200));
        n.advance(ms(1000));
        assert_eq!(n.popups(), []);
        // Closing it brings nothing back: they were on the list.
        n.set_menu_open(false, ms(2000));
        assert_eq!(n.popups(), []);
        assert_eq!(list(&n), [6, 5, 4, 3, 2, 1]);
        n.arrive(note(7), ms(3000));
        assert_eq!(up(&n), [7]);
    }

    #[test]
    fn quiet_lets_only_urgent_ones_through() {
        let mut n = filled(4);
        n.arrive(urgent(5), ms(0));
        n.set_quiet(true);
        assert!(n.quiet());
        n.arrive(note(6), ms(0));
        // What is on screen lives out its time, what waits does not come.
        assert_eq!(up(&n), [1, 2, 3, 5]);
        n.advance(ms(6000));
        n.advance(ms(6380));
        assert_eq!(up(&n), [5]);
        assert_eq!(list(&n), [6, 5, 4, 3, 2, 1]);
    }

    #[test]
    fn a_replacement_takes_the_place_and_starts_its_life_again() {
        let mut n = filled(2);
        n.arrive(Note { title: "new".into(), ..note(1) }, ms(5000));
        assert_eq!(up(&n), [1, 2]);
        assert_eq!((n.popups()[0].note.title.as_str(), n.popups()[0].since), ("new", ms(0)));
        assert_eq!(n.popups()[0].left(ms(5000)), Some(1.0));
        assert_eq!(list(&n), [1, 2]);
        assert_eq!(n.history()[0].title, "new");
    }

    #[test]
    fn a_replacement_under_the_pointer_stays_held() {
        let mut n = filled(1);
        n.point(Some(20.0), ms(100));
        n.arrive(note(1), ms(200));
        assert_eq!(n.next_deadline(ms(200)), None);
    }

    #[test]
    fn replacing_a_waiting_one_keeps_its_turn() {
        let mut n = filled(5);
        n.arrive(Note { title: "new".into(), ..note(4) }, ms(0));
        n.dismiss(1, ms(0));
        n.advance(ms(380));
        assert_eq!(up(&n), [2, 3, 4]);
        assert_eq!(n.popups()[2].note.title, "new");
    }

    #[test]
    fn replacing_an_expired_one_shows_it_again() {
        let mut n = filled(1);
        n.advance(ms(6000));
        n.arrive(note(1), ms(6100));
        assert_eq!(up(&n), [1]);
        assert_eq!(list(&n), [1]);
    }

    fn of(app: &str, id: u32) -> Note {
        Note { app: app.into(), ..note(id) }
    }

    fn counts(n: &Notes) -> Vec<(u32, usize)> {
        n.popups().iter().filter(|p| p.leaving.is_none()).map(|p| (p.note.id, p.count())).collect()
    }

    #[test]
    fn the_same_program_again_goes_into_its_card_and_the_list_keeps_all() {
        let mut n = Notes::default();
        n.arrive(of("chat", 1), ms(0));
        n.arrive(of("mail", 2), ms(0));
        n.arrive(of("chat", 3), ms(5000));
        assert_eq!(counts(&n), [(3, 2), (2, 1)], "in its place, with the last text");
        assert_eq!(n.popups()[0].left(ms(5000)), Some(1.0), "its time starts over");
        assert_eq!((n.popups()[0].since, n.popups()[0].said), (ms(0), ms(5000)));
        assert_eq!(list(&n), [3, 2, 1]);
        assert_eq!(n.popups().iter().map(|p| p.nth).collect::<Vec<_>>(), [1, 2], "its paint stays what it was");
        // One of them again, by its id: another text, not another one.
        n.arrive(of("chat", 1), ms(5100));
        assert_eq!(counts(&n), [(1, 2), (2, 1)]);
        // An urgent one is no part of the calm ones' card, nor the other way round.
        n.arrive(Note { urgent: true, ..of("chat", 4) }, ms(5200));
        n.arrive(Note { urgent: true, ..of("chat", 5) }, ms(5200));
        assert_eq!(counts(&n), [(1, 2), (2, 1), (5, 2)]);
        // A card that is leaving takes no more.
        n.dismiss(1, ms(5300));
        n.arrive(of("chat", 6), ms(5400));
        assert_eq!(counts(&n), [(2, 1), (5, 2)]);
        n.advance(ms(5700));
        assert_eq!(counts(&n), [(2, 1), (5, 2), (6, 1)]);
    }

    #[test]
    fn the_cross_and_the_title_are_for_the_whole_card_and_a_button_for_the_last_one() {
        let chat = || {
            let mut n = Notes::default();
            let open = |key: &str| Action { key: key.into(), label: "x".into() };
            for id in 1..=3 {
                n.arrive(Note { actions: vec![open(DEFAULT_ACTION), open("reply")], ..of("chat", id) }, ms(0));
            }
            n
        };
        let mut n = chat();
        assert_eq!(n.dismiss(3, ms(10)), [1, 2, 3].map(|id| closed(id, Reason::Dismissed)));
        assert_eq!((n.popups()[0].leaving, n.popups()[0].count(), list(&n)), (Some(ms(10)), 3, vec![]));
        let mut n = chat();
        let opened = n.act(3, DEFAULT_ACTION, ms(10));
        assert_eq!(opened.iter().filter(|s| matches!(s, Signal::Action { .. })).count(), 3);
        assert_eq!((up(&n), list(&n)), (vec![], vec![]));
        let mut n = chat();
        assert_eq!(n.act(3, "reply", ms(10)), [Signal::Action { id: 3, key: "reply".into() }, closed(3, Reason::Dismissed)]);
        assert_eq!((up(&n), list(&n)), (vec![], vec![2, 1]));
    }

    #[test]
    fn a_text_taken_back_shows_the_one_before_it() {
        let mut n = Notes::default();
        for id in 1..=3 {
            n.arrive(of("chat", id), ms(0));
        }
        n.withdraw(3, ms(1000));
        assert_eq!(counts(&n), [(2, 2)]);
        n.withdraw(1, ms(1000));
        assert_eq!(counts(&n), [(2, 1)]);
        n.withdraw(2, ms(1000));
        assert!(up(&n).is_empty());
    }

    #[test]
    fn an_urgent_one_does_not_wait_and_one_that_waits_joins_its_program() {
        let mut n = filled(4);
        n.arrive(urgent(5), ms(0));
        assert_eq!(up(&n), [1, 2, 3, 5]);
        n.arrive(Note { app: "app 4".into(), ..note(6) }, ms(0));
        n.dismiss(1, ms(0));
        n.advance(ms(380));
        assert_eq!(up(&n), [2, 3, 5], "there is still no room for a calm one");
        n.dismiss(2, ms(400));
        n.advance(ms(780));
        assert_eq!(counts(&n), [(3, 1), (5, 1), (6, 2)]);
    }

    #[test]
    fn a_countdown_comes_over_everything_and_stands_alone() {
        let counting = |id| Note { urgent: true, alarm: Some(Alarm::Counts), ..of("battery", id) };
        let mut n = filled(3);
        n.arrive(Note { urgent: true, ..of("battery", 4) }, ms(0));
        n.arrive(counting(5), ms(0));
        assert_eq!(counts(&n)[3..], [(4, 1), (5, 1)]);
        n.set_menu_open(true, ms(100));
        assert_eq!(up(&n), [5]);
        n.clear(ms(200));
        assert_eq!((up(&n), list(&n)), (vec![5], vec![5]), "the battery is not less empty");
        n.arrive(counting(6), ms(1000));
        assert_eq!(up(&n), [5, 6]);
        assert_eq!(n.dismiss(5, ms(1000)), [closed(5, Reason::Dismissed)]);
    }

    #[test]
    fn a_program_that_never_stops_talking_keeps_the_list_short() {
        let mut n = Notes::default();
        for id in 1..=500 {
            n.arrive(of("chat", id), ms(0));
        }
        assert_eq!((n.history().len(), counts(&n)), (200, vec![(500, 200)]));
        for id in 501..=900 {
            n.arrive(urgent(id), ms(0));
        }
        assert_eq!(n.history().len(), 200);
    }

    #[test]
    fn dismissing_removes_it_everywhere_and_tells_the_sender() {
        let mut n = filled(4);
        assert_eq!(n.dismiss(1, ms(0)), [closed(1, Reason::Dismissed)]);
        assert_eq!(n.dismiss(4, ms(0)), [closed(4, Reason::Dismissed)]);
        assert_eq!(n.dismiss(1, ms(0)), []);
        assert_eq!(list(&n), [3, 2]);
        n.advance(ms(380));
        assert_eq!(up(&n), [2, 3]);
    }

    #[test]
    fn the_sender_can_take_its_note_back() {
        let mut n = filled(1);
        assert_eq!(n.withdraw(1, ms(0)), [closed(1, Reason::Withdrawn)]);
        assert_eq!(n.withdraw(9, ms(0)), []);
        assert_eq!((up(&n), list(&n)), (vec![], vec![]));
    }

    #[test]
    fn picking_an_action_reports_it_before_the_note_closes() {
        let mut n = Notes::default();
        n.arrive(with_action(1), ms(0));
        assert_eq!(
            n.act(1, "open", ms(10)),
            [Signal::Action { id: 1, key: "open".into() }, closed(1, Reason::Dismissed)]
        );
        assert_eq!((up(&n), list(&n)), (vec![], vec![]));
        assert_eq!(n.act(1, "open", ms(20)), []);
    }

    #[test]
    fn opening_one_without_a_default_action_only_removes_it() {
        let mut n = Notes::default();
        n.arrive(with_action(1), ms(0));
        assert_eq!(n.act(1, DEFAULT_ACTION, ms(10)), [closed(1, Reason::Dismissed)]);
    }

    #[test]
    fn a_resident_one_stays_on_the_list_after_its_action() {
        let mut n = Notes::default();
        n.arrive(Note { resident: true, ..with_action(1) }, ms(0));
        assert_eq!(n.act(1, "open", ms(10)), [Signal::Action { id: 1, key: "open".into() }]);
        assert_eq!((up(&n), list(&n)), (vec![], vec![1]));
    }

    #[test]
    fn clearing_the_list_closes_everything() {
        let mut n = filled(4);
        assert_eq!(n.clear(ms(0)).len(), 4);
        n.advance(ms(380));
        assert_eq!((n.popups().len(), n.history().len()), (0, 0));
    }

    #[test]
    fn a_full_list_drops_its_oldest_that_is_not_on_screen() {
        let mut n = filled(200);
        assert_eq!(n.arrive(note(900), ms(0)), [closed(4, Reason::Expired)]);
        assert_eq!(n.history().len(), 200);
        assert_eq!(up(&n), [1, 2, 3]);
        n.dismiss(1, ms(0));
        n.advance(ms(380));
        assert_eq!(up(&n), [2, 3, 5]);
    }

    #[test]
    fn the_bell_knows_about_urgent_ones() {
        let mut n = filled(1);
        assert!(!n.any_urgent());
        n.arrive(urgent(2), ms(0));
        assert!(n.any_urgent());
    }

    #[test]
    fn a_countdown_stands_over_the_control_menu_and_after_a_clear() {
        let mut n = filled(1);
        n.arrive(Note { alarm: Some(Alarm::Low), ..urgent(8) }, ms(0));
        n.arrive(Note { alarm: Some(Alarm::Counts), ..urgent(9) }, ms(0));
        n.set_menu_open(true, ms(0));
        n.set_quiet(true);
        n.clear(ms(0));
        assert_eq!((up(&n), list(&n)), (vec![9], vec![9, 8]), "the list has the other one");
        assert_eq!(n.act(9, DEFAULT_ACTION, ms(0)), []);
        n.reword(9, "in 5 s".into());
        assert_eq!((n.popups().last().unwrap().note.card.body.as_slice(), n.history()[0].body.as_str()), (["in 5 s".to_string()].as_slice(), "in 5 s"));
        assert_eq!(n.dismiss(9, ms(0)), [closed(9, Reason::Dismissed)]);
        n.arrive(Note { alarm: Some(Alarm::Firm), ..urgent(9) }, ms(0));
        assert_eq!(n.dismiss(9, ms(0)), []);
        assert_eq!(up(&n), [9]);
    }

    /// Where each card is, whether it is leaving or not.
    fn places(n: &Notes, now: Duration) -> Vec<f32> {
        n.places(now).map(|(_, y)| y).collect()
    }

    #[test]
    fn cards_stand_under_each_other_and_move_up_when_one_has_left() {
        let mut n = filled(3);
        assert_eq!(places(&n, ms(0)), [16.0, 102.0, 188.0]);
        n.dismiss(1, ms(1000));
        n.advance(ms(1379));
        assert_eq!(places(&n, ms(1379)), [16.0, 102.0, 188.0]);
        n.advance(ms(1380));
        // Not a jump: they start where they were.
        assert_eq!(places(&n, ms(1380)), [102.0, 188.0]);
        assert!(places(&n, ms(1420))[0] < 102.0);
        assert_eq!(places(&n, ms(1490)), [16.0, 102.0]);
    }

    #[test]
    fn a_taller_text_moves_the_cards_below_it() {
        let mut n = filled(2);
        let card = CardText { body: vec!["a".into(), "b".into()], ..CardText::default() };
        n.arrive(Note { card, ..note(1) }, ms(100));
        assert_eq!(places(&n, ms(100)), [16.0, 102.0]);
        assert_eq!(places(&n, ms(300)), [16.0, 137.0]);
    }

    #[test]
    fn the_card_under_the_pointer_does_not_age() {
        let mut n = filled(2);
        n.point(Some(120.0), ms(1000));
        n.advance(ms(6000));
        assert_eq!(up(&n), [2]);
        // The first has left, the second moved up from under the pointer.
        n.advance(ms(6380));
        assert_eq!(n.popups()[0].left(ms(6380)), n.popups()[0].left(ms(1000)));
        n.advance(ms(6600));
        let left = n.popups()[0].left(ms(6600));
        n.advance(ms(6700));
        assert!(n.popups()[0].left(ms(6700)) < left);
        n.point(Some(20.0), ms(7000));
        n.point(None, ms(8000));
        assert!(n.next_deadline(ms(8000)).is_some());
    }

    #[test]
    fn a_card_that_comes_under_the_pointer_is_held_from_the_start() {
        let mut n = Notes::default();
        n.arrive(note(1), ms(0));
        n.point(Some(20.0), ms(100));
        n.dismiss(1, ms(100));
        n.arrive(note(2), ms(200));
        assert_eq!(up(&n), [2]);
        n.advance(ms(480));
        n.advance(ms(700));
        let left = n.popups()[0].left(ms(700));
        n.advance(ms(5000));
        assert_eq!(n.popups()[0].left(ms(5000)), left);
    }

    #[test]
    fn a_card_keeps_its_slot_and_a_new_one_takes_a_free_one() {
        let slots = |n: &Notes| n.popups().iter().map(|p| p.slot).collect::<Vec<_>>();
        let mut n = filled(4);
        assert_eq!(slots(&n), [0, 1, 2]);
        n.dismiss(1, ms(0));
        n.advance(ms(380));
        assert_eq!((up(&n), slots(&n)), (vec![2, 3, 4], vec![1, 2, 0]));
    }

    #[test]
    fn closing_halfway_through_opening_never_jumps() {
        let pace = Pace::DESIGN;
        for cut in [0, 10, 60, 130, 300, 500, 900] {
            let mut n = filled(1);
            let before = n.popups()[0].parts(ms(cut), pace);
            n.dismiss(1, ms(cut));
            assert_eq!(before, n.popups()[0].parts(ms(cut), pace), "after {cut} ms");
            assert!(n.popups()[0].moving(ms(cut + 1), pace));
        }
    }

    #[test]
    fn the_text_is_there_before_the_swirl() {
        let n = filled(1);
        let at = |t| n.popups()[0].parts(ms(t), Pace::DESIGN);
        assert_eq!((at(0).text, at(0).frame, at(0).swirl), (1.0, 1.0, 1.0));
        assert_eq!((at(130).text, at(130).rows.as_slice(), at(130).swirl), (0.0, &[0.0; 3][..], 1.0));
        assert_eq!((at(780).frame, at(780).swirl), (0.0, 0.0));
        assert!(!n.popups()[0].moving(ms(780), Pace::DESIGN), "a card that stands asks for no frames");
    }

    #[test]
    fn notes_are_grouped_by_app_and_the_latest_is_on_top() {
        let mut n = Notes::default();
        for (id, app) in [(1, "mail"), (2, "kitty"), (3, "mail"), (4, "zen")] {
            n.arrive(Note { app: app.into(), ..note(id) }, ms(0));
        }
        let seen = |n: &Notes| -> Vec<(String, Vec<u32>, bool)> {
            n.groups().iter().map(|g| (g.app.into(), g.notes.iter().map(|n| n.id).collect(), g.open)).collect()
        };
        assert_eq!(seen(&n), [("zen".into(), vec![4], false), ("mail".into(), vec![3, 1], false), ("kitty".into(), vec![2], false)]);
        assert_eq!(n.cards(), 3);
        n.fold("mail");
        n.fold("nobody");
        assert_eq!(n.cards(), 4);
        assert!(seen(&n)[1].2);
        assert_eq!(n.dismiss_app("mail", ms(0)), [closed(1, Reason::Dismissed), closed(3, Reason::Dismissed)]);
        n.arrive(Note { app: "mail".into(), ..note(5) }, ms(0));
        assert_eq!(seen(&n)[0], ("mail".into(), vec![5], false), "a group that was gone comes back folded");
        n.fold("mail");
        n.fold("mail");
        assert!(!seen(&n)[0].2);
        n.arrive(Note { app: "kitty".into(), urgent: true, ..note(6) }, ms(0));
        n.arrive(Note { app: "mail".into(), ..note(7) }, ms(0));
        assert_eq!(seen(&n).iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), ["kitty", "mail", "zen"], "urgent ones first");
        assert!(Notes::default().groups().is_empty());
    }

    #[test]
    fn copying_gives_the_text_or_the_title_of_one_without() {
        use crate::controls::Order;
        assert_eq!(Note { body: "a < b".into(), ..note(1) }.copy(), Order::Copy("a < b".into()));
        assert_eq!(note(1).copy(), Order::Copy("note 1".into()));
    }

    #[test]
    fn a_note_let_go_early_turns_around_from_where_it_is() {
        let mut n = filled(1);
        n.grab(1, 200.0, ms(1000));
        assert_eq!(n.pulled(1, ms(1000)), 0.0);
        n.pull(140.0);
        assert_eq!((n.pulled(1, ms(1100)), n.pulled(2, ms(1100))), (-60.0, 0.0));
        assert_eq!(n.next_deadline(ms(1100)), None, "it does not age in the hand");
        assert_eq!(n.let_go(ms(1200)), []);
        assert_eq!(n.pulled(1, ms(1200)), -60.0);
        assert!(n.returning(ms(1210)) && n.next_deadline(ms(1210)).is_some());
        // Caught again on its way.
        let there = n.pulled(1, ms(1220));
        assert!(there > -60.0 && there < 0.0);
        n.grab(1, 50.0, ms(1220));
        assert_eq!(n.pulled(1, ms(1220)), there);
        n.pull(50.0 - there);
        assert_eq!(n.pulled(1, ms(1220)), 0.0);
        n.let_go(ms(1300));
        assert!(!n.returning(ms(1500)) && list(&n) == [1]);
        n.pull(500.0);
        assert_eq!(n.pulled(1, ms(1500)), 0.0, "nobody holds it");
    }

    #[test]
    fn a_note_pulled_far_enough_is_dismissed_to_either_side() {
        for x in [DRAG_OUT, -DRAG_OUT] {
            let mut n = filled(2);
            n.grab(1, 0.0, ms(0));
            n.pull(x);
            assert_eq!(n.let_go(ms(10)), [], "not further than the threshold");
            n.grab(1, 0.0, ms(500));
            n.pull(x * 1.1);
            assert_eq!(n.let_go(ms(500)), [closed(1, Reason::Dismissed)]);
            assert_eq!(n.pulled(1, ms(700)), x * 1.1, "its card leaves from there");
            n.advance(ms(880));
            n.arrive(note(1), ms(900));
            assert_eq!(n.pulled(1, ms(900)), 0.0);
        }
        let mut n = filled(1);
        n.grab(9, 0.0, ms(0));
        n.pull(500.0);
        assert_eq!(n.let_go(ms(0)), []);
        // Its sender took it back meanwhile.
        n.grab(1, 0.0, ms(0));
        n.pull(500.0);
        n.withdraw(1, ms(0));
        assert_eq!(n.let_go(ms(0)), []);
    }

    #[test]
    fn the_history_of_before_goes_under_what_came_since() {
        let mut n = filled(2);
        let was = n.changes();
        n.restore((0..200).map(|i| note(1000 + i)).collect());
        assert_eq!((n.changes(), n.history().len(), up(&n)), (was, 200, vec![1, 2]));
        assert_eq!(list(&n)[..3], [2, 1, 1000]);
        n.dismiss(1000, ms(0));
        assert_ne!(n.changes(), was);
        let was = n.changes();
        n.advance(ms(6000));
        assert_eq!(n.changes(), was, "a card that leaves changes nothing on the list");
    }

    #[test]
    fn a_pointer_that_was_over_the_last_card_is_forgotten_with_it() {
        let mut n = filled(1);
        n.point(Some(20.0), ms(100));
        n.dismiss(1, ms(100));
        n.advance(ms(480));
        n.arrive(note(2), ms(1000));
        assert!(n.next_deadline(ms(1000)).is_some(), "the surface was gone, so nobody said the pointer left");
    }
}
