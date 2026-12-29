//! The permission card: when it comes and goes, where each of its parts is,
//! and the row of shapes that stands for what is typed. What it says is
//! [`super::Polkit`]'s.
//!
//! As everywhere, a part is a number that is 1 away and 0 home, and it turns
//! around from where it is. The times are `permission` in `motion.json`.

use super::{Event, Hand, Order, PolkitView};
use crate::config::SwirlMode;
use crate::motion::{EASE, FAST, OUT, Pace, SHUT, SLOW, Tween};
use crate::shapes::{Row, ShapeView};
use crate::state::{Keys, State};
use crate::theme::Palette;
use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

/// The last part to leave has left after this.
const CLOSE_MS: u64 = 260;
/// How many of its own heights a plate leaves above its place.
const OFF: f32 = 1.8;
/// Without a key for this long, what was begun for a withdrawn request is over.
const PAUSE: Duration = Duration::from_secs(1);

/// Where the parts are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Parts<T = f32> {
    /// What dims the screen: 1 is unseen.
    pub scrim: T,
    /// The frame and the two plates under it, in their own heights above
    /// their places. They leave to 1.8.
    pub frame: T,
    pub wish: T,
    pub answer: T,
    /// The paint, covered from its right end; and from its left on the way out.
    pub paint: T,
    pub over: T,
    /// The program's name: 1 is unseen.
    pub title: T,
    /// Field, `cancel` and `allow`: 1 is unseen and 14px above.
    pub field: T,
    pub cancel: T,
    pub allow: T,
}

impl<T: Copy> Parts<T> {
    fn all(&self) -> [T; 10] {
        [self.scrim, self.frame, self.wish, self.answer, self.paint, self.over, self.title, self.field, self.cancel, self.allow]
    }
}

/// The card. It exists while it is open and for as long as it takes to leave.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub output: String,
    pub open: bool,
    /// When the last part has left, once it was told to close.
    gone_at: Duration,
    parts: Parts<Tween>,
    row: Row,
    /// What it says. It stays as it was while the card leaves.
    says: PolkitView,
}

/// The card on its monitor.
#[derive(Clone, PartialEq, Debug)]
pub struct AuthView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed. The window adds its own seed.
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    /// False once it leaves: it must hold neither the keyboard nor the pointer.
    pub open: bool,
    pub parts: Parts,
    pub says: PolkitView,
    /// The row, and the shapes that break up in a layer nothing moves.
    pub shapes: Vec<ShapeView>,
    pub broken: Vec<ShapeView>,
}

impl Card {
    fn opening(output: &str, set: Vec<&'static str>, now: Duration, pace: Pace) -> Card {
        let away = Tween::still(1.0);
        let home = Tween::still(0.0);
        let parts =
            Parts { scrim: away, frame: away, wish: away, answer: away, paint: away, over: home, title: away, field: away, cancel: away, allow: away };
        // A new `RandomState` has new keys: chance enough for the shapes.
        let row = Row::new(pace, RandomState::new().hash_one(0), set);
        let mut card = Card { output: output.into(), open: false, gone_at: now, parts, row, says: PolkitView::default() };
        card.open(now, pace);
        card
    }

    /// Open, from wherever the parts are.
    fn open(&mut self, now: Duration, pace: Pace) {
        self.open = true;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        let p = &mut self.parts;
        p.scrim.retarget(0.0, now, 0, d(320), EASE);
        p.frame.retarget(0.0, now, 0, c(90), FAST);
        p.paint.retarget(0.0, now, d(140), d(560), SLOW);
        p.over.retarget(0.0, now, d(140), d(560), SLOW);
        p.title.retarget(0.0, now, d(260), d(320), EASE);
        p.wish.retarget(0.0, now, c(30), c(130), FAST);
        p.answer.retarget(0.0, now, c(70), c(130), FAST);
        p.field.retarget(0.0, now, c(48), c(90), FAST);
        p.cancel.retarget(0.0, now, c(64), c(90), FAST);
        p.allow.retarget(0.0, now, c(80), c(90), FAST);
    }

