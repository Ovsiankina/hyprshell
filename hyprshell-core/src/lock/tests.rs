//! The lock's state, driven the way the shell drives it: keys, verdicts, time.

use super::auth::{Outcome, Verdict, verdict};
use super::faillock::{Record, Rules, Tally};
use super::*;
use crate::shapes::{caret, shift};
use crate::config::{Colors, Mode};
use crate::motion::Pace;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn lock() -> Lock {
    let mut lock = Lock::new(ms(0), Pace::DESIGN, 7);
    lock.locked();
    // The emblem stands: nothing but the test's own subject asks for a wake.
    lock.advance(ms(3000));
    lock
}

fn typed(lock: &mut Lock, text: &str, now: Duration) {
    assert!(lock.key(Key::Text(text), now).is_none());
}

fn names(v: &LockView) -> Vec<&'static str> {
    v.shapes.iter().map(|s| s.name).collect()
}

/// Type, press enter, and hand back what goes to the authenticator.
fn submit(lock: &mut Lock, text: &str, now: Duration) -> Password {
    typed(lock, text, now);
    lock.key(Key::Enter, now).expect("a check starts")
}

#[test]
fn keys_count_from_the_first_moment_before_the_field_is_in_sight() {
    let mut l = Lock::new(ms(0), Pace::DESIGN, 7);
    typed(&mut l, "a", ms(0));
    let v = l.view(ms(0));
    assert_eq!(v.shapes.len(), 1);
    assert_eq!(v.parts.plates, [1.0; 3], "the plate is still under the rail");
    assert_eq!(v.parts.column, 1.0);
}

#[test]
fn a_letter_is_a_shape_that_says_nothing_about_the_key() {
    let mut l = lock();
    typed(&mut l, &"a".repeat(200), ms(0));
    let row = names(&l.view(ms(0)));
    assert_eq!(row.len(), 200);
    assert!(row.iter().all(|n| SHAPES.contains(n)));
    for (i, name) in row.iter().enumerate() {
        assert!(!row[i.saturating_sub(8)..i].contains(name), "{name} again within eight at {i}");
    }
    // The same key 200 times is not one shape, and another seed is another row.
    assert!(row.iter().collect::<std::collections::BTreeSet<_>>().len() > 9);
    let mut other = Lock::new(ms(0), Pace::DESIGN, 8);
    typed(&mut other, &"a".repeat(200), ms(0));
    assert_ne!(names(&other.view(ms(0))), row);
    // Another key with the same seed is the same row: the key is not looked at.
    let mut same = Lock::new(ms(0), Pace::DESIGN, 7);
    typed(&mut same, &"z".repeat(200), ms(0));
    assert_eq!(names(&same.view(ms(0))), row);
}

#[test]
fn nothing_that_is_printed_holds_a_letter() {
    let mut l = lock();
    typed(&mut l, "hunter2-ZQX", ms(0));
    for text in [format!("{l:?}"), format!("{:?}", l.view(ms(0)))] {
        assert!(!text.contains("hunter2") && !text.contains("ZQX"), "{text}");
    }
    let password = l.key(Key::Enter, ms(0)).unwrap();
    assert!(!format!("{password:?}").contains("hunter2"));
    assert_eq!(password.expose(), "hunter2-ZQX");
    assert!(!format!("{l:?}").contains("hunter2"));
}

#[test]
fn a_password_is_overwritten_when_it_goes() {
    let mut p = Password::default();
    p.push("correct horse");
    let (at, len) = (p.buffer(), p.expose().len());
    p.pop();
    assert_eq!(p.expose(), "correct hors");
    // The letter that went is no longer in the buffer.
    assert_eq!(unsafe { *at.add(len - 1) }, 0);
    p.wipe();
    assert!(p.expose().is_empty());
    assert!((0..len).all(|i| unsafe { *at.add(i) } == 0), "every byte is zero");
    // It never grows into a new buffer, which would leave the old one behind.
    let mut long = Password::default();
    let at = long.buffer();
    for _ in 0..2000 {
        long.push("x");
    }
    assert_eq!(long.buffer(), at);
    assert_eq!(long.expose().len(), Password::ROOM);
}

