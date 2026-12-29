//! Which apps match what was typed, best first.
//!
//! The feel is the prototype's `fuzzy`: the typed text as one run in the name
//! wins, earlier is better, a run that starts a word beats one inside a word,
//! and scattered letters come last. The generic name and the keywords are
//! added here; the prototype had neither.

use super::App;

/// An app that matched, and what to underline in its name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Match {
    pub app: App,
    /// Positions in `app.name.chars()` that matched, ascending. Empty when the
    /// generic name or a keyword matched instead of the name.
    pub hits: Vec<usize>,
}

/// How many apps run shows.
pub const MAX_APPS: usize = 5;

/// Up to `MAX_APPS` apps for `query`, best first. Case is ignored. The order:
///
/// 1. the name starts with the query,
/// 2. a later word of the name starts with it (earlier word first),
/// 3. it sits inside a word of the name (earlier first),
/// 4. a word of the generic name or of a keyword starts with it,
/// 5. the same four for the actions of an app, whose generic name is the app,
/// 6. its letters are in the name in this order, scattered (more of them
///    adjacent or at the start of a word first, then the closest together).
///
/// Equal matches are ordered by name, then by id, so the list does not depend
/// on the order of `apps`.
pub fn rank(query: &str, apps: &[App]) -> Vec<Match> {
    let q = lower(query.trim());
    if q.is_empty() {
        return Vec::new();
    }
    let all = apps.iter().map(|app| (app, false)).chain(apps.iter().flat_map(|app| app.actions.iter().map(|a| (a, true))));
    let mut found: Vec<_> = all
        .filter_map(|(app, action)| {
            let name = lower(&app.name);
            let (class, order, hits) = if let Some((word, at)) = run(&name, &q) {
                (if at == 0 { 1 } else if word { 2 } else { 3 }, (at as i64, 0), (at..at + q.len()).collect())
            } else if app.generic_name.iter().chain(&app.keywords).any(|text| matches!(run(&lower(text), &q), Some((true, _)))) {
                (4, (0, 0), Vec::new())
            } else if action {
                return None;
            } else {
                let (bonus, hits) = scattered(&name, &q)?;
                // Among equal bonuses, the letters closest together.
                let span = hits.last().zip(hits.first()).map_or(0, |(last, first)| last - first);
                (9, (-bonus, span), hits)
            };
            let class = if action { class + 4 } else { class };
            Some(((class, order, name, &app.id), app, hits))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().take(MAX_APPS).map(|(_, app, hits)| Match { app: app.clone(), hits }).collect()
}

/// Whether `query` is in `name`, as one run or its letters scattered in order.
pub fn matches(query: &str, name: &str) -> bool {
    let (q, name) = (lower(query.trim()), lower(name));
    q.is_empty() || run(&name, &q).is_some() || scattered(&name, &q).is_some()
}

/// One lower-case character per character, so positions stay those of the text.
fn lower(text: &str) -> Vec<char> {
    text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

/// Where `q` sits in `text` as one run: whether it starts a word, and where.
/// A word start is preferred, then the earliest. `q` is not empty.
fn run(text: &[char], q: &[char]) -> Option<(bool, usize)> {
    text.windows(q.len())
        .enumerate()
        .filter(|(_, window)| *window == q)
        .map(|(at, _)| (at == 0 || !text[at - 1].is_alphanumeric(), at))
        .min_by_key(|&(word, at)| (!word, at))
}

/// The letters of `q` in `text` in this order, each at its first chance, and
/// the prototype's bonus: 3 for a letter right after the last hit, 2 for one
/// that starts a word.
fn scattered(text: &[char], q: &[char]) -> Option<(i64, Vec<usize>)> {
    let mut hits = Vec::with_capacity(q.len());
    let mut bonus = 0;
    for (at, c) in text.iter().enumerate() {
        if hits.len() == q.len() {
            break;
        }
        if *c != q[hits.len()] {
            continue;
        }
        bonus += if at > 0 && hits.last() == Some(&(at - 1)) {
            3
        } else if at == 0 || !text[at - 1].is_alphanumeric() {
            2
        } else {
            0
        };
        hits.push(at);
    }
    (hits.len() == q.len()).then_some((bonus, hits))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> App {
        App { id: format!("{name}.desktop"), name: name.into(), exec: "x".into(), ..Default::default() }
    }

    fn names(query: &str, apps: &[App]) -> Vec<String> {
        rank(query, apps).into_iter().map(|m| m.app.name).collect()
    }

    #[test]
    fn name_prefix_then_word_prefix_then_inside_a_word_then_scattered() {
        let apps = [app("Markdown Editor"), app("Camera"), app("mpv Media Player"), app("Media Info"), app("Vim")];
        assert_eq!(names("me", &apps), ["Media Info", "mpv Media Player", "Camera", "Markdown Editor"]);
    }

    #[test]
    fn the_actions_of_an_app_come_after_the_apps_and_before_scattered_letters() {
        let action = |name: &str| App { generic_name: Some("Zen".into()), ..app(name) };
        let zen = App { actions: vec![action("New Window"), action("New Private Window")], ..app("Zen") };
        let apps = [zen, app("Notes With Ink"), app("Zenity")];
        assert_eq!(names("zen", &apps), ["Zen", "Zenity", "New Private Window", "New Window"]);
        assert_eq!(names("win", &apps), ["New Window", "New Private Window", "Notes With Ink"]);
        assert_eq!(names("nwd", &apps), [] as [&str; 0], "letters all over an action mean nothing");
    }

    #[test]
    fn the_matched_characters_of_the_name_are_reported() {
        let apps = [app("Markdown Editor"), app("mpv Media Player"), app("Vim")];
        assert_eq!(rank("me", &apps)[0].hits, [4, 5]);
        assert_eq!(rank("mke", &apps)[0].hits, [0, 3, 9]);
        assert_eq!(rank("VIM", &apps)[0].hits, [0, 1, 2]);
    }

    #[test]
    fn hits_count_characters_not_bytes() {
        let found = rank("dit", &[app("Éditeur")]);
        assert_eq!(found[0].hits, [1, 2, 3]);
    }

    #[test]
    fn a_run_at_a_word_start_is_preferred_to_an_earlier_one_inside_a_word() {
        assert_eq!(rank("it", &[app("Kitty Items")])[0].hits, [6, 7]);
    }

    #[test]
    fn an_earlier_word_beats_a_later_one() {
        let apps = [app("Media Info Player"), app("mpv Player")];
        assert_eq!(names("pl", &apps), ["mpv Player", "Media Info Player"]);
    }

    #[test]
    fn a_word_starts_after_anything_that_is_not_a_letter_or_digit() {
        let apps = [app("Command Center"), app("Yazi File-Manager")];
        assert_eq!(names("man", &apps), ["Yazi File-Manager", "Command Center"]);
    }

    #[test]
    fn the_generic_name_and_keywords_match_by_word_prefix_without_hits() {
        let kitty = App { generic_name: Some("Terminal emulator".into()), ..app("kitty") };
        let vim = App { keywords: vec!["Text".into(), "editor".into()], ..app("Vim") };
        let apps = [kitty, vim];
        let found = rank("emu", &apps);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].app.name, "kitty");
        assert!(found[0].hits.is_empty());
        assert_eq!(names("EDIT", &apps), ["Vim"]);
        // Inside a word of a keyword is no match.
        assert!(rank("mulator", &apps).is_empty());
        assert!(rank("dito", &apps).is_empty());
    }

    #[test]
    fn the_name_beats_keywords_and_keywords_beat_scattered_letters() {
        let kitty = App { generic_name: Some("Terminal emulator".into()), ..app("kitty") };
        let apps = [app("Thermal Monitor"), kitty, app("XTerm"), app("Terminator")];
        assert_eq!(names("term", &apps), ["Terminator", "XTerm", "kitty", "Thermal Monitor"]);
    }

    #[test]
    fn a_name_match_is_underlined_even_when_a_keyword_matches_too() {
        let vim = App { keywords: vec!["vim".into()], ..app("Vim") };
        assert_eq!(rank("vi", &[vim])[0].hits, [0, 1]);
    }

    #[test]
    fn scattered_letters_that_touch_or_start_a_word_come_first() {
        // "code editor": c at a word start, d, then e right after it.
        // "calendar deluxe": c at a word start, the first d, a far e.
        let apps = [app("Calendar Deluxe"), app("Code Editor")];
        assert_eq!(names("cde", &apps), ["Code Editor", "Calendar Deluxe"]);
    }

    #[test]
    fn scattered_letters_close_together_beat_the_same_bonus_far_apart() {
        // Seen on this machine with 100 apps: a long title must not push a
        // short name down just because it sorts first.
        let apps = [app("I Have No Mouth, and I Must Scream"), app("Vim")];
        assert_eq!(names("vm", &apps), ["Vim", "I Have No Mouth, and I Must Scream"]);
    }

    #[test]
    fn at_most_five_apps() {
        let apps: Vec<App> = (0..8).map(|i| app(&format!("app {i}"))).collect();
        assert_eq!(names("app", &apps), ["app 0", "app 1", "app 2", "app 3", "app 4"]);
    }

    #[test]
    fn equal_matches_are_ordered_by_name_then_id_whatever_the_input_order() {
        let twin = App { id: "a-twin.desktop".into(), ..app("Beta") };
        let mut apps = vec![app("beta"), app("Beta"), app("Alpha Beta"), app("alpha"), twin];
        let ids = |apps: &[App]| rank("b", apps).into_iter().map(|m| m.app.id).collect::<Vec<_>>();
        let forward = ids(&apps);
        assert_eq!(forward, ["Beta.desktop", "a-twin.desktop", "beta.desktop", "Alpha Beta.desktop"]);
        apps.reverse();
        assert_eq!(ids(&apps), forward);
    }

    #[test]
    fn blanks_around_the_query_are_ignored_and_an_empty_one_matches_nothing() {
        let apps = [app("Vim")];
        assert_eq!(names("  vi ", &apps), ["Vim"]);
        assert!(rank("", &apps).is_empty());
        assert!(rank("   ", &apps).is_empty());
        assert!(rank("zzz", &apps).is_empty());
    }
}
