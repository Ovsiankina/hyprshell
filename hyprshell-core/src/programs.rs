//! The shell's colors for the programs beside it: GTK, Qt, kitty and VS Code,
//! `[apps]` in the config. Only colors, never a font or a shape.
//!
//! A program gets a file of the shell's own where it can read one, and one
//! line or two keys in the user's file, which stays otherwise as it is. Before
//! the first change the user's file is copied to `apps` in the shell's state
//! folder. Turned off, the line goes, the keys say what the copy says, and
//! the shell's own file is deleted.
//!
//! Wiring: [`follow`] blocks and does nothing when every file is right, so it
//! runs off the loop whenever the colors or the list may be others.

use crate::color::{Hsl, Rgba};
use crate::config::{self, Mode};
use crate::control::{Runner, dry_run};
use crate::theme::Palette;
use jsonc_parser::ast::Value;
use jsonc_parser::common::Ranged;
use serde::{Deserialize, Serialize};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

/// Where a dry run keeps what it writes: a folder in the place of the home.
const HOME: &str = "HYPRSHELL_APPS_HOME";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Program {
    Gtk,
    Qt,
    Kitty,
    Vscode,
}

impl Program {
    pub const ALL: [Self; 4] = [Self::Gtk, Self::Qt, Self::Kitty, Self::Vscode];

    pub fn name(self) -> &'static str {
        match self {
            Self::Gtk => "gtk",
            Self::Qt => "qt",
            Self::Kitty => "kitty",
            Self::Vscode => "vs code",
        }
    }

    pub fn key(self) -> &'static str {
        if self == Self::Vscode { "vscode" } else { self.name() }
    }

    /// When it takes other colors.
    pub fn when(self) -> &'static str {
        match self {
            Self::Gtk | Self::Qt => "when a program opens",
            Self::Kitty | Self::Vscode => "at once",
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Apps {
    pub follow: Vec<Program>,
    /// kitty and VS Code keep the dark ground of code by day, else they have the ground of the day.
    pub editors_dark: bool,
}

impl Default for Apps {
    fn default() -> Self {
        Self { follow: Program::ALL.to_vec(), editors_dark: true }
    }
}

impl Apps {
    pub fn problems(&self) -> Option<String> {
        let twice = self.follow.iter().enumerate().find(|(i, p)| self.follow[..*i].contains(p));
        twice.map(|(_, p)| format!("apps.follow lists {} twice", p.key()))
    }

    pub fn turn(&mut self, program: Program) {
        let on = |p: &Program| self.follow.contains(p) != (*p == program);
        self.follow = Program::ALL.into_iter().filter(on).collect();
    }

    /// For the row in the color menu.
    pub fn says(&self) -> String {
        match self.follow.len() {
            0 => "none".into(),
            4 => "all 4".into(),
            n => format!("{n} of 4"),
        }
    }
}

/// What terminals and editors get on top of the palette.
struct Code<'a> {
    p: &'a Palette,
    bg: Rgba,
    fg: Rgba,
    fg_2: Rgba,
    bg_2: Rgba,
    line: Rgba,
    accent: Rgba,
    selection: Rgba,
    term: [Rgba; 16],
    word: Rgba,
    name: Rgba,
    text: Rgba,
}

impl<'a> Code<'a> {
    fn of(p: &'a Palette, dark: bool) -> Self {
        let (bg, fg, fg_2) = if dark { (p.well, p.on_well, p.on_well_2) } else { (p.ground, p.ink, p.ink_2) };
        let bg_2 = bg.mix(fg, 0.07);
        let reads = |c: Rgba, ratio: f64| c.readable(&[bg, bg_2], ratio);
        let l = if dark { 0.62 } else { 0.4 };
        let hue = |h: f64, s: f64, l: f64| reads(Hsl { h, s, l }.rgba(), 4.5);
        let calm = [
            bg.mix(fg, 0.2),
            hue(352.0, 0.82, l),
            hue(145.0, 0.6, l),
            reads(p.swirl[2], 4.5),
            reads(p.accent_fill, 4.5), // blue has no ink of its own, and a mix of two is in neither's style
            reads(p.accent_fill, 4.5),
            reads(p.swirl[1], 4.5),
            fg_2,
        ];
        let term = std::array::from_fn(|i| match i {
            0..8 => calm[i],
            8 => bg.mix(fg, 0.42),
            15 => fg,
            _ => reads(calm[i - 8].mix(fg, 0.3), 4.5),
        });
        Self {
            p,
            bg,
            fg,
            fg_2,
            bg_2,
            line: bg.mix(fg, 0.16),
            accent: reads(p.accent_fill, 4.5),
            selection: bg.mix(p.accent_fill, 0.42),
            term,
            word: reads(p.accent_fill, 5.0),
            name: reads(p.swirl[1], 5.0),
            text: reads(p.swirl[2], 5.0),
        }
    }

    fn kitty(&self) -> String {
        let p = self.p;
        let named = [
            ("foreground", self.fg),
            ("background", self.bg),
            ("cursor", self.accent),
            ("selection_foreground", self.fg),
            ("selection_background", self.selection),
            ("url_color", self.name),
            ("active_border_color", p.accent_fill),
            ("inactive_border_color", self.line),
            ("active_tab_background", p.accent_fill),
            ("active_tab_foreground", p.on_accent),
            ("inactive_tab_background", self.bg_2),
            ("inactive_tab_foreground", self.fg_2),
        ];
        let named = named.iter().map(|(name, c)| format!("{name} {}\n", c.hex().to_lowercase()));
        let term = self.term.iter().enumerate().map(|(i, c)| format!("color{i} {}\n", c.hex().to_lowercase()));
        named.chain(term).collect()
    }