#[test]
fn thirteen_fit_then_the_row_shifts() {
    let mut l = lock();
    typed(&mut l, "1234567890123", ms(0));
    let v = l.view(ms(1000));
    let fit = place::place(1920.0, 1080.0, 4, true, true).fit;
    assert_eq!((shift(v.shapes.len(), fit), caret(v.shapes.len(), fit), v.caret), (0.0, 13.0 * 48.0 + 1.0, true));
    assert_eq!(v.shapes[12].x, 12.0 * 48.0);
    typed(&mut l, "45", ms(1000));
    let v = l.view(ms(1000));
    assert_eq!((shift(v.shapes.len(), fit), caret(v.shapes.len(), fit)), (-96.0, 13.0 * 48.0 + 1.0));
    assert_eq!(v.shapes.len(), 15);
}

#[test]
fn backspace_removes_at_once_and_without_the_effect() {
    let mut l = lock();
    typed(&mut l, "abc", ms(0));
    assert!(l.key(Key::Backspace, ms(1000)).is_none());
    let v = l.view(ms(1000));
    assert_eq!(v.shapes.len(), 2);
    assert!(v.broken.is_empty());
    assert!(v.caret);
    for _ in 0..5 {
        l.key(Key::Backspace, ms(1000));
    }
    let v = l.view(ms(1000));
    assert_eq!((v.shapes.len(), v.caret, v.placeholder), (0, true, "password"));
}

#[test]
fn a_shape_lands_torn_in_held_frames() {
    let mut l = lock();
    typed(&mut l, "a", ms(1000));
    let at = |t: u64| l.view(ms(1000 + t)).shapes[0].glitch;
    assert_eq!(at(0), Glitch { red: -9.0, cyan: 8.0, top: 0.10, bottom: 0.58 });
    assert_eq!(at(51), at(0));
    assert_eq!(at(52), Glitch { red: -6.0, cyan: 7.0, top: 0.34, bottom: 0.0 });
    assert_eq!(at(100), Glitch { red: -4.0, cyan: 4.0, top: 0.0, bottom: 0.0 });
    assert_eq!(at(152), Glitch { red: -2.0, cyan: 2.0, top: 0.0, bottom: 0.0 });
    assert_eq!(at(200), Glitch::WHOLE);
    // The shell is woken for each frame and then no more.
    assert_eq!(l.wake(ms(1000)), Some(ms(1052)));
    assert_eq!(l.wake(ms(1152)), Some(ms(1200)));
    assert_eq!(l.wake(ms(1200)), None);
}

#[test]
fn enter_hands_the_password_over_and_keeps_nothing() {
    let mut l = lock();
    assert!(l.key(Key::Enter, ms(0)).is_none(), "nothing typed, nothing asked");
    let password = submit(&mut l, "slate", ms(1000));
    assert_eq!(password.expose(), "slate");
    assert!(l.checking());
    let v = l.view(ms(1000));
    // The shapes stay and shiver, uncut; the caret is gone.
    assert_eq!((v.shapes.len(), v.caret, v.placeholder), (5, false, ""));
    let shiver = |t: u64| l.view(ms(1000 + t)).shapes[4].glitch;
    assert_eq!(shiver(300), Glitch { red: -3.0, cyan: 1.0, top: 0.0, bottom: 0.0 });
    assert_eq!(shiver(0 + 420), Glitch { red: -2.0, cyan: 2.0, top: 0.0, bottom: 0.0 });
    assert_eq!(shiver(139 + 420), Glitch { red: 2.0, cyan: -3.0, top: 0.0, bottom: 0.0 });
    assert_eq!(l.wake(ms(1000 + 420)), Some(ms(1000 + 420 + 139)));
    // One check at a time.
    assert!(l.key(Key::Enter, ms(1100)).is_none());
}

#[test]
fn nothing_is_checked_before_the_compositor_says_locked() {
    let mut l = Lock::new(ms(0), Pace::DESIGN, 7);
    typed(&mut l, "slate", ms(0));
    assert!(l.key(Key::Enter, ms(10)).is_none());
    assert!(!l.checking());
    l.locked();
    assert!(l.key(Key::Enter, ms(20)).is_some());
}

