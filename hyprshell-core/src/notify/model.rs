//! Which notes pop up, for how long, and what the control menu lists. Reads
//! no clock: `now` is the shell's own time, as for [`crate::motion::Tween`].

use std::collections::VecDeque;
use std::time::Duration;

use super::{Note, Reason, Signal, card};
use crate::config::Config;
use crate::motion::{FAST, Pace, Tween};
use crate::theme::motion::NOTIFICATION_LIFE;

/// The row of dots under a note that has a life, when it is full.
pub const DOTS: u32 = 42;
/// The list never grows past this: any program can add to it.
pub const HISTORY: usize = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limits {
    /// At most this many cards on screen, those that are leaving included.
    pub max: usize,
    pub life: Duration,
    pub pace: Pace,
}

impl Limits {
    pub fn of(config: &Config) -> Self {
        let n = &config.notifications;
        Self { max: n.max as usize, life: Duration::from_millis(n.life_ms.into()), pace: config.motion.pace() }
    }

    /// How long a card takes to leave. It keeps its place until then.
    fn leave(&self) -> Duration {
        Duration::from_millis(self.pace.control(100).max(self.pace.decor(380)))
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self { max: 3, life: Duration::from_millis(NOTIFICATION_LIFE), pace: Pace::DESIGN }
    }
}

/// A card on screen.
#[derive(Clone, PartialEq, Debug)]
pub struct Popup {
    pub note: Note,
    /// When it came on screen: its motion in starts here.
    pub since: Duration,
    /// When it began to leave: its motion out starts here, and it takes no
    /// more input.
    pub leaving: Option<Duration>,
    /// Its own among the cards on screen, for as long as it is there.
    pub slot: usize,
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
    /// Ids that wait for a slot, all of them in `history`.
    waiting: VecDeque<u32>,
    quiet: bool,
    menu_open: bool,
    /// How far down the pointer is, while it is over the cards.
    pointer: Option<f32>,
}

impl Notes {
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

    fn live(&mut self, id: u32) -> Option<&mut Popup> {
        self.popups.iter_mut().find(|p| p.note.id == id && p.leaving.is_none())
    }

    /// A new note, or a new text for one with the same id.
    pub fn arrive(&mut self, note: Note, now: Duration) -> Vec<Signal> {
        let (id, life) = (note.id, self.limits.life);
        let shows = !self.menu_open && (!self.quiet || note.urgent);
        self.history.retain(|n| n.id != id);
        self.history.insert(0, note.clone());
        if let Some(at) = self.popups.iter().position(|p| p.note.id == id && p.leaving.is_none()) {
            let popup = &mut self.popups[at];
            let held = popup.life.is_some_and(|l| l.running.is_none());
            let shorter = popup.note.card_height() - note.card_height();
            popup.life = Life::of(&note, life, (!held).then_some(now));
            popup.note = note;
            if shorter != 0.0 {
                self.move_up(at + 1, shorter, now);
            }
        } else if !shows {
            self.waiting.retain(|w| *w != id);
        } else if !self.waiting.contains(&id) {
            self.waiting.push_back(id);
        }
        self.advance(now);

        let mut signals = Vec::new();
        if self.history.len() > HISTORY
            && let Some(oldest) =
                self.history.iter().rev().map(|n| n.id).find(|&id| !self.popups.iter().any(|p| p.note.id == id))
        {
            signals = self.end(oldest, Reason::Expired, now);
        }
        signals
    }

    /// The sender closed its own note: `CloseNotification`.
    pub fn withdraw(&mut self, id: u32, now: Duration) -> Vec<Signal> {
        self.end(id, Reason::Withdrawn, now)
    }

    /// The cross, on a card or in the list.
    pub fn dismiss(&mut self, id: u32, now: Duration) -> Vec<Signal> {
        self.end(id, Reason::Dismissed, now)
    }

    /// A button's `key`, or [`super::DEFAULT_ACTION`] for a click on the title. The
    /// note is dealt with then, unless its sender asked to keep it.
    pub fn act(&mut self, id: u32, key: &str, now: Duration) -> Vec<Signal> {
        let Some(note) = self.history.iter().find(|n| n.id == id) else { return Vec::new() };
        let resident = note.resident;
        let mut signals = Vec::new();
        if note.actions.iter().any(|a| a.key == key) {
            signals.push(Signal::Action { id, key: key.into() });
        }
        if resident {
            self.waiting.retain(|w| *w != id);
            if let Some(popup) = self.live(id) {
                popup.leave(now);
            }
            self.advance(now);
        } else {
            signals.extend(self.end(id, Reason::Dismissed, now));
        }
        signals
    }

    /// Clear all.
    pub fn clear(&mut self, now: Duration) -> Vec<Signal> {
        self.drop_popups(now);
        self.history.drain(..).map(|n| Signal::Closed { id: n.id, reason: Reason::Dismissed }).collect()
    }

    fn end(&mut self, id: u32, reason: Reason, now: Duration) -> Vec<Signal> {
        let Some(at) = self.history.iter().position(|n| n.id == id) else { return Vec::new() };
        self.history.remove(at);
        self.waiting.retain(|w| *w != id);
        if let Some(popup) = self.live(id) {
            popup.leave(now);
        }
        self.advance(now);
        vec![Signal::Closed { id, reason }]
    }

    fn drop_popups(&mut self, now: Duration) {
        self.waiting.clear();
        self.popups.iter_mut().for_each(|p| p.leave(now));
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
        for (i, popup) in self.popups.iter_mut().enumerate().filter(|(_, p)| p.leaving.is_none()) {
            if let Some(life) = &mut popup.life {
                life.hold(under == Some(i), now);
            }
        }
    }

    /// Opening the control menu sends every card away: it lists them all.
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
        while self.popups.len() < self.limits.max
            && let Some(id) = self.waiting.pop_front()
        {
            if let Some(note) = self.history.iter().find(|n| n.id == id).cloned() {
                let life = Life::of(&note, self.limits.life, Some(now));
                let slot = (0..).find(|s| !self.popups.iter().any(|p| p.slot == *s)).unwrap_or_default();
                self.popups.push(Popup { note, since: now, leaving: None, slot, shift: Tween::still(0.0), life });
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
    use crate::notify::{Action, CardText, DEFAULT_ACTION};

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn note(id: u32) -> Note {
        Note {
            id,
            app: "kitty".into(),
            time: chrono::DateTime::UNIX_EPOCH.into(),
            title: format!("note {id}"),
            body: String::new(),
            urgent: false,
            actions: vec![],
            resident: false,
            timeout: None,
            icon: None,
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
        assert_eq!(up(&n), [1, 2, 3]);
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
        let mut n = filled(HISTORY as u32);
        assert_eq!(n.arrive(note(900), ms(0)), [closed(4, Reason::Expired)]);
        assert_eq!(n.history().len(), HISTORY);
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
    fn a_pointer_that_was_over_the_last_card_is_forgotten_with_it() {
        let mut n = filled(1);
        n.point(Some(20.0), ms(100));
        n.dismiss(1, ms(100));
        n.advance(ms(480));
        n.arrive(note(2), ms(1000));
        assert!(n.next_deadline(ms(1000)).is_some(), "the surface was gone, so nobody said the pointer left");
    }
}
