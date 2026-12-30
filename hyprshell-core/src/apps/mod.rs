//! What run needs without its UI: the installed apps, how to start one, how
//! typed text is matched against them, sums, and the list of results.
//!
//! Nothing here watches anything. The shell watches `application_dirs()` and
//! calls `installed()` again when one of them changes.

pub mod clip;
pub mod emoji;
pub mod entry;
pub mod exec;
pub mod icon;
pub mod nerd;
pub mod rank;
pub mod slash;
pub mod sum;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub use clip::Clip;
pub use emoji::Emoji;
pub use entry::App;
pub use icon::icons;
pub use exec::{ExecError, LaunchError, command_line, launch, run_command, run_in_terminal, spawn};
pub use rank::{MAX_APPS, Match, rank};
pub use slash::Slash;
pub use sum::sum;

/// Where desktop files live, most important first: `applications` under
/// `$XDG_DATA_HOME`, then under each of `$XDG_DATA_DIRS`, with the defaults of
/// the XDG Base Directory Specification. `env` is `std::env::var` in the
/// shell. A directory need not exist.
pub fn application_dirs(env: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let var = |key: &str| env(key).filter(|value| !value.is_empty());
    let data_home = var("XDG_DATA_HOME").or_else(|| var("HOME").map(|home| format!("{home}/.local/share")));
    let data_dirs = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs = Vec::new();
    for dir in data_home.iter().map(String::as_str).chain(data_dirs.split(':')) {
        let dir = Path::new(dir).join("applications");
        // The spec has a relative path ignored.
        if dir.is_absolute() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Every app run may show in `dirs`. A desktop file id found in an earlier
/// directory hides the same id in a later one, even when the earlier file
/// says the app is not to be shown: that is how a user hides an app.
/// `desktop` is `$XDG_CURRENT_DESKTOP`.
pub fn scan(dirs: &[PathBuf], desktop: &str) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for dir in dirs {
        let mut files = Vec::new();
        desktop_files(dir, "", &mut files);
        // `read_dir` has no order; the result must not depend on it.
        files.sort();
        for (id, path) in files {
            if seen.contains(&id) {
                continue;
            }
            match std::fs::read(&path) {
                Ok(bytes) => {
                    apps.extend(entry::parse(&id, &String::from_utf8_lossy(&bytes), desktop));
                    seen.insert(id);
                }
                Err(e) => tracing::debug!("cannot read {}: {e}", path.display()),
            }
        }
    }
    apps
}

/// The desktop files below `dir` with their ids: the path below `dir` with
/// `-` for `/`. A linked directory is not entered, so a loop cannot trap us.
fn desktop_files(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            desktop_files(&entry.path(), &format!("{prefix}{name}-"), out);
        } else if name.ends_with(".desktop") {
            out.push((format!("{prefix}{name}"), entry.path()));
        }
    }
}

/// The apps installed for this user. Reads every desktop file; call it at
/// start and when a directory of `application_dirs` changes.
pub fn installed() -> Vec<App> {
    let env = |key: &str| std::env::var(key).ok().filter(|value| !value.is_empty());
    // The shell only runs on Hyprland, whatever the session forgot to export.
    scan(&application_dirs(env), &env("XDG_CURRENT_DESKTOP").unwrap_or_else(|| "Hyprland".into()))
}

/// What stands for the typed text in the web search address.
pub const SEARCH_PLACEHOLDER: &str = "%s";