#[test]
fn a_wrong_password_empties_the_field_and_says_how_many_tries_are_left() {
    let mut l = lock();
    submit(&mut l, "nope", ms(1000));
    assert!(!l.verdict(Verdict::Wrong { left: Some(2) }, ms(1700)));
    let v = l.view(ms(1700));
    assert_eq!(v.warn.as_deref(), Some("wrong password, 2 tries left"));
    assert_eq!((v.shapes.len(), v.broken.len(), v.caret, v.placeholder), (0, 4, true, "password"));
    // They break up where they stood, in three held frames, then nothing.
    assert_eq!(v.broken[0].glitch, Glitch { red: -6.0, cyan: 6.0, top: 0.0, bottom: 0.38 });
    assert_eq!(l.view(ms(1741)).broken[0].glitch, Glitch { red: 9.0, cyan: -9.0, top: 0.52, bottom: 0.12 });
    assert_eq!(l.view(ms(1780)).broken[3].glitch, Glitch { red: -12.0, cyan: 12.0, top: 0.22, bottom: 0.66 });
    assert!(l.view(ms(1820)).broken.is_empty());
    // The paint runs backwards for a moment.
    assert!(l.phase(ms(1900)) < l.phase(ms(1700)));
    assert!(l.phase(ms(9000)) > l.phase(ms(8000)));
    // The emblem breaks up and arrives again.
    assert!(l.wake(ms(1700)).is_some());

    // It goes away with the next letter.
    typed(&mut l, "x", ms(5000));
    assert_eq!(l.view(ms(5000)).warn, None);

    for (left, says) in [(Some(1), "wrong password, 1 try left"), (None, "wrong password"), (Some(0), "wrong password")] {
        let mut l = lock();
        submit(&mut l, "nope", ms(0));
        l.verdict(Verdict::Wrong { left }, ms(700));
        assert_eq!(l.view(ms(700)).warn.as_deref(), Some(says));
    }
}

#[test]
fn too_many_tries_count_down_and_the_field_takes_nothing() {
    let mut l = lock();
    submit(&mut l, "nope", ms(1000));
    assert!(!l.verdict(Verdict::LockedOut { secs: Some(75) }, ms(2000)));
    let v = l.view(ms(2000));
    assert_eq!(v.warn.as_deref(), Some("too many tries. again in 1:15"));
    assert_eq!((v.caret, v.placeholder), (false, "wait"));
    typed(&mut l, "abc", ms(3000));
    assert!(l.key(Key::Enter, ms(3000)).is_none());
    assert_eq!(l.view(ms(3000)).shapes.len(), 0);
    assert_eq!(l.view(ms(3000)).warn.as_deref(), Some("too many tries. again in 1:14"));
    assert_eq!(l.view(ms(76_999)).warn.as_deref(), Some("too many tries. again in 0:01"));
    // One wake per second of it, and one at its end.
    l.advance(ms(5000));
    l.advance(ms(9000));
    assert_eq!(l.wake(ms(9000)), Some(ms(10_000)));
    assert_eq!(l.wake(ms(76_500)), Some(ms(77_000)));
    let v = l.view(ms(77_000));
    assert_eq!((v.warn, v.caret, v.placeholder), (None, true, "password"));
    typed(&mut l, "abc", ms(77_000));
    assert_eq!(l.view(ms(77_000)).shapes.len(), 3);

    // The record was cleared meanwhile: the field takes keys at once.
    let mut l = lock();
    submit(&mut l, "nope", ms(1000));
    l.verdict(Verdict::LockedOut { secs: Some(75) }, ms(2000));
    assert!(l.waits());
    l.cleared();
    let v = l.view(ms(3000));
    assert_eq!((v.warn, v.caret, v.placeholder, l.waits()), (None, true, "password", false));
    typed(&mut l, "abc", ms(3000));
    assert_eq!(l.view(ms(3000)).shapes.len(), 3);
    assert!(!l.unlocked(), "it opens nothing");

    // Nothing else that is said goes with it.
    let mut l = lock();
    submit(&mut l, "nope", ms(0));
    l.verdict(Verdict::Wrong { left: Some(2) }, ms(700));
    l.cleared();
    assert_eq!(l.view(ms(700)).warn.as_deref(), Some("wrong password, 2 tries left"));

    // When nobody knows how long: it says so and the field stays usable.
    let mut l = lock();
    submit(&mut l, "nope", ms(0));
    l.verdict(Verdict::LockedOut { secs: None }, ms(700));
    assert_eq!(l.view(ms(700)).warn.as_deref(), Some("too many tries"));
    typed(&mut l, "a", ms(800));
    assert_eq!(l.view(ms(800)).shapes.len(), 1);
}

