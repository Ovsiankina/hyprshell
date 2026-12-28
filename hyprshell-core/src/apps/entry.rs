//! One `.desktop` file: the few keys run shows or starts.
//!
//! Desktop Entry Specification 1.5. Only the `[Desktop Entry]` group and
//! the actions it names are read, translated keys (`Name[fr]`) are ignored, and anything unknown is skipped.

/// An app the launcher may show.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct App {
    /// Desktop file id, such as `kitty.desktop`.
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub keywords: Vec<String>,
    /// The `Exec` line as written; `exec::argv` splits it.
    pub exec: String,
    /// An icon name of the icon theme, or an absolute path.
    pub icon: Option<String>,
    /// Wants to run in a terminal.
    pub terminal: bool,
    /// What else it can start with, such as a private window. Each is an app
    /// of its own that says in `generic_name` whose it is.
    pub actions: Vec<App>,
}

/// The app in `text`, or `None` when a launcher must not show it: not an
/// application, `Hidden`, `NoDisplay`, excluded on this desktop, or with no
/// name or nothing to start. `desktop` is `$XDG_CURRENT_DESKTOP` as it is,
/// names separated by colons.
pub fn parse(id: &str, text: &str, desktop: &str) -> Option<App> {
    let mut app = App { id: id.to_string(), ..Default::default() };
    let mut kind = "";
    let mut group = "";
    // The names under `Actions`, and the groups that have one.
    let (mut named, mut actions) = (Vec::new(), Vec::new());
    let names_this_desktop = |value: &str| list(value).iter().any(|d| desktop.split(':').any(|c| c == d));
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[') {
            group = name.trim_end_matches(']');
            if let Some(action) = group.strip_prefix("Desktop Action ") {
                actions.push((action, App::default()));
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim_end(), value.trim_start());
        if group.starts_with("Desktop Action ") {
            if let Some((_, action)) = actions.last_mut() {
                match key {
                    "Name" => action.name = unescape(value),
                    "Exec" => action.exec = unescape(value),
                    _ => {}
                }
            }
            continue;
        }
        if group != "Desktop Entry" {
            continue;
        }
        match key {
            "Type" => kind = value,
            "Name" => app.name = unescape(value),
            "GenericName" => app.generic_name = Some(unescape(value)).filter(|v| !v.is_empty()),
            "Keywords" => app.keywords = list(value),
            "Exec" => app.exec = unescape(value),
            "Icon" => app.icon = Some(unescape(value)).filter(|v| !v.is_empty()),
            "Terminal" => app.terminal = is_true(value),
            "Actions" => named = list(value),
            "Hidden" | "NoDisplay" if is_true(value) => return None,
            "OnlyShowIn" if !names_this_desktop(value) => return None,
            "NotShowIn" if names_this_desktop(value) => return None,
            _ => {}
        }
    }
    let whole = |a: &App| !a.name.is_empty() && !a.exec.is_empty();
    app.actions = actions
        .into_iter()
        .filter(|(name, action)| whole(action) && named.iter().any(|n| n == name))
        .map(|(name, action)| App {
            id: format!("{id}:{name}"),
            generic_name: Some(app.name.clone()),
            icon: app.icon.clone(),
            terminal: app.terminal,
            ..action
        })
        .collect();
    (kind == "Application" && whole(&app)).then_some(app)
}

fn is_true(value: &str) -> bool {
    value.eq_ignore_ascii_case("true")
}

/// Undo the escapes of a string value: `\s`, `\n`, `\t`, `\r`, `\\`, `\;`.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(c @ ('\\' | ';')) => out.push(c),
            other => {
                out.push('\\');
                out.extend(other);
            }
        }
    }
    out
}

