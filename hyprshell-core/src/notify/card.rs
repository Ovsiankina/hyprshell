//! One card: how tall it is, what of its texts fits, and where its parts are
//! right now. Logical pixels; the view draws them, it decides nothing.

use std::time::Duration;

use super::{Alarm, Note, Popup};
use crate::motion::{FAST, OUT, Pace, SHUT, SLOW, Tween, cascade};

/// The lines of a card, top to bottom, and what is above and below them.
pub const PAD_TOP: f32 = 9.0;
pub const FROM: f32 = 24.0;
pub const TITLE: f32 = 25.0;
pub const BODY: f32 = 20.0;
/// The action's line and the gap above it.
pub const ACTION: f32 = 32.0;
pub const ACTION_GAP: f32 = 3.0;
/// The heartbeat of an alarm that counts, with the gaps around it.
pub const TRACE_GAP: f32 = 6.0;
pub const TRACE: f32 = 44.0;
const PAD_BOTTOM: f32 = 13.0;
const LEAST: f32 = 76.0;
pub const BODY_LINES: usize = 2;
/// The tallest one there can be without a [`TRACE`].
pub const TALLEST: f32 =
    PAD_TOP + FROM + TITLE + BODY_LINES as f32 * BODY + ACTION_GAP + ACTION + PAD_BOTTOM;
/// Above the first card, and between two.
pub const TOP: f32 = 16.0;
pub const GAP: f32 = 10.0;

/// The texts of a note cut to the width of a card with [`fit`]. Whoever has
/// the fonts fills it in before [`super::Notes::arrive`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CardText {
    pub app: String,
    pub title: String,
    /// At most [`BODY_LINES`].
    pub body: Vec<String>,
    /// The label of [`Note::button`].
    pub action: String,
    /// The label of [`Note::second`].
    pub second: String,
}

impl Note {
    pub fn card_height(&self) -> f32 {
        let action = if self.button().is_some() { ACTION_GAP + ACTION } else { 0.0 };
        let trace = if self.alarm.is_some_and(Alarm::counts) { TRACE } else { 0.0 };
        (PAD_TOP + FROM + TITLE + trace + self.card.body.len() as f32 * BODY + action + PAD_BOTTOM).max(LEAST)
    }
}

/// `text` in at most `lines` lines of `width`, broken between words where it
/// can be, with `mark` at the end when something had to go.
pub fn fit(text: &str, width: f32, lines: usize, mark: &str, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() && out.len() < lines {
        let ends: Vec<usize> = rest.char_indices().skip(1).map(|(i, _)| i).collect();
        if ends.is_empty() || measure(rest) <= width {
            out.push(rest.to_string());
            break;
        }
        let last = out.len() + 1 == lines;
        let mark = if last { mark } else { "" };
        let line = |end: usize| format!("{}{mark}", rest[..end].trim_end());
        // One character at least, or this would never end.
        let end = ends[ends.partition_point(|&end| measure(&line(end)) <= width).max(1) - 1];
        let end = if last || rest[end..].starts_with(' ') { end } else { rest[..end].rfind(' ').unwrap_or(end) };
        out.push(line(end));
        rest = rest[end..].trim_start();
    }
    out
}

/// Where each part of a card is, 1 away and 0 home.
#[derive(Clone, PartialEq, Debug)]
pub struct CardParts {
    /// The plate with the text, under the frame. Past 1 when it leaves.
    pub text: f32,
    /// How far each line still is above its place: app and time, title, body,
    /// action, cross. A card without one of them has no entry for it.
    pub rows: Vec<f32>,
    /// The frame at the screen edge.
    pub frame: f32,
    /// How far the swirl in it is shut, from the top.
    pub swirl: f32,
}

impl Popup {
    /// The text comes at once and the swirl takes its time; both leave from
    /// where they are.
    fn tweens(&self, pace: Pace) -> (Vec<Tween>, [Tween; 3]) {
        let to_home = |delay, duration, ease| {
            let mut t = Tween::still(1.0);
            t.retarget(0.0, self.since, delay, duration, ease);
            t
        };
        let firm = usize::from(self.note.firm());
        let count = 3 - firm + usize::from(!self.note.card.body.is_empty()) + usize::from(self.note.button().is_some());
        let rows = (0..count).map(|i| to_home(pace.control(cascade(i, count)), pace.control(90), FAST)).collect();
        let mut text = to_home(0, pace.control(130), FAST);
        let mut frame = to_home(0, pace.decor(280), SLOW);
        let mut swirl = to_home(pace.decor(220), pace.decor(560), SLOW);
        if let Some(at) = self.leaving {
            text.retarget(1.3, at, 0, pace.control(100), OUT);
            swirl.retarget(1.0, at, 0, pace.decor(220), SHUT);
            frame.retarget(1.3, at, pace.decor(180), pace.decor(200), SHUT);
        }
        (rows, [text, frame, swirl])
    }

    pub fn parts(&self, now: Duration, pace: Pace) -> CardParts {
        let (rows, [text, frame, swirl]) = self.tweens(pace);
        CardParts {
            text: text.value(now),
            rows: rows.iter().map(|r| r.value(now)).collect(),
            frame: frame.value(now),
            swirl: swirl.value(now),
        }
    }

    pub fn moving(&self, now: Duration, pace: Pace) -> bool {
        let (rows, others) = self.tweens(pace);
        self.shift.running(now) || rows.iter().chain(&others).any(|t| t.running(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character is 10 wide.
    fn cut(text: &str, chars: usize, lines: usize) -> Vec<String> {
        fit(text, chars as f32 * 10.0, lines, "…", |s| s.chars().count() as f32 * 10.0)
    }

    #[test]
    fn a_text_that_fits_is_left_alone() {
        assert_eq!(cut("is the bar done yet?", 20, 2), ["is the bar done yet?"]);
        assert!(cut("", 20, 2).is_empty());
    }

    #[test]
    fn lines_break_between_words() {
        assert_eq!(cut("one two three", 8, 2), ["one two", "three"]);
        assert_eq!(cut("one two three", 7, 2), ["one two", "three"]);
        assert_eq!(cut("one two three", 6, 3), ["one", "two", "three"]);
    }

    #[test]
    fn what_does_not_fit_ends_in_a_mark() {
        assert_eq!(cut("one two three four", 8, 2), ["one two", "three f…"]);
        assert_eq!(cut("one two three", 9, 1), ["one two…"]);
    }

    #[test]
    fn a_word_too_long_for_a_line_is_broken() {
        assert_eq!(cut("abcdefgh", 3, 2), ["abc", "de…"]);
        assert_eq!(cut("éé", 0, 5), ["é", "é"]);
    }
}