#[test]
fn a_failure_that_is_not_the_users_says_so() {
    let mut l = lock();
    submit(&mut l, "slate", ms(0));
    assert!(!l.verdict(Verdict::Failed, ms(700)));
    assert_eq!(l.view(ms(700)).warn.as_deref(), Some("could not check the password"));
    assert!(!l.unlocked());
}

#[test]
fn only_the_right_password_unlocks() {
    let mut l = lock();
    // A verdict nobody asked for opens nothing, and nothing leaves before.
    assert!(!l.verdict(Verdict::Right, ms(500)));
    l.leave(ms(500));
    assert!(!l.unlocked() && !l.view(ms(500)).leaving && !l.gone(ms(9000)));
    submit(&mut l, "slate", ms(1000));
    assert!(!l.unlocked());
    assert!(l.verdict(Verdict::Right, ms(1700)));
    assert!(l.unlocked());
    // Until the exit's surface is there, the shapes shiver on.
    assert_eq!((l.view(ms(1700)).shapes.len(), l.view(ms(1700)).leaving), (5, false));
    l.leave(ms(1700));
    let v = l.view(ms(1700));
    assert!(v.leaving);
    assert_eq!((v.shapes.len(), v.broken.len(), v.warn, v.caret, v.placeholder), (0, 5, None, false, ""));
    // The paint leaps: 16 times faster for a moment.
    let rate = (l.phase(ms(1710)) - l.phase(ms(1700))) / 0.01;
    assert!((rate - 0.32 * 17.0).abs() < 0.2, "{rate}");
    // Nothing is taken on the way out.
    typed(&mut l, "abc", ms(1750));
    assert!(l.key(Key::Enter, ms(1750)).is_none());
    assert_eq!(l.view(ms(1750)).shapes.len(), 0);
    assert!(!l.gone(ms(2199)) && l.gone(ms(2200)));
}

#[test]
fn letters_typed_during_a_check_stay_when_it_was_wrong() {
    let mut l = lock();
    submit(&mut l, "nope", ms(1000));
    typed(&mut l, "ab", ms(1200));
    let v = l.view(ms(1200));
    assert_eq!((v.shapes.len(), v.broken.len()), (2, 4), "the old ones break up, the new ones stand");
    assert!(l.key(Key::Enter, ms(1300)).is_none(), "one check at a time");
    l.verdict(Verdict::Wrong { left: Some(2) }, ms(1700));
    let v = l.view(ms(1700));
    assert_eq!((v.shapes.len(), v.warn.is_some()), (2, true));
    assert_eq!(l.key(Key::Enter, ms(1800)).unwrap().expose(), "ab");
}

#[test]
fn escape_clears_the_field_but_not_a_check() {
    let mut l = lock();
    typed(&mut l, "abc", ms(0));
    l.key(Key::Clear, ms(1000));
    let v = l.view(ms(1000));
    assert_eq!((v.shapes.len(), v.broken.len()), (0, 3));
    assert!(l.key(Key::Enter, ms(1000)).is_none());
    submit(&mut l, "abc", ms(2000));
    l.key(Key::Clear, ms(2100));
    assert_eq!(l.view(ms(2100)).shapes.len(), 3);
}

#[test]
fn control_characters_are_not_letters() {
    let mut l = lock();
    typed(&mut l, "\r\u{8}\u{1b}\t\u{7f}", ms(0));
    assert_eq!(l.view(ms(0)).shapes.len(), 0);
    typed(&mut l, "a b", ms(0));
    assert_eq!(l.view(ms(0)).shapes.len(), 3, "a space is a letter");
    assert_eq!(l.key(Key::Enter, ms(0)).unwrap().expose(), "a b");
}

