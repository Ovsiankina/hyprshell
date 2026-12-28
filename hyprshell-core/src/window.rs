//! The focused window as the bar words it: the app's name, then the rest of
//! the title. The prototype is handed the two apart (`bar.title(app, path)`:
//! `kitty` and `~/dots/hypr`, `zen browser` and `docs.rs/iced`); Hyprland
//! gives a class and a whole title, so the split is made here.

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FocusedWindow {
    /// The lettering: the app's name in lowercase, `desktop` when nothing is
    /// focused. Empty for a window that has no class.
    pub app: String,
    /// The plain text after it: the title without the app's own name, in the
    /// case the app wrote it. May be empty.
    pub rest: String,
}

/// What apps put between the parts of a title.
const SEPARATORS: [&str; 4] = [" - ", " \u{2014} ", " \u{2013} ", " | "];

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// `part` is the start or the end of `whole`, in whole words.
fn part_of(part: &[String], whole: &[String]) -> bool {
    !part.is_empty() && (whole.starts_with(part) || whole.ends_with(part))
}

impl FocusedWindow {
    pub fn desktop() -> Self {
        Self { app: "desktop".to_string(), rest: String::new() }
    }

    /// `app` is the best name the caller has: the window's class, or the
    /// name in its `.desktop` file once those are indexed. Both empty means
    /// nothing is focused, which is what `activewindow>>,` says.
    ///
    /// The first or the last part of the title goes when it names the app
    /// (`… — Zen Browser` for `zen`, `… - Visual Studio Code` for `code`,
    /// `… — Dolphin` for `org.kde.dolphin`), and so does a title that is
    /// nothing but the app's name. Anything else is kept: a wrong cut loses
    /// what the user is looking at, a missed one only repeats a word.
    pub fn new(app: &str, title: &str) -> Self {
        if app.is_empty() && title.is_empty() {
            return Self::desktop();
        }
        let name = words(app);
        let names_app = |part: &str| {
            let part = words(part);
            part_of(&part, &name) || part_of(&name, &part)
        };
        let cuts = || SEPARATORS.iter().flat_map(|s| title.match_indices(s)).map(|(at, s)| (at, at + s.len()));
        let last = cuts().max().filter(|&(_, after)| names_app(&title[after..]));
        let first = cuts().min().filter(|&(before, _)| names_app(&title[..before]));
        let rest = if part_of(&words(title), &name) {
            ""
        } else if let Some((before, _)) = last {
            &title[..before]
        } else if let Some((_, after)) = first {
            &title[after..]
        } else {
            title
        };
        Self { app: app.to_lowercase(), rest: rest.trim().to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(app: &str, title: &str) -> (String, String) {
        let w = FocusedWindow::new(app, title);
        (w.app, w.rest)
    }

    fn is(app: &str, rest: &str) -> (String, String) {
        (app.to_string(), rest.to_string())
    }

    #[test]
    fn nothing_focused_reads_desktop() {
        assert_eq!(split("", ""), is("desktop", ""));
        assert_eq!(FocusedWindow::desktop(), FocusedWindow::new("", ""));
    }

    #[test]
    fn a_title_that_does_not_name_the_app_is_kept_whole() {
        assert_eq!(split("kitty", "~/dots/hypr"), is("kitty", "~/dots/hypr"));
        assert_eq!(split("kitty", "host: build - test | ship"), is("kitty", "host: build - test | ship"));
        // The app's name inside the text is not the app signing its title.
        assert_eq!(split("kitty", "man kitty"), is("kitty", "man kitty"));
        assert_eq!(split("kitty", "ssh host - my kitty config"), is("kitty", "ssh host - my kitty config"));
    }

    #[test]
    fn the_apps_own_name_is_cut_from_the_end() {
        // Class and title shape of a browser window on this machine.
        assert_eq!(split("zen", "docs.rs/iced \u{2014} Zen Browser"), is("zen", "docs.rs/iced"));
        assert_eq!(split("code", "bar.rs - hyprshell - Visual Studio Code"), is("code", "bar.rs - hyprshell"));
        assert_eq!(split("org.kde.dolphin", "home \u{2014} Dolphin"), is("org.kde.dolphin", "home"));
        assert_eq!(split("google-chrome", "new tab - Google Chrome"), is("google-chrome", "new tab"));
        assert_eq!(split("discord", "#general | Discord"), is("discord", "#general"));
    }

    #[test]
    fn or_from_the_start() {
        // Class and title of a window seen on this machine.
        assert_eq!(split("aquamarine", "aquamarine - WAYLAND-1"), is("aquamarine", "WAYLAND-1"));
    }

    #[test]
    fn a_title_that_is_only_the_apps_name_leaves_nothing() {
        assert_eq!(split("mpv", "mpv"), is("mpv", ""));
        assert_eq!(split("steam", "Steam"), is("steam", ""));
    }

    #[test]
    fn a_word_is_not_the_app_because_its_letters_are_in_the_name() {
        assert_eq!(split("kitty", "notes - t"), is("kitty", "notes - t"));
        assert_eq!(split("kitty", "kit - notes"), is("kitty", "kit - notes"));
        assert_eq!(split("kitty", "notes - ..."), is("kitty", "notes - ..."));
    }

    #[test]
    fn the_app_is_lowercase_and_the_title_keeps_its_case() {
        assert_eq!(split("Code", "README.md - Visual Studio Code"), is("code", "README.md"));
    }

    #[test]
    fn a_window_without_a_class_has_no_app() {
        assert_eq!(split("", "a popup"), is("", "a popup"));
    }

    #[test]
    fn a_dash_inside_a_word_does_not_split() {
        assert_eq!(split("zen", "well-known zen"), is("zen", "well-known zen"));
    }
}
