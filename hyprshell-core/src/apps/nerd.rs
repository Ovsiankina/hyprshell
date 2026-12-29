//! The Nerd Font glyphs run finds by name, from a table that ships with the
//! shell. `tools/nerd.py` writes it. A glyph is an `Emoji` whose `words` are
//! its name as Nerd Fonts has it, `md-home`.

use std::collections::HashSet;
use std::sync::LazyLock;

use super::{Emoji, emoji};

static ALL: LazyLock<Vec<Emoji>> = LazyLock::new(|| emoji::read(include_str!("nerd.tsv")));

/// What `query` finds, best first and in the table's order among equals.
/// Everything for an empty query. A glyph with two names is there once, by the
/// one that fits best.
///
/// Every typed word has to start a word of the name or be the start of its
/// set, `md`. The set may lead, as in `md-home` or `nf-md-home`: then the name
/// is what follows. A name that is the query comes first, then one that starts
/// with it, then one that has all the words, then those that need the set.
pub fn find(query: &str) -> Vec<Emoji> {
    let query = query.to_lowercase().replace(['_', '-'], " ");
    let mut typed: Vec<&str> = query.split_whitespace().collect();
    if typed.len() > 1 && typed[0] == "nf" {
        typed.remove(0);
    }
    let (phrase, run) = (typed.join(" "), typed.concat());
    let mut found: Vec<_> = ALL
        .iter()
        .filter_map(|e| {
            let set = e.words.split('-').next().unwrap_or_default();
            let rest = phrase.strip_prefix(set).and_then(|r| r.strip_prefix(' ')).unwrap_or(&phrase);
            let in_name = |w: &&str| e.name.split(' ').any(|n| n.starts_with(*w));
            let class = match () {
                _ if e.name == phrase || e.name == rest => 0,
                _ if e.name.starts_with(&phrase) || e.name.starts_with(rest) => 1,
                _ if typed.iter().all(in_name) => 2,
                _ if typed.iter().all(|w| in_name(w) || set.starts_with(w)) => 3,
                _ if e.name.replace(' ', "").contains(&run) => 4,
                _ => return None,
            };
            Some((class, *e))
        })
        .collect();
    found.sort_by_key(|(class, _)| *class);
    let mut seen = HashSet::new();
    found.into_iter().map(|(_, e)| e).filter(|e| seen.insert(e.text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(query: &str) -> Vec<&'static str> {
        find(query).iter().map(|e| e.words).collect()
    }

    #[test]
    fn the_table_is_whole() {
        let all = find("");
        assert!(all.len() > 10_000, "{}", all.len());
        assert!(all.iter().all(|e| e.text.chars().count() == 1 && e.tile == e.text));
        // The lettering has no other glyphs.
        assert!(all.iter().all(|e| !e.name.is_empty() && e.name.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')));
        assert_eq!(all[0].words, "cod-account");
    }

    #[test]
    fn a_name_is_found_with_and_without_its_set() {
        let home = names("home");
        assert!(home[..6].contains(&"md-home") && home[..6].contains(&"fa-home"), "{:?}", &home[..6]);
        assert!(home.contains(&"md-home_account") && home.contains(&"md-account_injury") == false);
        for query in ["md home", "md-home", "nf-md-home", " MD  Home "] {
            assert_eq!(names(query)[..2], ["md-home", "md-home_account"], "{query}");
        }
        assert_eq!(names("md-home_account")[0], "md-home_account");
        assert_eq!(find("md home")[0].text, "\u{f02dc}");
        // A set that is a word as well does not hide the others.
        assert_eq!(names("weather sunny")[0], "md-weather_sunny");
        assert!(names("weather sunny").contains(&"weather-day_sunny"));
    }

    #[test]
    fn words_come_in_any_order_and_may_be_written_together() {
        assert!(names("account home").contains(&"md-home_account"));
        assert!(names("homeaccount").contains(&"md-home_account"));
        assert_eq!(names("home zzz"), [""; 0]);
    }

    #[test]
    fn a_glyph_with_two_names_is_there_once() {
        let both: Vec<_> = find("fa house").into_iter().filter(|e| e.text == find("fa home")[0].text).collect();
        assert_eq!(both.iter().map(|e| e.words).collect::<Vec<_>>(), ["fa-house"]);
    }

    /// `cargo test --release -p hyprshell-core one_search -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn the_time_of_one_search() {
        find("");
        for query in ["::", "::h", "::home", "::md home", "::zzz"] {
            let start = std::time::Instant::now();
            for _ in 0..100 {
                std::hint::black_box(super::super::only(query, &[], None, ""));
            }
            println!("{query}: {:?}", start.elapsed() / 100);
        }
    }
}