#[test]
fn the_paint_answers_typing_with_the_designs_numbers() {
    let mut l = lock();
    // At rest: 0.32 a second.
    assert!((l.phase(ms(10_000)) - l.phase(ms(9000)) - 0.32).abs() < 1e-4);
    typed(&mut l, "a", ms(10_000));
    assert_eq!(l.boost(ms(10_000)), 3.0);
    assert!((l.boost(ms(10_500)) - 3.0 * (-1.3_f32).exp()).abs() < 1e-5);
    // The design's own loop, in small steps, lands where the closed form does.
    let (mut phase, mut boost, dt) = (l.phase(ms(10_000)), 3.0_f32, 0.001_f32);
    for _ in 0..2000 {
        phase += dt * 0.32 * (1.0 + boost);
        boost *= (-2.6 * dt).exp();
    }
    assert!((l.phase(ms(12_000)) - phase).abs() < 2e-3, "{} {phase}", l.phase(ms(12_000)));
    // A second impulse replaces the first, it does not add to it.
    typed(&mut l, "b", ms(10_100));
    assert_eq!(l.boost(ms(10_100)), 3.0);
}

#[test]
fn every_part_arrives_when_the_design_says() {
    let l = Lock::new(ms(0), Pace::DESIGN, 7);
    let at = |t| l.view(ms(t)).parts;
    // The column falls from 320 for 420.
    assert_eq!((at(320).column, at(740).column), (1.0, 0.0));
    assert!(at(500).column > 0.0 && at(500).column < 1.0);
    // The plates slide out at 380, 400 and 420 for 140 each.
    assert_eq!(at(380).plates, [1.0; 3]);
    assert_eq!(at(520).plates[0], 0.0);
    assert!(at(520).plates[1] > 0.0 && at(540).plates[1] == 0.0 && at(559).plates[2] > 0.0 && at(560).plates[2] == 0.0);
    // Date, clock and four readings: 90 each, as `motion.json` measured them.
    assert_eq!((at(440).top, at(599).top), ([1.0; 6], [0.0; 6]));
    assert!(at(454).top[0] < 1.0 && at(454).top[1] == 1.0 && at(529).top[0] > 0.0 && at(530).top[0] == 0.0);
    assert_eq!((at(509).top[5], at(598).top[5] > 0.0), (1.0, true));
    // What is on the plates.
    assert_eq!((at(411).content, at(556).content), ([1.0; 5], [0.0; 5]));
    assert!(at(412).content[0] < 1.0 && at(425).content[1] == 1.0);
    // The title fades in while the column falls: from 260 for 320.
    assert_eq!((at(260).title, at(580).title), (1.0, 0.0));
    assert!(at(420).title > 0.0 && at(420).title < 1.0);
    // The dot field fades in from 560 for 420, evenly.
    assert_eq!((at(560).field, at(980).field), (1.0, 0.0));
    assert!((at(770).field - 0.5).abs() < 1e-3);
    // The swirls are uncovered from 640 for 460 and from 650 for 620.
    assert_eq!((at(640).swirl_top, at(1100).swirl_top, at(650).swirl_bottom, at(1270).swirl_bottom), (1.0, 0.0, 1.0, 0.0));
    assert_eq!((at(0).part, at(5000).part), (0.0, 0.0));
    // The ground: dots until 640, then one flat sheet.
    assert_eq!(l.view(ms(0)).sheet, Sheet::Dots { t_ms: 0.0 });
    assert_eq!(l.view(ms(639)).sheet, Sheet::Dots { t_ms: 639.0 });
    assert_eq!(l.view(ms(640)).sheet, Sheet::Flat);
    assert!(l.running(ms(1269)) && !l.running(ms(1270)));
    // The emblem: its glitch from 560.
    assert_eq!(l.wake(ms(0)), Some(ms(560)));
}

fn numbers(v: &LockView) -> Vec<f32> {
    let p = v.parts;
    [p.column, p.title, p.field, p.swirl_top, p.swirl_bottom, p.part, p.fade, p.ground].into_iter().chain(p.plates).chain(p.top).chain(p.content).collect()
}

