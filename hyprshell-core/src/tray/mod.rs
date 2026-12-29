//! The system tray as plain data: the programs that keep an icon in a bar.
//! They speak StatusNotifierItem on the session D-Bus and bring their menus
//! as `com.canonical.dbusmenu`. [`host`] reads both; this file is what an
//! item becomes and what a hand on it asks for, [`menu`] the same for a menu.
//!
//! The host runs while [`crate::view::ViewModel::tray`] holds: a host that
//! registers makes programs believe their icon is in sight, and some then
//! close their window to it.
//!
//! `subscriptions::tray()` hands over an [`Update`]; the shell keeps the
//! [`Tray`] in `State::tray` and the [`Orders`] in `App::tray`. The bar shows
//! the icons ([`crate::view::TrayView`]), [`pop`] is what hangs over them; both
//! send a [`Hand`] as `Message::TrayHand`. In a dry run the orders that act on
//! a program are only logged, unless the session bus is one of the bench's own.

pub mod host;
pub mod ink;
pub mod menu;
pub mod pop;

pub use host::{Host, Orders, TrayError, Update, snapshot};
pub use menu::{Menu, Row, Toggle};
pub use pop::{At, Hand, Pop};

use crate::notify::clean;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zbus::zvariant::{OwnedValue, Value};

// Longer than anything shows, short enough that no program can fill a bar.
const MAX_ID: usize = 80;
const MAX_TITLE: usize = 120;
const MAX_TIP: usize = 500;
/// A pixmap with a longer side is not an icon.
const MAX_SIDE: i32 = 1024;
/// How deep an item's own folder of icons is looked into: `hicolor/48x48/apps`.
const THEME_DEPTH: u8 = 3;
/// And how many files and folders are looked at there, at most.
const MAX_FILES: u32 = 2000;

/// Everything a tray shows.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tray {
    /// In the order they came.
    pub items: Vec<Item>,
    /// The menu that is open, of one item at most.
    pub menu: Option<Menu>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Item {
    /// Names the item in an [`Order`]: its bus name and object path. Never
    /// shown, and another one at every start of the program.
    pub key: String,
    /// The program's own name for it, the same at every start: `steam`.
    /// What a list in the config would name.
    pub id: String,
    pub title: String,
    pub status: Status,
    pub icon: Option<Icon>,
    /// Shown instead of `icon` while the status is `NeedsAttention`.
    pub attention: Option<Icon>,
    /// The one of the two that shows now, in one ink. `None`: its letter.
    pub ink: Option<ink::Mask>,
    /// Laid over the icon: a count, a mark. The bar has no room for it.
    pub overlay: Option<Icon>,
    pub tooltip: Tooltip,
    /// It has no window to raise: a plain press opens its menu.
    pub menu_only: bool,
    /// It brings a menu of its own.
    pub has_menu: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    /// Nothing to say: a tray may leave it out.
    Passive,
    /// Also what an item that names no status, or an unknown one, counts as.
    #[default]
    Active,
    NeedsAttention,
}

/// Both are empty for an item that gives none.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Tooltip {
    pub title: String,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Icon {
    /// An svg or a png, found in the item's own folder or in the icon theme.
    File(PathBuf),
    Pixels(Arc<Pixels>),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel, red first, alpha not multiplied in.
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{} pixels", self.width, self.height)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Middle,
    Right,
}

/// What a hand asks of the host. `x` and `y` are where on the screen the
/// press was: a program may open something of its own there.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Order {
    /// Raise the program. One that cannot opens its menu instead.
    Activate { key: String, x: i32, y: i32 },
    /// The lesser action, by custom the middle button.
    Secondary { key: String, x: i32, y: i32 },
    /// Open the item's menu; one without is asked to show its own.
    Context { key: String, x: i32, y: i32 },
    /// The wheel over the icon, in notches; positive is down or right.
    Scroll { key: String, delta: i32, horizontal: bool },
    /// Open the submenu of this row of the open menu.
    Under(i32),
    /// Leave the innermost open submenu.
    Back,
    /// Pick this row, and the menu closes. A row with a submenu opens it.
    Click(i32),
    /// Close the menu.
    Close,
}

impl Item {
    /// What a press on the icon asks for.
    pub fn press(&self, button: Button, x: i32, y: i32) -> Order {
        let key = self.key.clone();
        match button {
            Button::Left if !self.menu_only => Order::Activate { key, x, y },
            Button::Middle => Order::Secondary { key, x, y },
            Button::Left | Button::Right => Order::Context { key, x, y },
        }
    }