/// A `;` separated value; `\;` is a semicolon inside an item.
fn list(value: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut item = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            ';' => items.push(std::mem::take(&mut item)),
            '\\' => {
                item.push(c);
                item.extend(chars.next());
            }
            _ => item.push(c),
        }
    }
    items.push(item);
    items.iter().map(|i| unescape(i)).filter(|i| !i.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../../tests/fixtures/apps/system/applications/", $name))
        };
    }

    fn entry(body: &str) -> Option<App> {
        parse("x.desktop", &format!("[Desktop Entry]\nType=Application\n{body}"), "Hyprland")
    }

    #[test]
    fn reads_the_keys_run_needs() {
        assert_eq!(
            parse("kitty.desktop", fixture!("kitty.desktop"), "Hyprland"),
            Some(App {
                id: "kitty.desktop".into(),
                name: "kitty".into(),
                generic_name: Some("Terminal emulator".into()),
                keywords: vec![],
                exec: "kitty".into(),
                icon: Some("kitty".into()),
                terminal: false,
                actions: vec![],
            })
        );
    }

    #[test]
    fn skips_comments_and_reads_keywords_and_the_terminal_flag() {
        let vim = parse("vim.desktop", fixture!("vim.desktop"), "Hyprland").unwrap();
        assert_eq!(vim.name, "Vim");
        assert_eq!(vim.keywords, ["Text", "editor"]);
        assert_eq!(vim.exec, "vim %F");
        assert_eq!(vim.icon.as_deref(), Some("gvim"));
        assert!(vim.terminal);
    }

    #[test]
    fn only_show_in_must_name_this_desktop() {
        let text = fixture!("systemsettings.desktop");
        assert_eq!(parse("s.desktop", text, "Hyprland"), None);
        assert_eq!(parse("s.desktop", text, ""), None);
        assert!(parse("s.desktop", text, "Hyprland:KDE").is_some());
    }

    #[test]
    fn not_show_in_must_not_name_this_desktop() {
        let text = fixture!("kdesystemsettings.desktop");
        assert!(parse("k.desktop", text, "Hyprland").is_some());
        assert_eq!(parse("k.desktop", text, "Hyprland:KDE"), None);
    }

    #[test]
    fn groups_after_the_first_are_not_the_entry() {
        let app = parse("s.desktop", fixture!("systemsettings.desktop"), "KDE").unwrap();
        assert_eq!(app.name, "System Settings");
        assert_eq!(app.exec, "systemsettings");
    }

    #[test]
    fn no_display_hidden_and_other_types_are_skipped() {
        assert_eq!(parse("c.desktop", fixture!("cartes-geo-handler.desktop"), "Hyprland"), None);
        assert_eq!(parse("k.desktop", fixture!("org.kde.kded5.desktop"), "Hyprland"), None);
        assert_eq!(entry("Name=a\nExec=a\nHidden=true"), None);
        assert_eq!(parse("l.desktop", "[Desktop Entry]\nType=Link\nName=a\nExec=a", "Hyprland"), None);
        assert_eq!(parse("l.desktop", "[Desktop Entry]\nName=a\nExec=a", "Hyprland"), None);
    }

    #[test]
    fn an_entry_needs_a_name_and_something_to_start() {
        assert!(entry("Name=a\nExec=a").is_some());
        assert_eq!(entry("Name=a"), None);
        assert_eq!(entry("Exec=a"), None);
        assert_eq!(entry("Name=\nExec=a"), None);
    }

    #[test]
    fn an_action_is_an_app_that_says_whose_it_is() {
        let app = entry(
            "Name=Zen\nExec=zen %u\nIcon=zen\nActions=private;gone;empty;\n\n\
             [Desktop Action private]\nName=New Private Window\nName[fr]=x\nIcon=other\nExec=zen --private\n\
             [Desktop Action unnamed]\nName=Not in the list\nExec=zen --x\n\
             [Desktop Action empty]\nName=Starts nothing\n[Other]\nName=no\nExec=no",
        )
        .unwrap();
        assert_eq!((app.name.as_str(), app.exec.as_str()), ("Zen", "zen %u"));
        let private = App {
            id: "x.desktop:private".into(),
            name: "New Private Window".into(),
            generic_name: Some("Zen".into()),
            exec: "zen --private".into(),
            icon: Some("zen".into()),
            ..Default::default()
        };
        assert_eq!(app.actions, [private]);
    }

    #[test]
    fn translated_keys_are_ignored() {
        let app = entry("Name[fr]=un\nName=one\nGenericName[de]=zwei\nKeywords[fr]=x;\nExec=a").unwrap();
        assert_eq!(app.name, "one");
        assert_eq!(app.generic_name, None);
        assert!(app.keywords.is_empty());
    }

    #[test]
    fn value_escapes_are_undone() {
        let app = entry(r"Name=a\sb\\c\tdé\q
Exec=sh -c \\$x
Keywords=one\;two;three;").unwrap();
        assert_eq!(app.name, "a b\\c\tdé\\q");
        assert_eq!(app.exec, r"sh -c \$x");
        assert_eq!(app.keywords, ["one;two", "three"]);
    }

    #[test]
    fn tolerates_what_files_in_the_wild_do() {
        // Blanks around `=`, a capital in a boolean, keys before the group,
        // lines that are no key at all, Windows line ends.
        let app = parse(
            "x.desktop",
            "Name=before\n[Desktop Entry]\r\nType = Application\r\nName = spaced \r\nrubbish\r\nExec=a\r\nTerminal=True\r\n",
            "Hyprland",
        )
        .unwrap();
        assert_eq!(app.name, "spaced");
        assert!(app.terminal);
    }
}