#[test]
fn an_unlock_that_comes_early_turns_everything_around_in_place() {
    for cut in [0, 100, 330, 450, 500, 600, 700, 1000, 3000] {
        let mut l = lock();
        let now = ms(cut);
        submit(&mut l, "slate", ms(0));
        let before = l.view(now);
        assert!(l.verdict(Verdict::Right, now));
        l.leave(now);
        let after = l.view(now);
        assert_eq!(numbers(&before), numbers(&after), "cut at {cut}");
        // Dots that are not full yet stop growing.
        assert_eq!(after.sheet, before.sheet);
        assert_eq!(l.view(now + ms(100)).sheet, before.sheet);
        // The ground leaves from its own place, wherever the column was: it
        // is home until 200, and gone through the top at 500.
        let ground = |t| l.view(now + ms(t)).parts.ground;
        assert_eq!((ground(0), ground(200), ground(500)), (0.0, 0.0, 1.01), "cut at {cut}");
        assert_eq!(l.view(now + ms(500)).parts.column, 1.01);
    }
}

#[test]
fn only_the_shapes_the_config_names_are_drawn() {
    let row = |set: &[&'static str]| {
        let mut l = lock().with_shapes(set.to_vec());
        typed(&mut l, &"a".repeat(60), ms(0));
        names(&l.view(ms(0)))
    };
    // Three names: never the same one within two, and it ends.
    let three = row(&["blob", "hex", "star"]);
    assert_eq!(three.iter().collect::<std::collections::BTreeSet<_>>().len(), 3);
    assert!(three.windows(3).all(|w| w[0] != w[1] && w[1] != w[2] && w[0] != w[2]), "{three:?}");
    assert_eq!(row(&["pill"]), vec!["pill"; 60]);
}

#[test]
fn every_part_leaves_when_the_design_says() {
    let mut l = lock();
    submit(&mut l, "slate", ms(5000));
    l.verdict(Verdict::Right, ms(5900));
    l.leave(ms(6000));
    let at = |t: u64| l.view(ms(6000 + t)).parts;
    // The plates go back under the rail, 30% further than they came from.
    assert_eq!((at(0).plates, at(100).plates), ([0.0; 3], [1.3; 3]));
    // Clock, date, readings and the dot field fade in 80.
    assert_eq!((at(0).fade, at(80).fade), (0.0, 1.0));
    // The ground closes in to the column in 140.
    assert_eq!((at(0).part, at(140).part), (0.0, 1.0));
    assert_eq!((at(220).swirl_top, at(300).swirl_bottom), (1.0, 1.0));
    assert!(at(219).swirl_top < 1.0 && at(299).swirl_bottom < 1.0);
    // The column waits 200, then leaves through the top in 300, a little further than its height.
    assert_eq!((at(200).column, at(500).column), (0.0, 1.01));
    assert!(!l.gone(ms(6499)) && l.gone(ms(6500)));
    assert!(l.running(ms(6499)) && !l.running(ms(6500)));
}

#[test]
fn without_motion_everything_is_there_at_once() {
    let still = Pace { controls: 0.0, decor: 0.0 };
    let mut l = Lock::new(ms(0), still, 7);
    l.locked();
    let v = l.view(ms(0));
    assert!(numbers(&v).iter().all(|n| *n == 0.0));
    assert_eq!(v.sheet, Sheet::Flat);
    assert!(!l.running(ms(0)));
    // The shapes appear whole and the paint stands still.
    typed(&mut l, "ab", ms(100));
    assert!(l.view(ms(100)).shapes.iter().all(|s| s.glitch == Glitch::WHOLE));
    assert_eq!(l.phase(ms(100)), l.phase(ms(90_000)));
    let _ = l.key(Key::Enter, ms(200)).unwrap();
    assert!(l.view(ms(300)).shapes.iter().all(|s| s.glitch == Glitch::WHOLE));
    assert_eq!(l.wake(ms(300)), None);
    assert!(l.verdict(Verdict::Right, ms(900)));
    l.leave(ms(900));
    assert!(l.view(ms(900)).broken.is_empty());
    assert!(l.gone(ms(900)));
}

#[test]
fn the_pace_stretches_every_time() {
    let l = Lock::new(ms(0), Pace { controls: 6.0, decor: 6.0 }, 7);
    assert_eq!(l.view(ms(6 * 320)).parts.column, 1.0);
    assert_eq!(l.view(ms(6 * 740)).parts.column, 0.0);
    assert_eq!(l.view(ms(6 * 520)).parts.plates[0], 0.0);
    assert_eq!(l.view(ms(3000)).sheet, Sheet::Dots { t_ms: 500.0 });
    assert_eq!(l.view(ms(6 * 640)).sheet, Sheet::Flat);
}