    /// The icon to draw now.
    pub fn shown(&self) -> Option<&Icon> {
        let attention = self.attention.as_ref().filter(|_| self.status == Status::NeedsAttention);
        attention.or(self.icon.as_ref())
    }

    /// What to call it: the tooltip's title, else its title, else its id.
    pub fn name(&self) -> &str {
        [&self.tooltip.title, &self.title, &self.id].into_iter().find(|s| !s.is_empty()).map_or("", |s| s)
    }

    /// The name on the bar's sheets.
    pub fn label(&self) -> String {
        self.name().to_lowercase()
    }

    /// What it says beside its name; empty when it says nothing more.
    pub fn says(&self) -> &str {
        let more = |s: &&str| !s.is_empty() && s.to_lowercase() != self.label();
        [self.tooltip.text.as_str(), &self.title].into_iter().find(more).unwrap_or("")
    }

    /// Stands in for an icon that is none: lettering has ASCII only.
    pub fn letter(&self) -> char {
        self.label().chars().find(char::is_ascii_alphanumeric).unwrap_or('?')
    }

    /// Whether a word of `[bar] tray` names it.
    pub fn is_called(&self, word: &str) -> bool {
        let word = word.trim().to_lowercase();
        !word.is_empty() && [self.own_id().unwrap_or(""), &self.title, self.name()].into_iter().any(|n| n.to_lowercase() == word)
    }

    /// The word for `[bar] tray` that names it at its next start too.
    pub fn word(&self) -> String {
        let title = Some(self.title.as_str()).filter(|t| !t.is_empty());
        self.own_id().or(title).unwrap_or(self.name()).to_lowercase()
    }

    /// Chromium, and every program made with it, only counts its icons.
    fn own_id(&self) -> Option<&str> {
        Some(self.id.as_str()).filter(|id| !id.is_empty() && !id.starts_with("chrome_status_icon"))
    }

    /// One reply to `GetAll` of `org.kde.StatusNotifierItem`, and the object
    /// path of the item's menu. Tolerant: whatever is missing or of another
    /// type is empty.
    pub(crate) fn read(key: &str, props: &HashMap<String, OwnedValue>, theme: &str) -> (Item, Option<String>) {
        let text = |name: &str, max| clean::text(string(props.get(name)), max);
        let dir = string(props.get("IconThemePath"));
        let icon = |name: &str, pixmap: &str| {
            named(string(props.get(name)), dir, theme).map(Icon::File).or_else(|| pixels(props.get(pixmap)?).map(Icon::from))
        };
        let tip = match props.get("ToolTip").map(|v| &**v) {
            Some(Value::Structure(tip)) => tip.fields(),
            _ => &[],
        };
        let menu = Some(string(props.get("Menu"))).filter(|path| path.len() > 1 && *path != "/NO_DBUSMENU");
        let mut item = Item {
            key: key.into(),
            id: text("Id", MAX_ID),
            title: text("Title", MAX_TITLE),
            status: match string(props.get("Status")) {
                "Passive" => Status::Passive,
                "NeedsAttention" => Status::NeedsAttention,
                _ => Status::Active,
            },
            icon: icon("IconName", "IconPixmap"),
            attention: icon("AttentionIconName", "AttentionIconPixmap"),
            ink: None,
            overlay: icon("OverlayIconName", "OverlayIconPixmap"),
            tooltip: Tooltip {
                title: clean::text(str_of(tip.get(2)), MAX_TITLE),
                text: clean::text(str_of(tip.get(3)), MAX_TIP),
            },
            menu_only: matches!(props.get("ItemIsMenu").map(|v| &**v), Some(Value::Bool(true))),
            has_menu: menu.is_some(),
        };
        item.ink = item.shown().and_then(ink::of);
        (item, menu.map(str::to_string))
    }
}

impl From<Pixels> for Icon {
    fn from(pixels: Pixels) -> Self {
        Icon::Pixels(Arc::new(pixels))
    }
}

fn string(value: Option<&OwnedValue>) -> &str {
    str_of(value.map(|v| &**v))
}

/// A string or an object path; anything else is empty.
pub(crate) fn str_of<'a>(value: Option<&'a Value<'_>>) -> &'a str {
    match value {
        Some(Value::Value(inner)) => str_of(Some(inner)),
        Some(Value::Str(s)) => s.as_str(),
        Some(Value::ObjectPath(path)) => path.as_str(),
        _ => "",
    }
}