    /// Close, the password first. The name and what is on the plates keep
    /// their places and leave with them.
    fn close(&mut self, now: Duration, pace: Pace) {
        self.open = false;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        self.gone_at = now + Duration::from_millis(c(CLOSE_MS).max(d(CLOSE_MS)));
        self.row.wipe(now);
        let p = &mut self.parts;
        p.scrim.retarget(1.0, now, 0, d(260), EASE);
        p.over.retarget(1.0, now, 0, d(200), SHUT);
        p.answer.retarget(OFF, now, 0, c(90), OUT);
        p.wish.retarget(OFF, now, c(60), c(90), OUT);
        p.frame.retarget(OFF, now, c(140), c(120), OUT);
        // Whatever of the rest was still arriving stops where it is.
        for part in [&mut p.paint, &mut p.title, &mut p.field, &mut p.cancel, &mut p.allow] {
            *part = Tween::still(part.value(now));
        }
    }

    /// What is asked changed: the shapes follow what is typed.
    fn follow(&mut self, says: PolkitView, now: Duration) {
        if says.checking {
            self.row.hold(now);
        } else {
            // The check is over, another request came, or ctrl u.
            if self.row.held() || says.typed == 0 && self.row.len() > 1 {
                self.row.wipe(now);
            }
            while self.row.len() < says.typed {
                self.row.push(now);
            }
            while self.row.len() > says.typed {
                self.row.pop();
            }
        }
        self.says = says;
    }

    pub fn advance(&mut self, now: Duration) {
        self.row.advance(now);
    }

    /// Gone: closed, and every part has left.
    pub fn gone(&self, now: Duration) -> bool {
        !self.open && now >= self.gone_at
    }

    /// Something is still on its way.
    pub fn running(&self, now: Duration) -> bool {
        if !self.open {
            return !self.gone(now);
        }
        self.parts.all().iter().any(|t| t.running(now))
    }

    /// When a shape has its next held frame.
    pub fn wake(&self, now: Duration) -> Option<Duration> {
        self.row.wake(now)
    }

    pub fn view(&self, palette: Palette, swirl: SwirlMode, phase: f32, size: (u32, u32), now: Duration) -> AuthView {
        let p = &self.parts;
        let at = |t: &Tween| t.value(now);
        AuthView {
            output: self.output.clone(),
            palette,
            swirl,
            phase,
            size,
            open: self.open,
            parts: Parts {
                scrim: at(&p.scrim),
                frame: at(&p.frame),
                wish: at(&p.wish),
                answer: at(&p.answer),
                paint: at(&p.paint),
                over: at(&p.over),
                title: at(&p.title),
                field: at(&p.field),
                cancel: at(&p.cancel),
                allow: at(&p.allow),
            },
            says: self.says.clone(),
            shapes: self.row.view(now),
            broken: self.row.broken(now),
        }
    }
}

impl State {
    /// What polkit or a helper said. `focused`: the monitor for a card that
    /// opens; without one, any.
    #[must_use = "polkit waits until it is obeyed"]
    pub fn polkit_take(&mut self, event: Event, focused: Option<&str>) -> Vec<Order> {
        let withdrawn = matches!(event, Event::Withdrawn(_));
        let orders = self.polkit.take(event);
        if withdrawn && orders.contains(&Order::Hang) {
            self.auth_deaf = self.now + PAUSE;
        }
        self.show_auth(focused);
        orders
    }

    /// A hand on the card. A card that leaves takes none.
    #[must_use = "polkit waits until it is obeyed"]
    pub fn polkit_hand(&mut self, hand: Hand) -> Vec<Order> {
        if !self.auth_open() {
            return Vec::new();
        }
        // The hand still types for the request that was taken back. Until it
        // pauses or says enter, nothing of it is for the next one.
        if self.now < self.auth_deaf && matches!(hand, Hand::Text(_) | Hand::Backspace | Hand::Clear | Hand::Submit) {
            self.auth_deaf = if hand == Hand::Submit { self.now } else { self.now + PAUSE };
            return Vec::new();
        }
        let orders = self.polkit.hand(hand);
        self.show_auth(None);
        orders
    }

    /// The agent is gone, and every request with it.
    pub fn polkit_lost(&mut self) {
        self.polkit.lost();
        self.show_auth(None);
    }

    pub fn auth_open(&self) -> bool {
        self.auth.as_ref().is_some_and(|c| c.open)
    }