#[test]
fn caps_lock_has_a_caption_of_its_own() {
    let mut l = lock();
    assert!(!l.view(ms(0)).caps);
    l.set_caps(true);
    submit(&mut l, "NOPE", ms(0));
    l.verdict(Verdict::Wrong { left: Some(2) }, ms(700));
    let v = l.view(ms(700));
    assert!(v.caps && v.warn.is_some(), "the two stand side by side");
}

#[test]
fn the_button_names_the_mode_it_brings() {
    let mut colors = Colors::default();
    assert_eq!(mode_label(colors.mode), "night mode");
    press_mode(&mut colors);
    assert_eq!((colors.mode, mode_label(colors.mode)), (Mode::Night, "day mode"));
    press_mode(&mut colors);
    assert_eq!(colors.mode, Mode::Day);
}

#[test]
fn the_time_the_machine_is_up() {
    assert_eq!(uptime(59), "");
    assert_eq!(uptime(20 * 60 + 5), "up 20 min");
    assert_eq!(uptime(6 * 3600 + 20 * 60 + 59), "up 6 h 20 min");
    assert_eq!(uptime(49 * 3600), "up 49 h 0 min");
}

#[test]
fn the_user_is_the_one_the_process_runs_as() {
    let passwd = "root:x:0:0::/root:/usr/bin/bash\nbin:x:1:1::/:/usr/bin/nologin\nme:x:1000:1000:Me:/home/me:/bin/zsh\n:x:7:7::/:\n";
    assert_eq!(user_of(passwd, 1000), Some("me"));
    assert_eq!(user_of(passwd, 0), Some("root"));
    assert_eq!(user_of(passwd, 1001), None);
    assert_eq!(user_of(passwd, 7), None, "a line without a name names nobody");
}

// ---- what PAM said, and what the caption makes of it ----

const RULES: Rules = Rules { deny: 3, fail_interval: 900, unlock_time: 600 };

#[test]
fn pams_answers_are_told_apart() {
    let none = Tally::default();
    assert_eq!(verdict(Outcome::Success, &RULES, &none, 1000), Verdict::Right);
    // No record of the failure: the tries left are not known.
    assert_eq!(verdict(Outcome::AuthError, &RULES, &none, 1000), Verdict::Wrong { left: None });
    let one = Tally { failures: 1, latest: 990 };
    assert_eq!(verdict(Outcome::AuthError, &RULES, &one, 1000), Verdict::Wrong { left: Some(2) });
    // The third miss, ten seconds ago: 590 seconds to go. The right password
    // gets the same answer from PAM while the account is locked.
    let three = Tally { failures: 3, latest: 990 };
    assert_eq!(verdict(Outcome::AuthError, &RULES, &three, 1000), Verdict::LockedOut { secs: Some(590) });
    // The lock-out is over: faillock counts anew with the next miss.
    assert_eq!(verdict(Outcome::AuthError, &RULES, &three, 1600), Verdict::Wrong { left: None });
    // `unlock_time = 0`: until somebody resets it.
    let never = Rules { unlock_time: 0, ..RULES };
    assert_eq!(verdict(Outcome::AuthError, &never, &three, 99_999), Verdict::LockedOut { secs: None });
    assert_eq!(verdict(Outcome::MaxTries, &RULES, &none, 1000), Verdict::LockedOut { secs: None });
    assert_eq!(verdict(Outcome::MaxTries, &RULES, &three, 1000), Verdict::LockedOut { secs: Some(590) });
    // Not the user's fault: a broken stack, a module that asked for more.
    assert_eq!(verdict(Outcome::Broken, &RULES, &three, 1000), Verdict::Failed);
}

#[test]
fn faillocks_rules_are_read_from_its_file() {
    assert_eq!(Rules::parse(""), Rules { deny: 3, fail_interval: 900, unlock_time: 600 });
    let text = "# deny = 9\ndeny = 5\n  unlock_time=120 \nfail_interval = 60\nsilent\neven_deny_root\nunlock_time = never\n";
    assert_eq!(Rules::parse(text), Rules { deny: 5, fail_interval: 60, unlock_time: 0 });
    assert_eq!(Rules::parse("deny = many\n"), Rules::default(), "nonsense keeps the default");
}