/// The file of an icon an item or a menu names: in the item's own folder
/// first, then where run finds the icons of apps.
pub(crate) fn named(name: &str, dir: &str, theme: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let mut own = Vec::new();
    if dir.starts_with('/') && !name.contains('/') {
        within(Path::new(dir), name, THEME_DEPTH, &mut MAX_FILES.clone(), &mut own);
    }
    // An svg, else the heaviest png: that is the largest picture.
    let weight = |path: &PathBuf| (path.extension().is_some_and(|e| e == "svg"), path.metadata().map_or(0, |m| m.len()));
    own.into_iter().max_by_key(weight).or_else(|| crate::apps::icon::icon(name, theme))
}

/// Every `name.svg` and `name.png` in `dir`: the folder is flat, or laid out
/// as an icon theme.
fn within(dir: &Path, name: &str, depth: u8, left: &mut u32, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // A program that names `/usr/share/icons` as its own gets the theme's lookup instead.
        let Some(less) = left.checked_sub(1) else { return };
        *left = less;
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                within(&path, name, depth - 1, left, found);
            }
        } else if path.file_stem().is_some_and(|s| s == name) && path.extension().is_some_and(|e| e == "svg" || e == "png") {
            found.push(path);
        }
    }
}

/// The largest picture of an `a(iiay)`: width, height, and four bytes a
/// pixel with alpha first.
// shortcut: zvariant holds a byte array inside a variant as one `Value` per
// byte for a moment, about fifty times its size; read the property typed
// (`DeserializeValue`) if a program ever sends megabytes of pixmaps.
fn pixels(value: &Value) -> Option<Pixels> {
    let Value::Array(list) = value else { return None };
    let sized = list.iter().filter_map(|pixmap| {
        let Value::Structure(pixmap) = pixmap else { return None };
        let [Value::I32(width), Value::I32(height), Value::Array(bytes)] = pixmap.fields() else { return None };
        let fits = (1..=MAX_SIDE).contains(width) && (1..=MAX_SIDE).contains(height);
        (fits && bytes.len() as i64 == *width as i64 * *height as i64 * 4).then_some((*width, *height, bytes))
    });
    let (width, height, bytes) = sized.max_by_key(|(width, height, _)| width * height)?;
    let argb: Vec<u8> = bytes.iter().filter_map(|b| if let Value::U8(b) = b { Some(*b) } else { None }).collect();
    let rgba = argb.chunks_exact(4).flat_map(|p| [p[1], p[2], p[3], p[0]]).collect();
    Some(Pixels { width: width as u32, height: height as u32, rgba })
}

