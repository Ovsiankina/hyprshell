//! The card `log`: a window onto [`History`]. It shows the end and follows it,
//! until somebody scrolls up; then it stays on what is read.

use crate::feed::{History, history};
use chrono::{DateTime, Local, NaiveDate};
use std::sync::Arc;

/// Lines in sight, and letters in each.
pub const LINES: usize = 26;
pub const COLUMNS: usize = 122;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Log {
    /// The last line in sight. `None`: the newest, whatever comes.
    end: Option<DateTime<Local>>,
    /// Made again after every change, not for every frame.
    pub view: Arc<LogView>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct LogView {
    /// The time and the words. A long line goes on below, with as many blanks
    /// for its time.
    pub rows: Vec<(String, String)>,
    /// Where the window is, from 0 to 1, and how much of it all it shows.
    pub thumb: Option<(f32, f32)>,
}

impl Log {
    /// By so many lines; down is positive.
    pub fn scroll(&mut self, by: isize) {
        self.look(&history(), by, Local::now().date_naive());
    }

    /// Something was said.
    pub fn refresh(&mut self) {
        self.scroll(0);
    }

    fn look(&mut self, all: &History, by: isize, today: NaiveDate) {
        let all = all.entries();
        let count = all.len();
        let rows = |i: usize| {
            let (line, times) = (&all[i].line, all[i].times);
            let day = if line.at.date_naive() == today { String::new() } else { line.at.format("%-d %b ").to_string().to_lowercase() };
            let time = format!("[{day}{}] ", line.time);
            let mut words: Vec<char> = line.text.chars().collect();
            if times > 1 {
                words.extend(format!(" ×{times}").chars());
            }
            let blank = " ".repeat(time.len());
            let parts: Vec<String> = words.chunks(COLUMNS - time.len()).map(|part| part.iter().collect()).collect();
            parts.into_iter().enumerate().map(move |(i, part)| (if i == 0 { time.clone() } else { blank.clone() }, part))
        };
        // Up to where the oldest lines fill the window.
        let mut filled = 0;
        let first = (0..count).find(|i| {
            filled += rows(*i).count();
            filled >= LINES
        });
        let first = first.map_or(count, |i| i + 1);
        let end = self.end.map_or(count, |at| all.partition_point(|e| e.line.at <= at));
        let end = end.saturating_add_signed(by).clamp(first, count);
        self.end = (end < count).then(|| all[end - 1].line.at);

        let mut seen = Vec::new();
        let mut from = end;
        while from > 0 && seen.len() < LINES {
            from -= 1;
            seen.extend(rows(from).collect::<Vec<_>>().into_iter().rev());
        }
        seen.truncate(LINES);
        seen.reverse();
        let thumb = (first < count).then(|| (from as f32 / count as f32, (end - from) as f32 / count as f32));
        let view = LogView { rows: seen, thumb };
        if *self.view != view {
            self.view = Arc::new(view);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::Line;
    use std::time::Duration;

    fn add(all: &mut History, i: u64, text: &str) {
        let at = DateTime::default() + Duration::from_secs(i);
        all.add(Line { at, time: at.format("%H:%M:%S").to_string().into(), text: text.into() }, false);
    }

    fn filled(n: u64) -> History {
        let mut all = History::default();
        (0..n).for_each(|i| add(&mut all, i, &i.to_string()));
        all
    }

    /// The first and the last line in sight.
    fn seen(log: &Log) -> (&str, &str) {
        let rows = &log.view.rows;
        (&rows[0].1, &rows[rows.len() - 1].1)
    }

    #[test]
    fn it_follows_until_somebody_reads_and_again_at_the_end() {
        let (mut all, mut log) = (filled(100), Log::default());
        let today = DateTime::<Local>::default().date_naive();
        log.look(&all, 0, today);
        assert_eq!((log.view.rows.len(), seen(&log)), (LINES, ("74", "99")));
        add(&mut all, 100, "100");
        log.look(&all, 0, today);
        assert_eq!(seen(&log), ("75", "100"), "it follows");
        log.look(&all, -3, today);
        assert_eq!(seen(&log), ("72", "97"));
        let thumb = log.view.thumb;
        (101..150).for_each(|i| add(&mut all, i, &i.to_string()));
        log.look(&all, 0, today);
        assert_eq!(seen(&log), ("72", "97"), "it stays on what is read");
        assert!(log.view.thumb.unwrap().1 < thumb.unwrap().1);
        log.look(&all, 51, today);
        assert!(seen(&log).1 == "148" && log.end.is_some());
        log.look(&all, 3, today);
        assert!(seen(&log).1 == "149" && log.end.is_none(), "and follows again");
        log.look(&all, isize::MIN, today);
        assert_eq!((seen(&log), log.view.thumb.unwrap().0), (("0", "25"), 0.0));
        // What was read has gone out of the history.
        (150..5000).for_each(|i| add(&mut all, i, &i.to_string()));
        log.look(&all, 0, today);
        assert_eq!(seen(&log), ("3000", "3025"));
    }

    #[test]
    fn a_few_lines_are_all_there_and_a_long_one_goes_on_below() {
        let mut all = filled(2);
        let mut log = Log::default();
        let today = DateTime::<Local>::default().date_naive();
        log.look(&History::default(), -3, today);
        assert_eq!(*log.view, LogView::default());
        add(&mut all, 2, &"a".repeat(150));
        log.look(&all, -3, today);
        let rows = &log.view.rows;
        assert_eq!((rows.len(), log.view.thumb), (4, None));
        assert_eq!((rows[2].0.len() + rows[2].1.len(), rows[3].0.trim(), rows[3].0.len()), (COLUMNS, "", rows[2].0.len()));
        assert_eq!(rows[2].1.len() + rows[3].1.len(), 150);
        log.look(&all, 0, today.succ_opt().unwrap());
        assert!(log.view.rows[0].0.starts_with("[1 jan "), "of another day: {:?}", log.view.rows[0]);
    }
}
