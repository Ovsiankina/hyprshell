//! The emoji run finds by name and keyword, from a table that ships with the
//! shell. `tools/emoji.py` writes it.

use std::sync::LazyLock;

/// One emoji, all of it from the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Emoji {
    pub text: &'static str,
    pub name: &'static str,
    /// Its other keywords, a space between two.
    pub words: &'static str,
    /// What stands for it in a tile: all of it, unless it is too long for one.
    pub tile: &'static str,
}

static ALL: LazyLock<Vec<Emoji>> = LazyLock::new(|| read(include_str!("emoji.tsv")));

/// The lines of a table: what it is, its name, its words, its tile if another.
pub(super) fn read(table: &'static str) -> Vec<Emoji> {
    let line = |line: &'static str| {
        let mut parts = line.split('\t');
        let text = parts.next()?;
        Some(Emoji { text, name: parts.next()?, words: parts.next()?, tile: parts.next().unwrap_or(text) })
    };
    // The remark in the first line has no tab.
    table.lines().filter_map(line).collect()
}

/// What `query` finds, best first and in Unicode's order among equals, each
/// with the keyword that found it when its name did not. Everything for an
/// empty query.
///
/// Every typed word has to start a word of the name or a keyword. A name that
/// is the query comes first, then one that starts with it, then one that has
/// all the words, then keywords. `thumbsup` and `thumbs_up` find `thumbs up`.
pub fn find(query: &str) -> Vec<(Emoji, Option<&'static str>)> {
    let query = query.trim().trim_end_matches(':').to_lowercase();
    let typed: Vec<&str> = query.split([' ', '_']).filter(|w| !w.is_empty()).collect();
    let (phrase, run) = (typed.join(" "), typed.concat());
    let starts = |text: &'static str, word: &str| text.split([' ', ':', '-']).find(|w| w.starts_with(word));
    let mut found: Vec<_> = ALL
        .iter()
        .filter_map(|e| {
            let in_words = typed.iter().find(|w| starts(e.name, w).is_none()).map(|w| e.words.split(' ').find(|k| k.starts_with(w)));
            let known = |w: &&str| starts(e.name, w).is_some() || e.words.split(' ').any(|k| k.starts_with(*w));
            let (class, by) = match in_words {
                None if e.name == phrase => (0, None),
                None if e.name.starts_with(&phrase) => (1, None),
                None => (2, None),
                Some(by) if typed.iter().all(known) => (3, by),
                _ if e.name.replace([' ', '-'], "").contains(&run) => (4, None),
                _ => return None,
            };
            Some((class, (*e, by)))
        })
        .collect();
    found.sort_by_key(|(class, _)| *class);
    found.into_iter().map(|(_, found)| found).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(query: &str) -> &'static str {
        find(query).first().map_or("", |(e, _)| e.text)
    }

    #[test]
    fn the_table_is_whole() {
        assert!(ALL.len() > 1900, "{}", ALL.len());
        assert!(ALL.iter().all(|e| !e.text.is_empty() && !e.tile.is_empty()));
        // The lettering has no other glyphs.
        assert!(ALL.iter().all(|e| !e.name.is_empty() && e.name.is_ascii() && !e.name.contains(['&', '(', ')', '*', '#'])));
        let shrug = find("shrug").into_iter().find(|(e, _)| e.text != e.tile).unwrap().0;
        assert_eq!((shrug.text, shrug.tile), ("¯\\_(ツ)_/¯", "ツ"));
        assert_eq!(find("").len(), ALL.len());
        assert_eq!(first(""), "😀");
    }

    #[test]
    fn a_name_comes_before_a_keyword() {
        assert_eq!(first("fire"), "🔥");
        assert_eq!(first("thumbs up"), "👍");
        assert_eq!(first("cat"), "🐈");
        assert_eq!(first("Switz"), "🇨🇭");
        assert_eq!((first("piñata"), first("pinata")), ("🪅", "🪅"));
    }

    #[test]
    fn a_keyword_finds_and_is_named() {
        let found = find("lol");
        // The lollipop's name starts with it, the laughing faces have the keyword.
        assert_eq!((found[0].0.text, found[0].1), ("🍭", None));
        assert!(found.iter().any(|(e, by)| e.text == "😂" && *by == Some("lol")));
        // In any order, some in the name and some a keyword.
        assert!(find("lol tears").iter().any(|(e, _)| e.text == "😂"));
        assert_eq!(find("tears zzz"), []);
    }

    #[test]
    fn words_may_be_written_together() {
        for query in ["thumbsup", "thumbs_up", "thumbs_up:"] {
            assert_eq!(first(query), "👍", "{query}");
        }
    }
}