/// One record of `/run/faillock/<user>`: 52 bytes of source, two reserved,
/// the status, the time.
fn record(valid: bool, time: u64) -> Vec<u8> {
    let mut r = vec![0; 64];
    r[..4].copy_from_slice(b"tty1");
    r[54..56].copy_from_slice(&(if valid { 0x5_u16 } else { 0x4 }).to_ne_bytes());
    r[56..].copy_from_slice(&time.to_ne_bytes());
    r
}

#[test]
fn faillocks_tally_is_counted_as_faillock_counts_it() {
    assert_eq!(Tally::parse(&[], &RULES), Tally::default());
    let bytes = [record(true, 100), record(true, 1000), record(false, 1001), record(true, 1010)].concat();
    // The one from 100 is older than the interval, the invalid one does not count.
    assert_eq!(Tally::parse(&bytes, &RULES), Tally { failures: 2, latest: 1010 });
    // Half a record at the end is not one.
    assert_eq!(Tally::parse(&bytes[..bytes.len() - 10], &RULES), Tally { failures: 1, latest: 1000 });
}

#[test]
fn the_lock_sleeps_when_every_monitor_does() {
    use crate::hypr::Monitor;
    let monitor = |on: bool, disabled: bool| Monitor { dpms_status: on, disabled, ..Monitor::default() };
    assert!(asleep(&[monitor(false, false), monitor(false, false)]));
    assert!(!asleep(&[monitor(false, false), monitor(true, false)]));
    // One that is switched off in the config does not count, and nobody asked is nobody asleep.
    assert!(asleep(&[monitor(false, false), monitor(true, true)]));
    assert!(!asleep(&[]) && !asleep(&[monitor(true, true)]));
}

#[test]
fn the_arrival_counts_from_the_first_frame_and_keeps_what_was_typed() {
    let mut lock = Lock::new(ms(0), Pace::DESIGN, 7);
    lock.locked();
    typed(&mut lock, "a", ms(10));
    // The first frame took 150 ms to build.
    lock.begin(ms(150));
    let v = lock.view(ms(150));
    assert_eq!(v.sheet, Sheet::Dots { t_ms: 0.0 });
    assert_eq!(v.parts.column, 1.0);
    assert_eq!(v.shapes.len(), 1);
    assert!(lock.is_locked());
    let late = lock.view(ms(150 + 320 + 420));
    assert_eq!(late.parts.column, 0.0);
}

#[test]
fn one_output_has_the_field_and_never_none() {
    let on = |main, outputs: &[&str]| outputs.iter().map(|o| has_field(main, outputs.iter().copied(), Some(o))).collect::<Vec<_>>();
    assert_eq!(on(Some("DP-3"), &["DP-2", "DP-3"]), [false, true]);
    // The one that had the focus is unplugged, or nobody knows which it was.
    assert_eq!(on(Some("DP-3"), &["DP-2", "HDMI-A-1"]), [true, false]);
    assert_eq!(on(None, &["DP-2", "DP-3"]), [true, false]);
    // An output that is not known yet.
    assert!(has_field(Some("DP-3"), ["DP-2"].into_iter(), None) && has_field(None, [].into_iter(), Some("DP-2")));
}

#[test]
fn a_record_blocks_until_it_is_cleared_or_too_old() {
    let dir = std::env::temp_dir().join(format!("hyprshell-faillock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let r = Record { file: dir.join("me"), rules: RULES };
    let three = [record(true, 900), record(true, 950), record(true, 990)].concat();
    std::fs::write(&r.file, &three).unwrap();
    assert!(r.blocks(1000) && r.blocks(1589) && !r.blocks(1590));
    std::fs::write(&r.file, &three[..128]).unwrap();
    assert!(!r.blocks(1000), "two are not enough");
    // `faillock --reset` leaves an empty file.
    std::fs::write(&r.file, "").unwrap();
    assert!(!r.blocks(1000));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!r.blocks(1000));
}