    /// The card is there while something is asked. Also over a hidden shell:
    /// the program that asked waits.
    pub(crate) fn show_auth(&mut self, focused: Option<&str>) {
        let (now, pace) = (self.now, self.config.motion.pace());
        let Some(says) = self.polkit.view() else {
            if let Some(card) = self.auth.as_mut().filter(|c| c.open) {
                card.close(now, pace);
            }
            return;
        };
        if !self.auth_open() {
            match self.auth.take_if(|c| !c.gone(now)) {
                Some(mut card) => {
                    card.open(now, pace);
                    self.auth = Some(card);
                }
                None => {
                    let output = focused.filter(|name| self.monitors.contains_key(*name)).map(String::from).or_else(|| self.monitors.keys().next().cloned());
                    // It opens on the first monitor that comes.
                    let Some(output) = output else { return };
                    self.auth = Some(Card::opening(&output, self.config.lock.shapes.names(), now, pace));
                }
            }
            self.take_keyboard(Keys::Auth);
        }
        if let Some(card) = &mut self.auth {
            card.follow(says, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Identity, Line, Outcome, Request};
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::little::Secret;
    use crate::shapes::Glitch;
    use crate::side::Side;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn state() -> State {
        let mut s = State::new(Config::default(), ClockTime::hms(10, 9, 30), chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap());
        s.monitor_added("DP-2", (2560, 1440));
        s.monitor_added("DP-3", (3440, 1440));
        s
    }

    fn begin(cookie: &str) -> Event {
        let ada = Identity { uid: 1000, name: "ada".into() };
        Event::Begin(Request { cookie: Secret(cookie.into()), message: "Do it?".into(), identities: vec![ada], ..Default::default() })
    }

    fn asks(round: u32) -> Event {
        Event::Said(round, Line::Prompt { text: "Password: ".into(), echo: false })
    }

    /// A card that stands on DP-3.
    fn asked() -> State {
        let mut s = state();
        assert_eq!(s.polkit_take(begin("c1"), Some("DP-3")).len(), 1);
        let _ = s.polkit_take(asks(1), None);
        s.advance(ms(2000));
        s
    }

    fn types(s: &mut State, text: &str) {
        for letter in text.chars() {
            assert_eq!(s.polkit_hand(Hand::Text(Secret(letter.into()))), []);
        }
    }

    fn card(s: &State) -> AuthView {
        s.view_model().auth.expect("a card")
    }

    #[test]
    fn a_request_opens_the_card_on_the_monitor_in_use_and_its_end_closes_it() {
        let mut s = state();
        assert_eq!(s.view_model().auth, None);
        let _ = s.polkit_take(begin("c1"), Some("DP-3"));
        let v = card(&s);
        assert_eq!((v.output.as_str(), v.size, v.open, v.says.want.as_str()), ("DP-3", (3440, 1440), true, "do it?"));
        assert_eq!(v.parts.all(), [1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
        assert!(s.view_model().motion);
        s.advance(ms(2000));
        assert_eq!(card(&s).parts.all(), [0.0; 10]);
        assert!(!s.view_model().motion, "a card that stands asks for no frame");
        assert_eq!(s.view_model().wake, None);
        let ends = s.polkit_take(Event::Withdrawn(Secret("c1".into())), None);
        assert_eq!(ends, [Order::Hang, Order::Reply { cookie: Secret("c1".into()), how: Outcome::Cancelled }]);
        assert!(!card(&s).open);
        assert_eq!(card(&s).says.want, "do it?", "it leaves with what it said");
        s.advance(ms(2259));
        assert!(card(&s).parts.frame > 1.0);
        s.advance(ms(2260));
        assert_eq!(s.view_model().auth, None);
    }

    #[test]
    fn the_parts_come_and_go_as_the_design_has_them() {
        let mut s = state();
        let _ = s.polkit_take(begin("c1"), None);
        // Frame, wish and answer drop in one after the other; the field takes
        // keys from the first of them.
        s.advance(ms(90));
        let p = card(&s).parts;
        assert_eq!((p.frame, p.wish > 0.0, p.answer > p.wish, p.paint), (0.0, true, true, 1.0));
        s.advance(ms(200));
        let p = card(&s).parts;
        assert_eq!([p.wish, p.answer, p.field, p.cancel, p.allow], [0.0; 5]);
        assert!(p.paint < 1.0 && p.title == 1.0);
        // They leave the other way round.
        s.advance(ms(1000));
        let _ = s.polkit_hand(Hand::Cancel);
        s.advance(ms(1090));
        let p = card(&s).parts;
        assert_eq!((p.answer, p.wish < OFF, p.frame), (OFF, true, 0.0));
        s.advance(ms(1200));
        assert_eq!((card(&s).parts.wish, card(&s).parts.over), (OFF, 1.0));
    }

    #[test]
    fn a_request_that_comes_while_the_card_leaves_turns_it_around() {
        let mut s = asked();
        let _ = s.polkit_hand(Hand::Cancel);
        s.advance(ms(2150));
        let before = card(&s).parts;
        assert!(before.frame > 0.0 && before.answer > 1.0);
        let _ = s.polkit_take(begin("c2"), Some("DP-2"));
        assert_eq!((card(&s).parts, card(&s).output.as_str()), (before, "DP-3"));
        s.advance(ms(3000));
        assert_eq!(card(&s).parts.all(), [0.0; 10]);
    }

    #[test]
    fn each_letter_is_a_shape_that_lands_torn_and_none_of_them_is_in_the_view() {
        let mut s = asked();
        types(&mut s, "hunter2");
        let v = card(&s);
        assert_eq!((v.shapes.len(), v.says.typed), (7, 7));
        assert!(v.shapes.iter().all(|shape| shape.glitch != Glitch::WHOLE));
        assert_eq!(s.view_model().wake, Some(ms(2052)));
        s.advance(ms(2200));
        assert!(card(&s).shapes.iter().all(|shape| shape.glitch == Glitch::WHOLE));
        assert_eq!(s.view_model().wake, None);
        let _ = s.polkit_hand(Hand::Backspace);
        assert_eq!((card(&s).shapes.len(), card(&s).broken.len()), (6, 0), "one letter goes at once");
        let printed = format!("{s:?} {:?} {:?}", s.view_model(), Hand::Text(Secret("hunter2".into())));
        assert!(!printed.contains("hunter"), "what is typed was printed");
        let _ = s.polkit_hand(Hand::Clear);
        assert_eq!((card(&s).shapes.len(), card(&s).broken.len()), (0, 6), "all of them break up");
    }

    #[test]
    fn the_shapes_shiver_while_it_is_checked_and_break_up_when_it_was_wrong() {
        let mut s = asked();
        types(&mut s, "wrong");
        s.advance(ms(2500));
        assert_eq!(s.polkit_hand(Hand::Submit), [Order::Answer(Secret("wrong".into()))]);
        let v = card(&s);
        assert_eq!((v.shapes.len(), v.says.checking), (5, true));
        assert!(v.shapes.iter().all(|shape| shape.glitch != Glitch::WHOLE));
        s.advance(ms(3000));
        assert_eq!(s.polkit_take(Event::Said(1, Line::Failure), None).len(), 1);
        let v = card(&s);
        assert_eq!((v.shapes.len(), v.broken.len(), v.says.warn.as_str(), v.open), (0, 5, "wrong password, 2 tries left", true));
        s.advance(ms(3120));
        assert_eq!(card(&s).broken, []);
    }

    #[test]
    fn the_next_request_swaps_in_place_with_an_empty_field() {
        let mut s = asked();
        types(&mut s, "a");
        let _ = s.polkit_take(begin("c2"), Some("DP-2"));
        assert_eq!((card(&s).says.waiting, card(&s).shapes.len()), (1, 1));
        let _ = s.polkit_hand(Hand::Cancel);
        let v = card(&s);
        assert_eq!((v.open, v.output.as_str(), v.says.waiting, v.shapes.len()), (true, "DP-3", 0, 0));
        assert_eq!(v.parts.all(), [0.0; 10]);
    }

    #[test]
    fn the_card_has_the_keyboard_for_itself() {
        let mut s = state();
        s.open_side(Side::Left, "DP-2");
        let _ = s.polkit_take(begin("c1"), Some("DP-3"));
        assert!(!s.side_open(Side::Left));
        let focused = crate::hypr::Monitor { name: "DP-2".into(), focused: true, ..Default::default() };
        s.open_run(&[focused.clone()], &[]);
        s.open_side(Side::Left, "DP-2");
        s.open_side(Side::Right, "DP-2");
        s.open_quit("DP-2");
        s.open_game("DP-2");
        s.open_wall_menu("DP-2");
        assert!(!s.wall_menu_open());
        assert!(s.run.is_none() && !s.side_open(Side::Left) && !s.side_open(Side::Right) && !s.quit_open() && !s.game_open());
        let _ = s.polkit_hand(Hand::Cancel);
        assert_eq!(s.polkit_hand(Hand::Text(Secret("x".into()))), []);
        s.open_quit("DP-2");
        assert!(s.quit_open(), "a card that leaves is in nobody's way");
    }

    #[test]
    fn a_card_outlives_a_hidden_shell_and_its_monitor() {
        let mut s = asked();
        s.toggle();
        assert!(card(&s).open);
        s.monitor_removed("DP-3");
        assert_eq!(card(&s).output, "DP-2");
        s.monitor_removed("DP-2");
        assert_eq!(s.view_model().auth, None);
        s.monitor_added("DP-4", (1920, 1080));
        assert_eq!(card(&s).output, "DP-4");
        s.polkit_lost();
        assert!(!card(&s).open);
        // One that comes over a hidden shell is asked too.
        s.advance(ms(9000));
        let _ = s.polkit_take(begin("c2"), None);
        assert!(card(&s).open && !s.visible);
    }

    #[test]
    fn without_motion_it_is_there_and_gone_at_once() {
        let mut s = state();
        (s.config.motion.controls_ms, s.config.motion.decor_ms) = (0, 0);
        let _ = s.polkit_take(begin("c1"), None);
        assert_eq!(card(&s).parts.all(), [0.0; 10]);
        types(&mut s, "abc");
        assert!(card(&s).shapes.iter().all(|shape| shape.glitch == Glitch::WHOLE));
        let _ = s.polkit_hand(Hand::Cancel);
        assert_eq!(s.view_model().auth, None);
    }

    #[test]
    fn a_press_on_the_bar_pins_nothing_over_the_card() {
        use crate::readout::{Cell, Touch};
        use crate::vitals::{Reading, Vital};
        let mut s = asked();
        s.vitals = vec![Reading::new(Vital::Cpu, Some(10.0), false)];
        for touch in [Touch::Press, Touch::Press, Touch::Enter, Touch::Press] {
            s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), touch, 0.0);
            assert!(s.auth_open() && s.readout.as_ref().is_some_and(|r| !r.pinned), "{touch:?}");
        }
    }

    #[test]
    fn what_was_begun_for_a_request_never_answers_another() {
        let gone = |cookie: &str| Event::Withdrawn(Secret(cookie.into()));
        let begun = |typed: &str| {
            let mut s = asked();
            let _ = s.polkit_take(begin("c2"), None);
            types(&mut s, typed);
            let _ = s.polkit_take(gone("c1"), None);
            let _ = s.polkit_take(asks(2), None);
            s
        };
        let sends = |s: &mut State| s.polkit_hand(Hand::Submit).len();
        // The rest of it goes nowhere, and neither does its enter; nor does
        // one that was about to be typed.
        for (typed, rest) in [("hunt", "er2"), ("", "hunter2")] {
            let mut s = begun(typed);
            types(&mut s, rest);
            assert_eq!((card(&s).says.typed, sends(&mut s)), (0, 0));
            // After that enter it is about the one on screen.
            types(&mut s, "hunter2");
            assert_eq!(s.polkit_hand(Hand::Submit), [Order::Answer(Secret("hunter2".into()))]);
        }
        // So it is after a second without a key.
        let mut s = begun("hunt");
        for at in [2900, 3800] {
            s.advance(ms(at));
            types(&mut s, "e");
        }
        s.advance(ms(4900));
        types(&mut s, "ab");
        assert_eq!(card(&s).says.typed, 2);
        // Also when the other one comes only then; and esc works at once.
        let mut s = asked();
        types(&mut s, "hunt");
        let _ = s.polkit_take(gone("c1"), None);
        s.advance(ms(2100));
        let _ = s.polkit_take(begin("c2"), None);
        types(&mut s, "er2");
        assert_eq!((card(&s).says.typed, sends(&mut s)), (0, 0));
        types(&mut s, "x");
        let _ = s.polkit_hand(Hand::Cancel);
        assert!(!s.auth_open());
        // One that only waited changes nothing.
        let mut s = asked();
        let _ = s.polkit_take(begin("c2"), None);
        types(&mut s, "hunt");
        let _ = s.polkit_take(gone("c2"), None);
        types(&mut s, "er2");
        assert_eq!(card(&s).says.typed, 7);
    }
}
