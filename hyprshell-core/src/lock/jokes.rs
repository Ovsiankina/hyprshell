//! What runs by on the lock screen, as the feed does on the wallpaper: a log of
//! a machine that does not exist. The text is one file, blocks of lines with an
//! empty line between them. Nothing here knows of the password or of PAM.

use crate::feed::{Feed, Line};
use chrono::{DateTime, Local};
use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

/// After the arrival.
const FIRST: Duration = Duration::from_millis(1500);
/// Between two lines of a block, and between two blocks: at least, and at most
/// so much more.
const WITHIN: (u64, u64) = (150, 900);
const BETWEEN: (u64, u64) = (1200, 3800);

pub struct Jokes {
    text: &'static str,
    /// The blocks still to come in this round, and the rest of the one that runs.
    blocks: Vec<&'static str>,
    lines: VecDeque<&'static str>,
    said: Feed,
    next: Duration,
}

impl Jokes {
    pub fn new(text: &'static str) -> Self {
        Self { text, blocks: Vec::new(), lines: VecDeque::new(), said: Feed::default(), next: FIRST }
    }

    /// Says the next line if it is time, one at most: after a sleep it goes on
    /// where it was.
    pub fn step(&mut self, now: Duration, at: DateTime<Local>) {
        if now < self.next {
            return;
        }
        let chance = RandomState::new();
        if self.lines.is_empty() {
            if self.blocks.is_empty() {
                self.blocks = self.text.split("\n\n").filter(|b| !b.trim().is_empty()).collect();
                self.blocks.sort_by_cached_key(|b| chance.hash_one(b));
            }
            self.lines = self.blocks.pop().unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).collect();
        }
        if let Some(text) = self.lines.pop_front() {
            self.said.push(vec![Line { at, time: at.format("%H:%M:%S").to_string().into(), text: text.into() }]);
        }
        let (least, more) = if self.lines.is_empty() { BETWEEN } else { WITHIN };
        self.next = now + Duration::from_millis(least + chance.hash_one(now) % more);
    }

    pub fn next(&self) -> Duration {
        self.next
    }

    pub fn last(&self, rows: usize) -> Vec<Line> {
        self.said.last(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &'static str, lines: usize) -> Vec<String> {
        let mut jokes = Jokes::new(text);
        jokes.step(Duration::ZERO, Local::now());
        assert!(jokes.last(1).is_empty(), "nothing before the lock has arrived");
        (0..lines).for_each(|_| jokes.step(jokes.next(), Local::now()));
        jokes.last(lines).iter().map(|l| l.text.to_string()).collect()
    }

    #[test]
    fn every_block_comes_once_in_a_round_and_its_lines_in_order() {
        let said = run("a1\na2\na3\n\nb\n\nc1\nc2\n", 12);
        for round in said.chunks(6) {
            let at = |l: &str| round.iter().position(|s| s == l).unwrap();
            assert!(at("a2") == at("a1") + 1 && at("a3") == at("a1") + 2 && at("c2") == at("c1") + 1, "{round:?}");
            at("b");
        }
    }

    #[test]
    fn the_lines_of_the_lock_fit_and_are_plain() {
        let text = include_str!("../../../hyprshell/assets/lock-feed.txt");
        for line in text.lines() {
            assert!(line.chars().count() <= 88 && !line.chars().any(char::is_control), "{line}");
        }
        let lines = text.lines().filter(|l| !l.is_empty()).count();
        let mut jokes = Jokes::new(text);
        let mut said: Vec<String> = Vec::new();
        for _ in 0..lines {
            jokes.step(jokes.next(), Local::now());
            said.push(jokes.last(1)[0].text.to_string());
        }
        said.sort();
        said.dedup();
        assert_eq!(said.len(), lines, "each once before any comes again");
    }

    #[test]
    fn an_empty_text_says_nothing() {
        assert!(run("", 3).is_empty() && run("\n\n\n", 3).is_empty());
    }
}