/// One line of run's result list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Row {
    /// The value of the typed sum. Choosing it copies it.
    Sum(String),
    /// Choosing it starts the app with `launch`.
    App(Match),
    /// The typed text, for `run_command`.
    Command(String),
    /// A line of `slash::rows`; `slash::pick` says what it does.
    Action(String),
    /// The typed text and the address that searches the web for it.
    Search { text: String, url: String },
    /// Choosing it copies it. `note` says what else it is known as.
    /// `nerd`: a glyph only a Nerd Font has.
    Emoji { emoji: Emoji, note: &'static str, nerd: bool },
    /// Choosing it copies all of it.
    Clip(Clip),
    /// Nothing to choose: the place that was looked in, and why there is
    /// nothing, once something was asked for.
    Nothing { place: &'static str, why: String },
}

/// The first character of what is typed can say to look in one place only.
/// These are Quickshell's: `>` apps, `=` a sum, `$` a command, `?` the web.
pub const CLIPS: char = ';';
/// Twice for the glyphs of a Nerd Font.
pub const EMOJI: char = ':';

/// The clipboard history as `clip::list` told it.
pub type Clips = Result<Vec<Clip>, String>;

/// The list for text that starts with one of those characters, `None` for any
/// other. It is empty only while the history is not there yet.
pub fn only(query: &str, apps: &[App], clips: Option<&Clips>, search: &str) -> Option<Vec<Row>> {
    let query = query.trim();
    let place = query.chars().next()?;
    let text = query[place.len_utf8()..].trim();
    let asked = !text.is_empty();
    let mut why = if asked { "nothing found" } else { "" };
    let (place, mut rows): (_, Vec<Row>) = match place {
        '>' => ("app", rank(text, apps).into_iter().map(Row::App).collect()),
        '=' => ("sum", sum(text).map(|value| Row::Sum(value.to_string())).into_iter().collect()),
        '$' => ("command", asked.then(|| Row::Command(text.to_string())).into_iter().collect()),
        '?' => ("web", asked.then(|| web(text, search)).into_iter().collect()),
        EMOJI if text.starts_with(EMOJI) => {
            let row = |emoji: Emoji| Row::Emoji { emoji, note: emoji.words, nerd: true };
            ("nerd font", nerd::find(&text[1..]).into_iter().map(row).collect())
        }
        EMOJI => {
            let row = |(emoji, by): (Emoji, Option<&'static str>)| {
                let whole = Some(emoji.text).filter(|_| emoji.tile != emoji.text);
                Row::Emoji { emoji, note: whole.or(by).unwrap_or(emoji.words), nerd: false }
            };
            ("emoji", emoji::find(text).into_iter().map(row).collect())
        }
        CLIPS => {
            why = "nothing found";
            let Some(clips) = clips else { return Some(Vec::new()) };
            let clips = match clips {
                Ok(clips) => clip::find(text, clips).into_iter().map(Row::Clip).collect(),
                Err(e) => {
                    why = e;
                    Vec::new()
                }
            };
            ("clipboard", clips)
        }
        _ => return None,
    };
    if rows.is_empty() {
        rows.push(Row::Nothing { place, why: why.to_string() });
    }
    Some(rows)
}

fn web(text: &str, search: &str) -> Row {
    Row::Search { text: text.to_string(), url: search.replace(SEARCH_PLACEHOLDER, &percent_encode(text)) }
}

/// The list for what was typed: the sum if it is one, up to `MAX_APPS` apps,
/// the text as a command, the text as a web search. Nothing for an empty
/// field. `search` is the address with `SEARCH_PLACEHOLDER` where the text
/// goes; an empty one leaves the search out.
pub fn results(query: &str, apps: &[App], search: &str) -> Vec<Row> {
    let text = query.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<Row> = sum(text).map(|value| Row::Sum(value.to_string())).into_iter().collect();
    rows.extend(rank(text, apps).into_iter().map(Row::App));
    rows.push(Row::Command(text.to_string()));
    if !search.is_empty() {
        rows.push(web(text, search));
    }
    rows
}

/// RFC 3986: everything but the unreserved characters, byte by byte.
pub(crate) fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(vars: &[(&str, &str)]) -> Vec<PathBuf> {
        application_dirs(|key| vars.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string()))
    }

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn dirs_come_from_the_environment_home_first() {
        // XDG_DATA_DIRS as this machine sets it, with a made-up home.
        assert_eq!(
            dirs(&[
                ("HOME", "/home/u"),
                ("XDG_DATA_DIRS", "/home/u/.local/share/flatpak/exports/share:/var/lib/flatpak/exports/share:/usr/local/share:/usr/share"),
            ]),
            paths(&[
                "/home/u/.local/share/applications",
                "/home/u/.local/share/flatpak/exports/share/applications",
                "/var/lib/flatpak/exports/share/applications",
                "/usr/local/share/applications",
                "/usr/share/applications",
            ])
        );
        assert_eq!(
            dirs(&[("HOME", "/home/u"), ("XDG_DATA_HOME", "/data"), ("XDG_DATA_DIRS", "/a")]),
            paths(&["/data/applications", "/a/applications"])
        );
    }

    #[test]
    fn dirs_fall_back_to_the_defaults_of_the_spec() {
        let defaults = paths(&["/home/u/.local/share/applications", "/usr/local/share/applications", "/usr/share/applications"]);
        assert_eq!(dirs(&[("HOME", "/home/u")]), defaults);
        assert_eq!(dirs(&[("HOME", "/home/u"), ("XDG_DATA_HOME", ""), ("XDG_DATA_DIRS", "")]), defaults);
        assert_eq!(dirs(&[]), paths(&["/usr/local/share/applications", "/usr/share/applications"]));
    }

    #[test]
    fn relative_and_repeated_dirs_are_dropped() {
        assert_eq!(
            dirs(&[("XDG_DATA_HOME", "relative"), ("XDG_DATA_DIRS", "/a:/a/::rel:/b")]),
            paths(&["/a/applications", "/b/applications"])
        );
    }

    fn fixture(dir: &str) -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/apps")).join(dir).join("applications")
    }

    fn ids(apps: &[App]) -> Vec<&str> {
        apps.iter().map(|app| app.id.as_str()).collect()
    }

    #[test]
    fn an_earlier_directory_wins_by_id_even_to_hide_an_app() {
        let apps = scan(&[fixture("home"), fixture("system")], "Hyprland");
        // kitty is the home one, mpv is hidden at home, the rest of system is
        // not for a launcher or not for Hyprland.
        assert_eq!(ids(&apps), ["kitty.desktop", "tools-probe.desktop", "kdesystemsettings.desktop", "vim.desktop"]);
        assert_eq!(apps[0].exec, "kitty --single-instance");

        let apps = scan(&[fixture("system"), fixture("home")], "Hyprland");
        assert_eq!(ids(&apps), ["kdesystemsettings.desktop", "kitty.desktop", "mpv.desktop", "vim.desktop", "tools-probe.desktop"]);
        assert_eq!(apps[1].exec, "kitty");
    }

    #[test]
    fn the_desktop_decides_what_is_shown() {
        let apps = scan(&[fixture("system")], "KDE");
        assert_eq!(ids(&apps), ["kitty.desktop", "mpv.desktop", "systemsettings.desktop", "vim.desktop"]);
    }

    #[test]
    fn a_missing_directory_is_no_apps() {
        assert_eq!(scan(&[fixture("nowhere")], "Hyprland"), []);
        assert_eq!(ids(&scan(&[fixture("nowhere"), fixture("home")], "Hyprland")), ["kitty.desktop", "tools-probe.desktop"]);
    }

    const SEARCH: &str = "https://example.org/?q=%s";

    fn app(name: &str) -> App {
        App { id: format!("{name}.desktop"), name: name.into(), exec: name.into(), ..Default::default() }
    }

    #[test]
    fn apps_then_the_text_as_a_command_then_as_a_search() {
        let apps = [app("kitty"), app("vim")];
        assert_eq!(
            results(" ki ", &apps, SEARCH),
            [
                Row::App(Match { app: app("kitty"), hits: vec![0, 1] }),
                Row::Command("ki".into()),
                Row::Search { text: "ki".into(), url: "https://example.org/?q=ki".into() },
            ]
        );
    }

    #[test]
    fn a_first_character_looks_in_one_place() {
        let apps = [app("kitty"), app("vim")];
        let only = |query: &str| super::only(query, &apps, None, SEARCH);
        let nothing = |place, why: &str| Some(vec![Row::Nothing { place, why: why.into() }]);
        assert_eq!(only(">ki"), Some(vec![Row::App(Match { app: app("kitty"), hits: vec![0, 1] })]));
        assert_eq!(only("= 2+3"), Some(vec![Row::Sum("5".into())]));
        assert_eq!(only("$ ls -l"), Some(vec![Row::Command("ls -l".into())]));
        assert_eq!(only("?a b"), Some(vec![Row::Search { text: "a b".into(), url: "https://example.org/?q=a%20b".into() }]));
        for (query, place) in [(">", "app"), ("=", "sum"), ("$", "command"), (" ? ", "web")] {
            assert_eq!(only(query), nothing(place, ""), "{query}: nothing asked for yet");
        }
        assert_eq!(only(">zzz"), nothing("app", "nothing found"));
        assert_eq!(only("=2+"), nothing("sum", "nothing found"));
        assert_eq!(only(":no such emoji"), nothing("emoji", "nothing found"));
        assert_eq!([only(""), only("kitty"), only("2+3"), only("/usr/bin/vim")], [None, None, None, None]);
    }

    #[test]
    fn emoji_have_a_note_and_a_long_one_is_written_out() {
        let rows = |query: &str| only(query, &[], None, SEARCH).unwrap();
        let note = |query: &str, text: &str| rows(query).iter().find_map(|r| match r {
            Row::Emoji { emoji, note, .. } if emoji.text == text => Some(*note),
            _ => None,
        });
        assert_eq!(note(":lol", "😂"), Some("lol"), "the keyword that found it");
        assert!(note(":fire", "🔥").is_some_and(|words| words.contains("hot")), "else all of them");
        assert_eq!(note(":shy", "👉👈"), Some("👉👈"));
        assert!(rows(":").len() > 1900);
    }

    #[test]
    fn a_second_colon_looks_among_the_nerd_font_glyphs() {
        let rows = |query: &str| only(query, &[], None, SEARCH).unwrap();
        let Row::Emoji { emoji, note, nerd: true } = &rows("::md home")[0] else { panic!("no glyph") };
        assert_eq!((emoji.text, emoji.name, *note), ("\u{f02dc}", "home", "md-home"));
        assert!(rows("::").len() > 10_000);
        assert!(rows("::").iter().all(|r| matches!(r, Row::Emoji { nerd: true, .. })));
        assert!(rows(":home").iter().all(|r| matches!(r, Row::Emoji { nerd: false, .. })));
        assert_eq!(rows("::no such glyph"), [Row::Nothing { place: "nerd font", why: "nothing found".into() }]);
    }

    #[test]
    fn the_history_is_listed_once_it_is_there() {
        let clip = |id, text: &str| Clip { id, text: text.into(), image: false, hidden: false };
        let known = Ok(vec![clip(2, "two words"), clip(1, "one")]);
        let only = |query: &str, clips: Option<&Clips>| only(query, &[], clips, SEARCH);
        assert_eq!(only(";", None), Some(Vec::new()));
        assert_eq!(only(";", Some(&known)).unwrap().len(), 2);
        assert_eq!(only("; WORDS", Some(&known)), Some(vec![Row::Clip(clip(2, "two words"))]));
        let nothing = |why: &str| Some(vec![Row::Nothing { place: "clipboard", why: why.into() }]);
        assert_eq!(only(";three", Some(&known)), nothing("nothing found"));
        assert_eq!(only(";", Some(&Err("cliphist is not installed".into()))), nothing("cliphist is not installed"));
    }

    #[test]
    fn a_sum_comes_first() {
        assert_eq!(
            results("12*(3+4.5)", &[], SEARCH),
            [
                Row::Sum("90".into()),
                Row::Command("12*(3+4.5)".into()),
                Row::Search { text: "12*(3+4.5)".into(), url: "https://example.org/?q=12%2A%283%2B4.5%29".into() },
            ]
        );
    }

    #[test]
    fn no_more_than_five_apps() {
        let apps: Vec<App> = (0..9).map(|i| app(&format!("app{i}"))).collect();
        let rows = results("app", &apps, SEARCH);
        assert_eq!(rows.len(), MAX_APPS + 2);
        assert!(rows[..MAX_APPS].iter().all(|row| matches!(row, Row::App(_))));
    }

    #[test]
    fn the_search_text_is_percent_encoded() {
        let rows = results("c++ & café_1-2.3~", &[], SEARCH);
        assert_eq!(
            rows.last(),
            Some(&Row::Search {
                text: "c++ & café_1-2.3~".into(),
                url: "https://example.org/?q=c%2B%2B%20%26%20caf%C3%A9_1-2.3~".into()
            })
        );
    }

    #[test]
    fn an_empty_field_has_no_results() {
        assert_eq!(results("", &[app("kitty")], SEARCH), []);
        assert_eq!(results("   ", &[app("kitty")], SEARCH), []);
    }

    #[test]
    fn no_search_address_leaves_the_search_out() {
        assert_eq!(results("ki", &[], ""), [Row::Command("ki".into())]);
    }
}