/// The items and their menus as text, for `hyprshellctl tray`.
pub fn describe(items: &[(Item, Vec<Row>)]) -> String {
    let mut out = match items.len() {
        1 => "1 item\n".to_string(),
        n => format!("{n} items\n"),
    };
    let icon = |name: &str, icon: &Option<Icon>| match icon {
        Some(Icon::File(path)) => format!(", {name} {}", path.display()),
        Some(Icon::Pixels(pixels)) => format!(", {name} {pixels:?}"),
        None => String::new(),
    };
    for (item, rows) in items {
        let status = format!("{:?}", item.status).to_lowercase();
        out += &format!("{} \"{}\" {status}", item.id, item.name());
        out += &(icon("icon", &item.icon) + &icon("attention", &item.attention) + &icon("overlay", &item.overlay));
        if !item.tooltip.text.is_empty() {
            out += &format!(", says \"{}\"", item.tooltip.text);
        }
        out += match (item.has_menu, item.menu_only) {
            (true, true) => ", only a menu\n",
            (true, false) => ", a menu\n",
            (false, _) => "\n",
        };
        menu::describe(rows, 1, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{ObjectPath, Structure};

    type Pixmap = (i32, i32, Vec<u8>);

    fn props<const N: usize>(list: [(&str, Value<'static>); N]) -> HashMap<String, OwnedValue> {
        list.into_iter().map(|(k, v)| (k.to_string(), OwnedValue::try_from(v).unwrap())).collect()
    }

    fn pixmaps(list: Vec<Pixmap>) -> Value<'static> {
        Value::from(list)
    }

    fn read(props: &HashMap<String, OwnedValue>) -> (Item, Option<String>) {
        Item::read(":1.7/StatusNotifierItem", props, "hicolor")
    }

    #[test]
    fn an_item_is_read_from_its_properties() {
        let tip: (&str, Vec<Pixmap>, &str, &str) = ("", vec![], "Chat", "<b>3</b> unread\nmessages");
        let (item, menu) = read(&props([
            ("Id", Value::from("chat")),
            ("Title", Value::from(" Chat  client ")),
            ("Status", Value::from("NeedsAttention")),
            ("Category", Value::from("Communications")),
            ("WindowId", Value::from(0u32)),
            ("IconPixmap", pixmaps(vec![(1, 1, vec![255, 1, 2, 3]), (2, 1, vec![128, 10, 20, 30, 0, 40, 50, 60])])),
            ("AttentionIconPixmap", pixmaps(vec![(1, 1, vec![9, 8, 7, 6])])),
            ("ToolTip", Value::from(Structure::from(tip))),
            ("Menu", Value::from(ObjectPath::try_from("/MenuBar").unwrap())),
            ("ItemIsMenu", Value::from(false)),
        ]));
        assert_eq!((item.key.as_str(), item.id.as_str(), item.title.as_str()), (":1.7/StatusNotifierItem", "chat", "Chat client"));
        assert_eq!(item.status, Status::NeedsAttention);
        // The larger pixmap, alpha moved to the end.
        let large = Pixels { width: 2, height: 1, rgba: vec![10, 20, 30, 128, 40, 50, 60, 0] };
        assert_eq!(item.icon, Some(Icon::from(large)));
        assert_eq!(item.attention, Some(Icon::from(Pixels { width: 1, height: 1, rgba: vec![8, 7, 6, 9] })));
        assert_eq!(item.overlay, None);
        assert_eq!(item.tooltip, Tooltip { title: "Chat".into(), text: "3 unread messages".into() });
        assert_eq!((item.menu_only, item.has_menu, menu.as_deref()), (false, true, Some("/MenuBar")));
        // While it wants attention its other icon shows, and it goes by its tooltip.
        assert_eq!(item.shown(), item.attention.as_ref());
        assert_eq!(item.name(), "Chat");
    }

    #[test]
    fn an_item_that_says_nothing_or_nonsense_is_still_an_item() {
        let (item, menu) = read(&props([]));
        assert_eq!(item, Item { key: ":1.7/StatusNotifierItem".into(), ..Item::default() });
        assert_eq!((item.shown(), item.name(), menu), (None, "", None));

        let (item, menu) = read(&props([
            ("Id", Value::from(7)),
            ("Status", Value::from("Loud")),
            ("IconPixmap", pixmaps(vec![(2, 2, vec![1, 2, 3, 4]), (0, 0, vec![]), (5000, 1, vec![0; 20000])])),
            ("OverlayIconPixmap", Value::from("none")),
            ("ToolTip", Value::from("a string")),
            // Qt's way of saying it has none; some say `/`.
            ("Menu", Value::from(ObjectPath::try_from("/NO_DBUSMENU").unwrap())),
            ("ItemIsMenu", Value::from("yes")),
        ]));
        assert_eq!(item, Item { key: ":1.7/StatusNotifierItem".into(), ..Item::default() });
        assert_eq!(menu, None);
        assert_eq!(read(&props([("Menu", Value::from("/"))])).1, None);
        // An item of libappindicator names its menu as a string at times.
        let (item, menu) = read(&props([("Menu", Value::from("/org/ayatana/NotificationItem/x/Menu")), ("Title", Value::from("x"))]));
        assert_eq!((item.has_menu, menu.as_deref(), item.name()), (true, Some("/org/ayatana/NotificationItem/x/Menu"), "x"));
    }

    #[test]
    fn a_named_icon_is_looked_for_in_the_items_own_folder_first() {
        let dir = std::env::temp_dir().join(format!("hyprshell-tray-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let small = dir.join("hicolor/16x16/apps");
        let large = dir.join("hicolor/48x48/apps");
        std::fs::create_dir_all(&small).unwrap();
        std::fs::create_dir_all(&large).unwrap();
        std::fs::write(small.join("mail.png"), [0; 10]).unwrap();
        std::fs::write(large.join("mail.png"), [0; 90]).unwrap();
        std::fs::write(large.join("mail.xpm"), [0; 900]).unwrap();
        std::fs::write(dir.join("flat.svg"), "<svg/>").unwrap();
        std::fs::write(dir.join("flat.png"), [0; 500]).unwrap();
        let folder = dir.to_str().unwrap();

        assert_eq!(named("mail", folder, "hicolor"), Some(large.join("mail.png")));
        assert_eq!(named("flat", folder, "hicolor"), Some(dir.join("flat.svg")));
        assert_eq!(named("hyprshell-test-no-such-icon", folder, "hicolor"), None);
        assert_eq!(named("", folder, "hicolor"), None);
        // A folder without end is given up, not searched to its end.
        let mut found = Vec::new();
        within(&dir, "mail", THEME_DEPTH, &mut 3, &mut found);
        assert!(found.len() < 2);
        // A name is never a way out of the folder.
        assert_eq!(named("../flat", &format!("{folder}/hicolor"), "hicolor"), None);
        // Without a folder, a path is the icon itself, as for an app.
        let flat = dir.join("flat.svg");
        assert_eq!(named(flat.to_str().unwrap(), "", "hicolor"), Some(flat));

        let (item, _) = read(&props([
            ("IconName", Value::from("mail")),
            ("IconThemePath", Value::from(folder.to_string())),
            ("IconPixmap", pixmaps(vec![(1, 1, vec![1, 2, 3, 4])])),
            ("OverlayIconName", Value::from("hyprshell-test-no-such-icon")),
            ("OverlayIconPixmap", pixmaps(vec![(1, 1, vec![1, 2, 3, 4])])),
        ]));
        assert_eq!(item.icon, Some(Icon::File(large.join("mail.png"))), "a name that is found wins over the pixels");
        assert_eq!(item.overlay, Some(Icon::from(Pixels { width: 1, height: 1, rgba: vec![2, 3, 4, 1] })));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_press_is_an_order() {
        let item = Item { key: "k".into(), has_menu: true, ..Item::default() };
        let key = || "k".to_string();
        assert_eq!(item.press(Button::Left, 3, 4), Order::Activate { key: key(), x: 3, y: 4 });
        assert_eq!(item.press(Button::Middle, 3, 4), Order::Secondary { key: key(), x: 3, y: 4 });
        assert_eq!(item.press(Button::Right, 3, 4), Order::Context { key: key(), x: 3, y: 4 });
        let menu_only = Item { menu_only: true, ..item };
        assert_eq!(menu_only.press(Button::Left, 3, 4), Order::Context { key: key(), x: 3, y: 4 });
    }

    #[test]
    fn an_item_has_a_name_a_word_and_a_letter() {
        let tip = |title: &str, text: &str| Tooltip { title: title.into(), text: text.into() };
        let chat = Item { id: "Chat-Client".into(), title: "Chat".into(), tooltip: tip("Chat", "3 Unread"), ..Item::default() };
        assert_eq!((chat.label().as_str(), chat.says(), chat.letter(), chat.word().as_str()), ("chat", "3 Unread", 'c', "chat-client"));
        assert!(["chat", "CHAT", " chat-client "].into_iter().all(|word| chat.is_called(word)));
        assert!(["", "cha", "mail"].into_iter().all(|word| !chat.is_called(word)));
        // Its title says more than its name.
        let vpn = Item { id: "vpn".into(), title: "Connected, Zurich".into(), tooltip: tip("Proton VPN", ""), ..Item::default() };
        assert_eq!((vpn.label().as_str(), vpn.says()), ("proton vpn", "Connected, Zurich"));
        // An id that counts the icons of the program names nobody.
        let electron = Item { id: "chrome_status_icon_1".into(), tooltip: tip("Discord", ""), ..Item::default() };
        assert_eq!((electron.word().as_str(), electron.says()), ("discord", ""));
        assert!(!electron.is_called("chrome_status_icon_1"));
        assert_eq!((Item { title: "\u{e9}t\u{e9}".into(), ..Item::default() }.letter(), Item::default().letter()), ('t', '?'));
    }

    #[test]
    fn the_items_as_text() {
        let chat = Item {
            id: "chat".into(),
            title: "Chat".into(),
            status: Status::NeedsAttention,
            icon: Some(Icon::from(Pixels { width: 22, height: 22, rgba: vec![] })),
            tooltip: Tooltip { title: String::new(), text: "3 unread".into() },
            has_menu: true,
            ..Item::default()
        };
        let bare = Item { id: "bare".into(), icon: Some(Icon::File("/x/bare.svg".into())), ..Item::default() };
        let rows = vec![Row { id: 1, label: "quit".into(), enabled: true, ..Row::default() }];
        assert_eq!(
            describe(&[(chat, rows), (bare, vec![])]),
            "2 items\nchat \"Chat\" needsattention, icon 22x22 pixels, says \"3 unread\", a menu\n  quit\nbare \"bare\" active, icon /x/bare.svg\n"
        );
        assert_eq!(describe(&[]), "0 items\n");
    }
}