    /// The two keys of the settings and what they say.
    fn vscode(&self) -> [(&'static str, String); 2] {
        let p = self.p;
        let named = [
            ("editor.background", self.bg),
            ("editor.foreground", self.fg),
            ("editor.lineHighlightBackground", self.bg_2),
            ("editor.selectionBackground", self.selection),
            ("editorCursor.foreground", self.accent),
            ("editorLineNumber.foreground", self.fg_2),
            ("sideBar.background", self.bg_2),
            ("sideBar.foreground", self.fg),
            ("activityBar.background", self.bg_2),
            ("activityBar.foreground", self.fg),
            ("titleBar.activeBackground", self.bg_2),
            ("tab.activeBackground", self.bg),
            ("tab.inactiveBackground", self.bg_2),
            ("tab.activeBorderTop", p.accent_fill),
            ("statusBar.background", p.accent_fill),
            ("statusBar.foreground", p.on_accent),
            ("button.background", p.accent_fill),
            ("button.foreground", p.on_accent),
            ("badge.background", p.swirl[1]),
            ("badge.foreground", p.swirl[1].letters()),
            ("list.activeSelectionBackground", self.selection),
            ("focusBorder", self.accent),
            ("terminal.background", self.bg),
        ];
        let object = |all: Vec<(String, Rgba)>| {
            let lines: Vec<_> = all.iter().map(|(name, c)| format!("    \"{name}\": \"{}\"", c.hex())).collect();
            format!("{{\n{}\n  }}", lines.join(",\n"))
        };
        let names = ["Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White"];
        let term = names.iter().enumerate().flat_map(|(i, name)| {
            [(format!("terminal.ansi{name}"), self.term[i]), (format!("terminal.ansiBright{name}"), self.term[i + 8])]
        });
        let window = named.iter().map(|(name, c)| (name.to_string(), *c)).chain(term).collect();
        let code = [
            ("keywords", self.word),
            ("functions", self.name),
            ("types", self.name),
            ("strings", self.text),
            ("numbers", self.text),
            ("comments", self.fg_2.readable(&[self.bg, self.bg_2], 4.5)),
        ];
        let code = code.iter().map(|(name, c)| (name.to_string(), *c)).collect();
        [("workbench.colorCustomizations", object(window)), ("editor.tokenColorCustomizations", object(code))]
    }
}

fn gtk(p: &Palette) -> Vec<(String, Rgba)> {
    let pairs = [
        ("window", p.ground, p.ink),
        ("view", p.plate_hi, p.ink),
        ("headerbar", p.plate, p.ink),
        ("sidebar", p.plate, p.ink),
        ("card", p.plate, p.ink),
        ("dialog", p.plate, p.ink),
        ("popover", p.plate, p.ink),
        ("accent", p.accent_fill, p.on_accent),
        ("destructive", p.red, p.on_red),
    ];
    let all = pairs.into_iter().flat_map(|(of, bg, fg)| [(format!("{of}-bg-color"), bg), (format!("{of}-fg-color"), fg)]);
    all.chain([("accent-color".into(), p.accent)]).collect()
}

fn gtk_4(p: &Palette) -> String {
    let all: String = gtk(p).iter().map(|(name, c)| format!("  --{name}: {};\n", c.hex())).collect();
    format!(":root {{\n{all}}}\n")
}

/// GTK 3 knows no variables, and its themes write the names with `_`.
fn gtk_3(p: &Palette) -> String {
    gtk(p).iter().map(|(name, c)| format!("@define-color {} {};\n", name.replace('-', "_"), c.hex())).collect()
}

/// The roles of `QPalette`, in its order.
fn qt(p: &Palette) -> String {
    let on = [
        p.ink, p.plate, p.plate_hi, p.plate, p.slit, p.slit, p.ink, p.on_accent, p.ink, p.plate_hi, p.ground, p.slit,
        p.accent_fill, p.on_accent, p.accent, p.accent, p.plate, p.plate, p.plate, p.ink, p.ink_2, p.accent,
    ];
    let mut off = on;
    for text in [0, 6, 8] {
        off[text] = p.ink_2;
    }
    off[12] = p.slit;
    let list = |all: [Rgba; 22]| all.map(|c| format!("#ff{}", c.hex()[1..].to_lowercase())).join(", ");
    format!("[ColorScheme]\nactive_colors={0}\ninactive_colors={0}\ndisabled_colors={1}\n", list(on), list(off))
}

/// The color sets of a KDE program: section, key, value.
fn kde(p: &Palette) -> Vec<(&'static str, &'static str, String)> {
    let term = Code::of(p, false).term;
    let sets = [
        ("Colors:Window", p.ground, p.plate),
        ("Colors:View", p.plate_hi, p.plate),
        ("Colors:Button", p.plate, p.plate_hi),
        ("Colors:Header", p.plate, p.ground),
        // KConfig's way to write a group in a group.
        ("Colors:Header][Inactive", p.plate, p.ground),
        ("Colors:Complementary", p.plate, p.ground),
        ("Colors:Tooltip", p.plate, p.ground),
        ("Colors:Selection", p.accent_fill, p.accent_fill),
    ];
    let set = |(section, bg, alternate): (&'static str, Rgba, Rgba)| {
        let selected = bg == p.accent_fill;
        let on = |c: Rgba| if selected { p.on_accent } else { c };
        let reads = |i: usize| on(term[i].readable(&[bg, alternate], 4.5));
        [
            ("BackgroundNormal", bg),
            ("BackgroundAlternate", alternate),
            ("DecorationFocus", p.accent_fill),
            ("DecorationHover", p.accent_fill),
            ("ForegroundNormal", on(p.ink)),
            ("ForegroundInactive", on(p.ink_2)),
            ("ForegroundActive", on(p.accent)),
            ("ForegroundLink", on(p.accent)),
            ("ForegroundVisited", on(p.accent)),
            ("ForegroundNegative", reads(1)),
            ("ForegroundPositive", reads(2)),
            ("ForegroundNeutral", reads(3)),
        ]
        .map(|(key, c)| (section, key, c.hex().to_lowercase()))
    };
    sets.into_iter().flat_map(set).collect()
}

/// What the shell changes in a file of the user's.
enum Edit {
    /// A line at the end, where it wins over what is above it.
    Line(&'static str),
    /// Section, key and value.
    Ini(Vec<(&'static str, &'static str, String)>),
    /// Keys of an object with comments.
    Json([(&'static str, String); 2]),
}

impl Edit {
    fn put(&self, text: &str) -> Result<String, String> {
        match self {
            Self::Line(line) if text.lines().any(|l| l.trim() == *line) => Ok(text.into()),
            Self::Line(line) => Ok(format!("{text}{}{line}\n", if text.is_empty() || text.ends_with('\n') { "" } else { "\n" })),
            Self::Ini(keys) => Ok(keys.iter().fold(text.to_string(), |text, (section, key, value)| ini_set(&text, section, key, Some(value)))),
            // The last one first: each goes to the top.
            Self::Json(keys) => keys.iter().rev().try_fold(text.to_string(), |text, (key, value)| json_set(&text, key, Some(value))),
        }
    }

    /// Undone, with what `before` said.
    fn take(&self, text: &str, before: &str) -> Result<String, String> {
        match self {
            Self::Line(line) => Ok(text.split_inclusive('\n').filter(|l| l.trim() != *line).collect()),
            Self::Ini(keys) => {
                Ok(keys.iter().fold(text.to_string(), |text, (section, key, _)| ini_set(&text, section, key, ini_get(before, section, key))))
            }
            Self::Json(keys) => keys.iter().try_fold(text.to_string(), |text, (key, _)| {
                let old = json_find(before, key)?.value;
                json_set(&text, key, old.map(|range| &before[range]))
            }),
        }
    }
}

/// The lines of a section, and the one of a key in it.
fn ini_find(lines: &[&str], section: &str, key: &str) -> Option<(usize, Option<usize>)> {
    let head = lines.iter().position(|l| l.trim().strip_prefix('[').and_then(|l| l.strip_suffix(']')) == Some(section))?;
    let own = lines[head + 1..].iter().take_while(|l| !l.trim_start().starts_with('['));
    let at = own.enumerate().find(|(_, l)| l.split_once('=').is_some_and(|(k, _)| k.trim() == key));
    Some((head, at.map(|(i, _)| head + 1 + i)))
}

fn ini_get<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let lines: Vec<_> = text.lines().collect();
    let at = ini_find(&lines, section, key)?.1?;
    lines[at].split_once('=').map(|(_, value)| value.trim())
}

fn ini_set(text: &str, section: &str, key: &str, value: Option<&str>) -> String {
    let mut lines: Vec<_> = text.lines().collect();
    let (said, title) = (format!("{key}={}", value.unwrap_or_default()), format!("[{section}]"));
    match (ini_find(&lines, section, key), value) {
        (Some((_, Some(at))), Some(_)) => lines[at] = &said,
        (Some((_, Some(at))), None) => drop(lines.remove(at)),
        (Some((head, None)), Some(_)) => lines.insert(head + 1, &said),
        (None, Some(_)) => lines.extend([title.as_str(), said.as_str()]),
        (_, None) => {}
    }
    lines.iter().flat_map(|l| [*l, "\n"]).collect()
}

struct Found {
    /// Behind the brace that opens the settings.
    inside: usize,
    empty: bool,
    /// The key with its value, and the value alone.
    whole: Option<std::ops::Range<usize>>,
    value: Option<std::ops::Range<usize>>,
}

fn json_find(text: &str, key: &str) -> Result<Found, String> {
    let parsed = jsonc_parser::parse_to_ast(text, &Default::default(), &Default::default()).map_err(|e| e.to_string())?;
    match parsed.value {
        None => Ok(Found { inside: 0, empty: true, whole: None, value: None }),
        Some(Value::Object(all)) => {
            // Of two with one name the last one counts.
            let own = all.properties.iter().rev().find(|p| p.name.as_str() == key);
            let range = |r: jsonc_parser::common::Range| r.start..r.end;
            Ok(Found {
                inside: all.range.start + 1,
                empty: all.properties.is_empty(),
                whole: own.map(|p| range(p.range())),
                value: own.map(|p| range(p.value.range())),
            })
        }
        Some(_) => Err("the settings are not an object".into()),
    }
}

/// The settings with this value for a key, or without the key. Every other
/// byte stays.
fn json_set(text: &str, key: &str, value: Option<&str>) -> Result<String, String> {
    let found = json_find(text, key)?;
    let mut new = text.to_string();
    match (found.whole.zip(found.value), value) {
        (Some((_, old)), Some(value)) => new.replace_range(old, value),
        (Some((whole, _)), None) => {
            let start = text[..whole.start].trim_end().len();
            let rest = &text[whole.end..];
            let comma = rest.trim_start().starts_with(',').then(|| rest.find(',').unwrap_or_default() + 1);
            new.replace_range(start..whole.end + comma.unwrap_or_default(), "");
        }
        // Nothing but blanks and comments.
        (None, Some(value)) if found.inside == 0 => {
            let gap = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
            new = format!("{text}{gap}{{\n  \"{key}\": {value}\n}}\n");
        }
        (None, Some(value)) => {
            let end = match (found.empty, text[found.inside..].starts_with('}')) {
                (false, _) => ",",
                (true, true) => "\n",
                (true, false) => "",
            };
            new.insert_str(found.inside, &format!("\n  \"{key}\": {value}{end}"));
        }
        (None, None) => {}
    }
    // A comment between a value and its comma, for one: rather nothing than
    // settings that cannot be read.
    json_find(&new, key).map_err(|e| format!("not written, it would break the file: {e}"))?;
    Ok(new)
}

/// One program's files.
struct Place {
    /// What is there when the program is used; GTK's folders are made.
    needs: Option<&'static str>,
    own: Option<(&'static str, String)>,
    theirs: String,
    edit: Edit,
}

impl Program {
    fn places(self, home: &Home, p: &Palette, dark: bool) -> Vec<Place> {
        let import = || Edit::Line("@import url(\"hyprshell.css\");");
        match self {
            Self::Gtk => vec![
                Place { needs: None, own: Some(("gtk-4.0/hyprshell.css", gtk_4(p))), theirs: "gtk-4.0/gtk.css".into(), edit: import() },
                Place { needs: None, own: Some(("gtk-3.0/hyprshell.css", gtk_3(p))), theirs: "gtk-3.0/gtk.css".into(), edit: import() },
            ],
            Self::Qt => {
                let scheme = "qt6ct/colors/hyprshell.conf";
                let path = home.config.join(scheme).to_string_lossy().into_owned();
                let keys = vec![("Appearance", "custom_palette", "true".to_string()), ("Appearance", "color_scheme_path", path)];
                vec![
                    Place { needs: Some("qt6ct"), own: Some((scheme, qt(p))), theirs: "qt6ct/qt6ct.conf".into(), edit: Edit::Ini(keys) },
                    // What is read with QT_QPA_PLATFORMTHEME=kde, and by KDE's programs.
                    Place { needs: Some("kdeglobals"), own: None, theirs: "kdeglobals".into(), edit: Edit::Ini(kde(p)) },
                ]
            }
            Self::Kitty => vec![Place {
                needs: Some("kitty"),
                own: Some(("kitty/hyprshell.conf", Code::of(p, dark).kitty())),
                theirs: "kitty/kitty.conf".into(),
                edit: Edit::Line("include hyprshell.conf"),
            }],
            Self::Vscode => ["Code/User", "Code - OSS/User", "VSCodium/User"]
                .map(|user| Place { needs: Some(user), own: None, theirs: format!("{user}/settings.json"), edit: Edit::Json(Code::of(p, dark).vscode()) })
                .into(),
        }
    }
}

/// Where the programs look, and where the copies are.
pub struct Home {
    config: PathBuf,
    copies: PathBuf,
    /// Nothing is written below these: the user's own home, in a dry run.
    never: Vec<PathBuf>,
}

impl Home {
    /// The user's. In a dry run the folder `HYPRSHELL_APPS_HOME`, or nothing.
    pub fn find() -> Option<Self> {
        if dry_run() {
            return Some(Self::bench(Path::new(&std::env::var_os(HOME)?)));
        }
        let named = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
        let config = named.or_else(|| Some(std::env::home_dir()?.join(".config")))?;
        Some(Self { config, copies: config::state_dir()?.join("apps"), never: vec![] })
    }

    fn bench(root: &Path) -> Self {
        let users = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        let uid = rustix::process::getuid().as_raw().to_string();
        let own = users.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|l| l.get(2) == Some(&uid.as_str()));
        let homes = [std::env::home_dir(), own.and_then(|l| l.get(5).map(PathBuf::from))];
        let never = homes.into_iter().flatten().flat_map(|h| [std::fs::canonicalize(&h).unwrap_or_default(), h]);
        Self { config: root.join(".config"), copies: root.join(".local/state/hyprshell/apps"), never: never.filter(|h| h.is_absolute()).collect() }
    }

    /// The path when it may be written.
    fn allowed<'a>(&self, path: &'a Path) -> std::io::Result<&'a Path> {
        let real = config::real(path);
        // What is not there yet is where its nearest folder is.
        let there = real.ancestors().find_map(|p| std::fs::canonicalize(p).ok()).unwrap_or_default();
        let inside = |p: &Path| self.never.iter().any(|home| p.starts_with(home));
        if inside(&real) || inside(&there) || (!self.never.is_empty() && !path.is_absolute()) {
            return Err(Error::new(ErrorKind::PermissionDenied, "a dry run writes nothing into the user's home"));
        }
        Ok(path)
    }

    fn write(&self, path: &Path, text: &str) -> std::io::Result<()> {
        config::write_atomic(self.allowed(path)?, text)
    }

    fn remove(&self, path: &Path) -> std::io::Result<()> {
        match std::fs::remove_file(self.allowed(path)?) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn copy(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(self.allowed(to)?.parent().unwrap_or(to))?;
        match std::fs::copy(from, to) {
            Err(e) if e.kind() == ErrorKind::NotFound => std::fs::write(to, ""),
            other => other.map(drop),
        }
    }

    /// Whether anything was another one.
    fn give(&self, place: &Place) -> Result<bool, String> {
        if place.needs.is_some_and(|path| !self.config.join(path).exists()) {
            return Ok(false);
        }
        let theirs = self.config.join(&place.theirs);
        let failed = |path: &Path| { let path = path.display().to_string(); move |e: Error| format!("{path}: {e}") };
        let text = read(&theirs).map_err(failed(&theirs))?;
        let new = place.edit.put(&text).map_err(|e| format!("{}: {e}", theirs.display()))?;
        let mut changed = false;
        if let Some((own, colors)) = &place.own {
            let own = self.config.join(own);
            if read(&own).map_err(failed(&own))? != *colors {
                self.write(&own, colors).map_err(failed(&own))?;
                changed = true;
            }
        }
        let copy = self.copies.join(&place.theirs);
        if !copy.exists() {
            self.copy(&theirs, &copy).map_err(failed(&copy))?;
        }
        if new != text {
            self.write(&theirs, &new).map_err(failed(&theirs))?;
            changed = true;
        }
        Ok(changed)
    }

    /// What was there before comes back; what the user changed since stays.
    fn take_back(&self, place: &Place) -> Result<bool, String> {
        let copy = self.copies.join(&place.theirs);
        if !copy.exists() {
            return Ok(false);
        }
        let theirs = self.config.join(&place.theirs);
        let failed = |path: &Path| { let path = path.display().to_string(); move |e: Error| format!("{path}: {e}") };
        let before = read(&copy).map_err(failed(&copy))?;
        let text = read(&theirs).map_err(failed(&theirs))?;
        let new = place.edit.take(&text, &before).map_err(|e| format!("{}: {e}", theirs.display()))?;
        // The shell made the file, and nothing of the user's came in.
        let blank = before.is_empty() && matches!(new.split_whitespace().collect::<String>().as_str(), "" | "{}" | "[Appearance]");
        match () {
            () if blank => self.remove(&theirs).map_err(failed(&theirs))?,
            () if new != text => self.write(&theirs, &new).map_err(failed(&theirs))?,
            () => {}
        }
        if let Some((own, _)) = &place.own {
            let own = self.config.join(own);
            self.remove(&own).map_err(failed(&own))?;
        }
        // Another copy when it follows again; this one stays for the user.
        let mut old = copy.clone().into_os_string();
        old.push("~");
        std::fs::rename(self.allowed(&copy).map_err(failed(&copy))?, old).map_err(failed(&copy))?;
        Ok(true)
    }
}

/// A file that is not there is empty.
fn read(path: &Path) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

/// Every program of the list has the colors after this, and every other one
/// what it had before. What did not work, a line each. Blocks.
pub fn follow(home: &Home, apps: &Apps, colors: &config::Colors, run: &dyn Runner) -> Vec<String> {
    let p = Palette::of(colors);
    let night = colors.mode == Mode::Night;
    let mut problems = Vec::new();
    for program in Program::ALL {
        let on = apps.follow.contains(&program);
        let mut changed = false;
        for place in program.places(home, &p, apps.editors_dark || night) {
            match if on { home.give(&place) } else { home.take_back(&place) } {
                Ok(new) => changed |= new,
                Err(e) => problems.push(format!("{}: {e}", program.name())),
            }
        }
        if changed {
            tracing::info!("colors: {} {}", program.name(), if on { "follows" } else { "has its own again" });
            tell(program, on, night, home, run);
        }
    }
    problems
}

/// What a program has to hear besides its files. Without the program there is
/// nobody to tell.
fn tell(program: Program, on: bool, night: bool, home: &Home, run: &dyn Runner) {
    let said = match program {
        // Every kitty reads its files again.
        Program::Kitty => run.run(&["pkill", "-USR1", "-x", "kitty"]).map(drop),
        Program::Gtk => prefer(on, night, home, run),
        // KDE's programs read kdeglobals again: the toolbars at the first, the rest at the second, where 0 is the palette.
        Program::Qt => [
            &["/kdeglobals", "--signal", "org.kde.kconfig.notify.ConfigChanged", "@a{saay} {'Colors:Header': [b'BackgroundNormal']}"][..],
            &["/KGlobalSettings", "--signal", "org.kde.KGlobalSettings.notifyChange", "0", "0"],
        ]
        .iter()
        .try_for_each(|signal| run.run(&[&["gdbus", "emit", "--session", "--object-path"], *signal].concat()).map(drop)),
        Program::Vscode => Ok(()),
    };
    if let Err(e) = said {
        tracing::debug!("{}: {e}", program.name());
    }
}

/// Light or dark, for every program that asks the desktop.
fn prefer(on: bool, night: bool, home: &Home, run: &dyn Runner) -> Result<(), crate::control::RunError> {
    let key = ["org.gnome.desktop.interface", "color-scheme"];
    let kept = home.copies.join("color-scheme");
    let scheme = if on {
        if !kept.exists() {
            let was = run.run(&["gsettings", "get", key[0], key[1]])?;
            let was = was.trim().trim_matches('\'');
            if let Err(e) = home.write(&kept, was) {
                tracing::warn!("{}: {e}", kept.display());
            }
        }
        if night { "prefer-dark" } else { "prefer-light" }.to_string()
    } else {
        let was = read(&kept).unwrap_or_default();
        let _ = home.remove(&kept);
        was
    };
    if scheme.is_empty() { Ok(()) } else { run.run(&["gsettings", "set", key[0], key[1], &scheme]).map(drop) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Colors, Ground};
    use crate::control::RunError;
    use std::sync::Mutex;

    fn hex(s: &str) -> Rgba {
        Rgba::parse_hex(s).unwrap()
    }

    /// What the prototype's `appFile` gives for these colors.
    #[test]
    fn every_file_is_the_designs() {
        let design: serde_json::Value = serde_json::from_str(include_str!("programs-design.json")).unwrap();
        let night = Colors { mode: Mode::Night, ..Colors::default() };
        let swirl = [hex("#6F1FD0"), hex("#C04020"), hex("#2060E0"), hex("#ECE8CB")];
        let own = Colors { accent: Some(hex("#0A7F3C")), swirl: Some(swirl), ..Colors::default() };
        for (name, colors, dark) in [("day", &Colors::default(), true), ("night", &night, true), ("follow", &Colors::default(), false), ("own", &own, true)] {
            let p = Palette::of(colors);
            let says = |k: &str| design[name][k].as_str().unwrap();
            let gtk_said = says("gtk").split_once('\n').unwrap().1;
            assert_eq!(gtk_4(&p), gtk_said, "{name}");
            assert_eq!(qt(&p), says("qt"), "{name}");
            assert!(gtk_3(&p).starts_with(&format!("@define-color window_bg_color {};\n", p.ground.hex())));
            // The prototype has them on the plate by day and on a well of its own, David wants the ground.
            let p = Palette { ground: p.plate, well: hex("#1B1026"), ..p };
            // Its blue is a mix of two inks, David wants the accent there, as in magenta.
            let said = |k: &str| {
                let color = |i: usize| says("kitty").lines().find_map(|l| l.strip_prefix(&format!("color{i} "))).unwrap();
                [(4, 5), (12, 13)].iter().fold(says(k).to_string(), |all, (blue, magenta)| {
                    let (from, to) = (color(*blue), color(*magenta));
                    all.replace(from, to).replace(&from.to_uppercase(), &to.to_uppercase())
                })
            };
            assert_eq!(Code::of(&p, dark).kitty(), said("kitty"), "{name}");
            assert_eq!(Edit::Json(Code::of(&p, dark).vscode()).put("").unwrap(), said("vscode"), "{name}");
        }
    }

    /// `ls` prints folders in blue. Between a blue accent and a red ink that was magenta, in neither.
    #[test]
    fn blue_in_a_terminal_is_the_accent() {
        let swirl = Some(["#0A0100", "#610900", "#C71B00", "#1100B3"].map(hex));
        let own = Colors { mode: Mode::Night, swirl, accent: Some(hex("#0002F5")), ground: Some(Ground::One(hex("#000000"))), ..Colors::default() };
        let kitty = Code::of(&Palette::of(&own), true).kitty();
        assert!(kitty.contains("\ncolor4 #6b6dff\n") && kitty.contains("\ncolor12 #9292ef\n"), "{kitty}");
    }

    #[test]
    fn kitty_and_vscode_stand_on_the_shells_ground() {
        let swirl = Some(["#000000", "#520800", "#801100", "#C72400"].map(hex));
        let own = Colors { mode: Mode::Night, swirl, accent: Some(hex("#AD1100")), ground: Some(Ground::One(hex("#000000"))), ..Colors::default() };
        let each = Ground::Each { day: Some(hex("#F4E8E8")), night: Some(hex("#1A0505")) };
        for (colors, dark, ground) in [
            (own.clone(), true, "#000000"),
            (Colors { mode: Mode::Day, ..own.clone() }, true, "#000000"),
            (Colors { ground: Some(each), ..own.clone() }, true, "#1A0505"),
            (Colors { mode: Mode::Day, ground: Some(each), ..own }, false, "#F4E8E8"),
            (Colors::default(), false, "#DFDEC0"),
            (Colors { mode: Mode::Night, ..Colors::default() }, true, "#17121F"),
        ] {
            let p = Palette::of(&colors);
            assert!(Code::of(&p, dark).kitty().contains(&format!("\nbackground {}\n", ground.to_lowercase())), "{ground}");
            assert!(Code::of(&p, dark).vscode()[0].1.contains(&format!("\"editor.background\": \"{ground}\"")), "{ground}");
            assert!(colors.mode == Mode::Day && dark || p.ground.hex() == ground);
        }
    }

    #[derive(Default)]
    struct Said(Mutex<Vec<String>>);

    impl Runner for Said {
        fn run(&self, argv: &[&str]) -> Result<String, RunError> {
            self.0.lock().unwrap().push(argv.join(" "));
            Ok("'default'\n".into())
        }

        fn start(&self, _: &[&str]) -> Result<(), RunError> {
            unreachable!()
        }
    }

    impl Said {
        fn since(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    /// A home below the folder for temporary files, never the user's.
    struct Bench(PathBuf);

    impl Bench {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("hyprshell-programs-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for folder in ["qt6ct", "kitty", "Code/User"] {
                std::fs::create_dir_all(root.join(".config").join(folder)).unwrap();
            }
            Self(root)
        }

        fn put(&self, path: &str, text: &str) {
            std::fs::create_dir_all(self.0.join(".config").join(path).parent().unwrap()).unwrap();
            std::fs::write(self.0.join(".config").join(path), text).unwrap();
        }

        fn get(&self, path: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(".config").join(path)).ok()
        }

        /// Every file below `.config`.
        fn all(&self) -> Vec<(String, String)> {
            fn walk(dir: &Path, all: &mut Vec<PathBuf>) {
                for entry in std::fs::read_dir(dir).unwrap().flatten() {
                    if entry.path().is_dir() { walk(&entry.path(), all) } else { all.push(entry.path()) }
                }
            }
            let mut files = Vec::new();
            walk(&self.0.join(".config"), &mut files);
            files.sort();
            files.iter().map(|f| (f.strip_prefix(&self.0).unwrap().display().to_string(), std::fs::read_to_string(f).unwrap())).collect()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const SETTINGS: &str = "// mine\n{\n  \"a\": [1, 2,], // one\n  \"editor.tokenColorCustomizations\": { \"strings\": \"#111111\" /* so */ },\n  \"b\": \"{\",\n}\n";
    const TOLD: [&str; 2] = [
        "gdbus emit --session --object-path /kdeglobals --signal org.kde.kconfig.notify.ConfigChanged @a{saay} {'Colors:Header': [b'BackgroundNormal']}",
        "gdbus emit --session --object-path /KGlobalSettings --signal org.kde.KGlobalSettings.notifyChange 0 0",
    ];
    const QT: &str = "[Appearance]\ncolor_scheme_path=/usr/share/x.conf\nstyle=Fusion\n\n[Fonts]\ncustom_palette=no\n";

    #[test]
    fn on_adds_only_the_colors_and_off_gives_back_what_was_there() {
        let bench = Bench::new("both");
        bench.put("gtk-4.0/gtk.css", "button { color: red; }");
        bench.put("kitty/kitty.conf", "font_size 12\nbackground #000000\n");
        bench.put("qt6ct/qt6ct.conf", QT);
        bench.put("Code/User/settings.json", SETTINGS);
        let before = bench.all();
        let (home, run) = (Home::bench(&bench.0), Said::default());
        let (all, day) = (Apps::default(), Colors::default());

        assert_eq!(follow(&home, &all, &day, &run), [""; 0]);
        assert_eq!(bench.get("gtk-4.0/gtk.css").unwrap(), "button { color: red; }\n@import url(\"hyprshell.css\");\n");
        assert_eq!(bench.get("gtk-3.0/gtk.css").unwrap(), "@import url(\"hyprshell.css\");\n");
        assert_eq!(bench.get("kitty/kitty.conf").unwrap(), "font_size 12\nbackground #000000\ninclude hyprshell.conf\n");
        let scheme = bench.0.join(".config/qt6ct/colors/hyprshell.conf");
        assert_eq!(
            bench.get("qt6ct/qt6ct.conf").unwrap(),
            format!("[Appearance]\ncustom_palette=true\ncolor_scheme_path={}\nstyle=Fusion\n\n[Fonts]\ncustom_palette=no\n", scheme.display())
        );
        let settings = bench.get("Code/User/settings.json").unwrap();
        assert!(settings.starts_with("// mine\n{\n  \"workbench.colorCustomizations\": {\n    \"editor.background\": \"#17121F\""), "{settings}");
        assert!(settings.contains("  \"a\": [1, 2,], // one\n  \"editor.tokenColorCustomizations\": {\n    \"keywords\""), "{settings}");
        assert_eq!(run.since(), [
            "gsettings get org.gnome.desktop.interface color-scheme",
            "gsettings set org.gnome.desktop.interface color-scheme prefer-light",
            TOLD[0],
            TOLD[1],
            "pkill -USR1 -x kitty",
        ]);

        // The same again: nothing is written and nobody is told.
        let made = std::fs::metadata(&scheme).unwrap().modified().unwrap();
        assert_eq!(follow(&home, &all, &day, &run), [""; 0]);
        assert_eq!((run.since(), std::fs::metadata(&scheme).unwrap().modified().unwrap()), (vec![], made));

        // Night: another accent for kitty, everything for gtk.
        assert_eq!(follow(&home, &all, &Colors { mode: Mode::Night, ..day.clone() }, &run), [""; 0]);
        assert_eq!(run.since()[0], "gsettings set org.gnome.desktop.interface color-scheme prefer-dark");
        assert!(bench.get("gtk-3.0/hyprshell.css").unwrap().contains("window_bg_color #17121F"));

        // A line of the user's own meanwhile stays.
        bench.put("kitty/kitty.conf", "font_size 12\nbackground #000000\ninclude hyprshell.conf\nfont_size 13\n");
        assert_eq!(follow(&home, &Apps { follow: vec![], ..all.clone() }, &day, &run), [""; 0]);
        assert_eq!(run.since(), ["gsettings set org.gnome.desktop.interface color-scheme default", TOLD[0], TOLD[1], "pkill -USR1 -x kitty"]);
        let mut after = before.clone();
        after.iter_mut().find(|f| f.0.contains("kitty")).unwrap().1.push_str("font_size 13\n");
        after.iter_mut().find(|f| f.0.contains("gtk")).unwrap().1.push('\n');
        assert_eq!(bench.all(), after);
        assert_eq!(follow(&home, &Apps { follow: vec![], ..all }, &day, &run), [""; 0]);
        assert_eq!(run.since(), [""; 0]);
    }

    #[test]
    fn a_program_that_is_not_here_gets_no_file_and_one_file_that_is_broken_stops_only_its_own() {
        let bench = Bench::new("broken");
        std::fs::remove_dir(bench.0.join(".config/qt6ct")).unwrap();
        bench.put("Code/User/settings.json", "{ \"a\": ");
        let (home, run) = (Home::bench(&bench.0), Said::default());
        let problems = follow(&home, &Apps::default(), &Colors::default(), &run);
        assert!(problems.len() == 1 && problems[0].starts_with("vs code: "), "{problems:?}");
        assert_eq!(bench.get("Code/User/settings.json").unwrap(), "{ \"a\": ");
        assert_eq!(bench.get("qt6ct/colors/hyprshell.conf"), None);
        assert!(bench.get("kitty/hyprshell.conf").is_some());
        // What the shell made is gone when nobody follows.
        bench.put("Code/User/settings.json", "");
        follow(&home, &Apps::default(), &Colors::default(), &run);
        follow(&home, &Apps { follow: vec![], ..Apps::default() }, &Colors::default(), &run);
        assert_eq!(bench.all(), []);
    }

    #[test]
    fn kde_programs_get_the_colors_in_kdeglobals_and_open_ones_are_told() {
        let kde = "[Colors:Header][Inactive]\nBackgroundNormal=#1d1d1e\n\n[Colors:Window]\nBackgroundNormal=#1d1d1e\nForegroundNormal=#c6c6c6\n\n[General]\nColorScheme=Mine\n\n[KDE]\nwidgetStyle=Darkly\n";
        let bench = Bench::new("kde");
        bench.put("kdeglobals", kde);
        let (home, run) = (Home::bench(&bench.0), Said::default());
        let only = Apps { follow: vec![Program::Qt], ..Apps::default() };
        for colors in [Colors::default(), Colors { mode: Mode::Night, ..Colors::default() }] {
            let p = Palette::of(&colors);
            assert_eq!(follow(&home, &only, &colors, &run), [""; 0]);
            let new = bench.get("kdeglobals").unwrap();
            let says = |section, key| Rgba::parse_hex(ini_get(&new, section, key).unwrap()).unwrap().hex();
            assert_eq!(says("Colors:Window", "BackgroundNormal"), p.ground.hex());
            assert_eq!(says("Colors:Window", "ForegroundNormal"), p.ink.hex());
            assert_eq!(says("Colors:View", "BackgroundNormal"), p.plate_hi.hex());
            assert_eq!(says("Colors:Header][Inactive", "BackgroundNormal"), p.plate.hex());
            assert_eq!(says("Colors:Selection", "BackgroundNormal"), p.accent_fill.hex());
            assert!(new.contains("[KDE]\nwidgetStyle=Darkly\n"), "{new}");
            assert_eq!(ini_get(&new, "General", "ColorScheme"), Some("Mine"));
            assert_eq!(run.since(), TOLD);
            assert_eq!((follow(&home, &only, &colors, &run), run.since()), (vec![], vec![]));
        }
        follow(&home, &Apps { follow: vec![], ..only }, &Colors::default(), &run);
        let after = bench.get("kdeglobals").unwrap();
        assert!(after.starts_with(kde), "{after}");
        assert_eq!((ini_get(&after, "Colors:View", "BackgroundNormal"), run.since()), (None, TOLD.map(String::from).to_vec()));
    }

    #[test]
    fn a_dry_run_never_writes_into_the_users_home() {
        let mine = std::env::home_dir().unwrap();
        let link = std::env::temp_dir().join(format!("hyprshell-programs-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&mine, &link).unwrap();
        for root in [mine.clone(), mine.join("no-such-folder"), link.clone(), PathBuf::from("here")] {
            let home = Home::bench(&root);
            for path in [home.config.join("gtk-4.0/hyprshell.css"), home.copies.join("x")] {
                assert_eq!(home.allowed(&path).unwrap_err().kind(), ErrorKind::PermissionDenied, "{}", path.display());
            }
        }
        std::fs::remove_file(&link).unwrap();
        // One file that leads there.
        let bench = Bench::new("link");
        std::os::unix::fs::symlink(mine.join("no-such-file"), bench.0.join(".config/kitty/kitty.conf")).unwrap();
        let home = Home::bench(&bench.0);
        assert!(home.allowed(&bench.0.join(".config/kitty/kitty.conf")).is_err());
        assert!(home.allowed(&bench.0.join(".config/kitty/hyprshell.conf")).is_ok());
    }

    #[test]
    fn settings_with_comments_keep_every_other_byte() {
        let set = |text: &str, value: Option<&str>| json_set(text, "k", value).unwrap();
        assert_eq!(set("{}", Some("1")), "{\n  \"k\": 1\n}");
        assert_eq!(set("{\n}\n", Some("1")), "{\n  \"k\": 1\n}\n");
        assert_eq!(set("{ \"a\": 1 }", Some("1")), "{\n  \"k\": 1, \"a\": 1 }");
        assert_eq!(set("{ \"k\": 0, /* k */ \"a\": 1 }", Some("{}")), "{ \"k\": {}, /* k */ \"a\": 1 }");
        assert_eq!(set("{\n  \"k\": 0,\n  \"a\": 1\n}", None), "{\n  \"a\": 1\n}");
        assert_eq!(set("{\n  \"a\": 1,\n  \"k\": 0\n}", None), "{\n  \"a\": 1,\n}");
        assert!(json_set("[1]", "k", Some("1")).is_err());
        let odd = "{ \"a\": 1, \"k\": 0 /* x */, \"b\": 1 }";
        assert!(json_set(odd, "k", None).is_err_and(|e| e.contains("would break")));
    }

    #[test]
    fn the_list_says_how_many_and_keeps_its_order() {
        let mut apps = Apps::default();
        assert_eq!(apps.says(), "all 4");
        apps.turn(Program::Gtk);
        apps.turn(Program::Kitty);
        assert_eq!((apps.says(), apps.follow.as_slice()), ("2 of 4".into(), &[Program::Qt, Program::Vscode][..]));
        apps.turn(Program::Gtk);
        assert_eq!(apps.follow, [Program::Gtk, Program::Qt, Program::Vscode]);
        assert_eq!(Apps { follow: vec![], ..apps.clone() }.says(), "none");
        assert!(Apps { follow: vec![Program::Gtk, Program::Gtk], ..apps }.problems().unwrap().contains("gtk twice"));
    }
}
