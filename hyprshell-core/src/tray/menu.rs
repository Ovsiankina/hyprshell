//! The menu of a tray item: a tree of rows, read from one reply to
//! `GetLayout` of `com.canonical.dbusmenu`.

use super::{Icon, Pixels, named, str_of};
use crate::notify::clean;
use zbus::zvariant::{Dict, Value};

const MAX_LABEL: usize = 120;
/// More rows or levels than these are left out: no menu on a screen has them.
const MAX_ROWS: usize = 1000;
const MAX_DEPTH: u8 = 8;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Menu {
    /// The key of the item it belongs to.
    pub item: String,
    /// The first level.
    pub rows: Vec<Row>,
    /// The ids of the submenus that are open, outermost first.
    pub path: Vec<i32>,
}

/// A row that is not visible is not in the tree, and no level starts, ends
/// or goes on with two separators.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Row {
    /// Names the row in an order. Never shown.
    pub id: i32,
    /// Without the mark of its mnemonic. Empty for a separator.
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub toggle: Option<Toggle>,
    pub icon: Option<Icon>,
    /// Its submenu.
    pub rows: Vec<Row>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Toggle {
    /// One of a group, else a box of its own.
    pub radio: bool,
    /// `None`: neither, as the box over a group that is partly on.
    pub on: Option<bool>,
}

impl Menu {
    /// The rows of the innermost open submenu; the first level when none is.
    pub fn shown(&self) -> &[Row] {
        self.path.iter().fold(&self.rows[..], |rows, id| rows.iter().find(|r| r.id == *id).map_or(&[], |r| &r.rows[..]))
    }

    /// A row anywhere in the tree, and the ids of the rows it lies under.
    pub fn find(&self, id: i32) -> Option<(&Row, Vec<i32>)> {
        fn within(rows: &[Row], id: i32) -> Option<(&Row, Vec<i32>)> {
            rows.iter().find_map(|row| match row.id == id {
                true => Some((row, vec![])),
                false => within(&row.rows, id).map(|(found, mut path)| {
                    path.insert(0, row.id);
                    (found, path)
                }),
            })
        }
        within(&self.rows, id)
    }

    /// New rows for the same menu: what was open stays open as far as it is
    /// still there.
    pub(crate) fn renew(&mut self, rows: Vec<Row>) {
        self.rows = rows;
        let mut level = &self.rows;
        let open = self.path.iter().take_while(|id| match level.iter().find(|r| r.id == **id && !r.rows.is_empty()) {
            Some(row) => {
                level = &row.rows;
                true
            }
            None => false,
        });
        let open = open.count();
        self.path.truncate(open);
    }
}

/// The children of the root of a layout, each `(ia{sv}av)` in a variant.
/// `dir` is the item's own folder of icons.
pub(crate) fn rows<'a>(children: impl IntoIterator<Item = &'a Value<'static>>, dir: &str, theme: &str) -> Vec<Row> {
    level(children.into_iter(), dir, theme, MAX_DEPTH, &mut 0)
}

fn level<'a>(children: impl Iterator<Item = &'a Value<'static>>, dir: &str, theme: &str, depth: u8, count: &mut usize) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for child in children {
        let mut child = child;
        while let Value::Value(inner) = child {
            child = inner;
        }
        let Value::Structure(node) = child else { continue };
        let [Value::I32(id), Value::Dict(props), Value::Array(children)] = node.fields() else { continue };
        let separator = text(props, "type") == "separator";
        let hidden = matches!(prop(props, "visible"), Some(Value::Bool(false)));
        // A separator after nothing, or after another, separates nothing.
        if hidden || *count >= MAX_ROWS || (separator && out.last().is_none_or(|row| row.separator)) {
            continue;
        }
        *count += 1;
        let state = match prop(props, "toggle-state") {
            Some(Value::I32(0)) => Some(false),
            Some(Value::I32(1)) => Some(true),
            _ => None,
        };
        let icon = || {
            let file = named(text(props, "icon-name"), dir, theme).map(Icon::File);
            file.or_else(|| png(&bytes(prop(props, "icon-data")?)).map(Icon::from))
        };
        out.push(Row {
            id: *id,
            label: if separator { String::new() } else { label(text(props, "label")) },
            enabled: !separator && !matches!(prop(props, "enabled"), Some(Value::Bool(false))),
            separator,
            toggle: match text(props, "toggle-type") {
                "checkmark" => Some(Toggle { radio: false, on: state }),
                "radio" => Some(Toggle { radio: true, on: state }),
                _ => None,
            },
            icon: if separator { None } else { icon() },
            rows: match depth {
                0 => Vec::new(),
                _ => level(children.inner().iter(), dir, theme, depth - 1, count),
            },
        });
    }
    if out.last().is_some_and(|row| row.separator) {
        out.pop();
    }
    out
}

fn prop<'a>(props: &'a Dict<'_, '_>, name: &str) -> Option<&'a Value<'a>> {
    let (_, value) = props.iter().find(|(key, _)| matches!(key, Value::Str(key) if key.as_str() == name))?;
    Some(if let Value::Value(inner) = value { &**inner } else { value })
}

fn text<'a>(props: &'a Dict<'_, '_>, name: &str) -> &'a str {
    str_of(prop(props, name))
}

fn bytes(value: &Value) -> Vec<u8> {
    let Value::Array(list) = value else { return Vec::new() };
    list.iter().filter_map(|b| if let Value::U8(b) = b { Some(*b) } else { None }).collect()
}

/// `_Open` is `Open` with its `O` underlined; `__` is one underscore.
fn label(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '_' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    clean::text(&out, MAX_LABEL)
}

/// The picture of a row comes as a png file in the message itself.
pub(super) fn png(bytes: &[u8]) -> Option<Pixels> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Pixels { width: info.width, height: info.height, rgba })
}

/// The rows as indented lines, for `hyprshellctl tray`.
pub(crate) fn describe(rows: &[Row], depth: usize, out: &mut String) {
    for row in rows {
        let mark = match row.toggle {
            _ if row.separator => "---",
            Some(Toggle { radio: false, on: Some(true) }) => "[x] ",
            Some(Toggle { radio: false, on: Some(false) }) => "[ ] ",
            Some(Toggle { radio: false, on: None }) => "[-] ",
            Some(Toggle { radio: true, on: Some(true) }) => "(x) ",
            Some(Toggle { radio: true, .. }) => "( ) ",
            None => "",
        };
        let off = if row.enabled || row.separator { "" } else { " (off)" };
        let picture = if row.icon.is_some() { " (icon)" } else { "" };
        *out += &format!("{}{mark}{}{off}{picture}\n", "  ".repeat(depth), row.label);
        describe(&row.rows, depth + 1, out);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use zbus::zvariant::Structure;

    /// One node of a layout, as it lies among its parent's children.
    pub(crate) fn node<const N: usize>(id: i32, props: [(&'static str, Value<'static>); N], children: Vec<Value<'static>>) -> Value<'static> {
        let props: HashMap<&str, Value<'static>> = HashMap::from(props);
        Value::from(Structure::from((id, props, children)))
    }

    pub(crate) fn plain(id: i32, label: &'static str) -> Value<'static> {
        node(id, [("label", Value::from(label))], vec![])
    }

    fn separator(id: i32) -> Value<'static> {
        node(id, [("type", Value::from("separator"))], vec![])
    }

    /// A 2 x 1 png: an opaque red and a half clear blue pixel.
    pub(crate) fn picture() -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&[255, 0, 0, 255, 0, 0, 255, 128]).unwrap();
        out
    }

    fn labels(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| if r.separator { "-" } else { r.label.as_str() }).collect()
    }

    #[test]
    fn mnemonics_leave_the_label() {
        assert_eq!(label("_Open"), "Open");
        assert_eq!(label("Save _As…"), "Save As…");
        assert_eq!(label("snake__case_"), "snake_case");
        assert_eq!(label(" two\n lines "), "two lines");
        assert_eq!(label(&"x".repeat(300)).chars().count(), MAX_LABEL);
    }

    #[test]
    fn a_layout_becomes_rows() {
        let children = vec![
            node(1, [("label", Value::from("_Show")), ("icon-data", Value::from(picture()))], vec![]),
            node(2, [("label", Value::from("Muted")), ("toggle-type", Value::from("checkmark")), ("toggle-state", Value::from(1))], vec![]),
            node(3, [("label", Value::from("Away")), ("toggle-type", Value::from("radio")), ("toggle-state", Value::from(0))], vec![]),
            node(4, [("label", Value::from("Some")), ("toggle-type", Value::from("checkmark")), ("toggle-state", Value::from(-1))], vec![]),
            node(5, [("label", Value::from("Update")), ("enabled", Value::from(false))], vec![]),
            node(
                6,
                [("label", Value::from("More")), ("children-display", Value::from("submenu"))],
                vec![node(7, [("label", Value::from("Deeper"))], vec![plain(8, "Deepest")])],
            ),
        ];
        let rows = rows(&children, "", "hicolor");
        assert_eq!(labels(&rows), ["Show", "Muted", "Away", "Some", "Update", "More"]);
        let red_and_blue = Pixels { width: 2, height: 1, rgba: vec![255, 0, 0, 255, 0, 0, 255, 128] };
        assert_eq!(rows[0], Row { id: 1, label: "Show".into(), enabled: true, icon: Some(Icon::from(red_and_blue)), ..Row::default() });
        assert_eq!(rows[1].toggle, Some(Toggle { radio: false, on: Some(true) }));
        assert_eq!(rows[2].toggle, Some(Toggle { radio: true, on: Some(false) }));
        assert_eq!(rows[3].toggle, Some(Toggle { radio: false, on: None }));
        assert!(!rows[4].enabled && rows[4].toggle.is_none());
        assert_eq!((rows[5].rows[0].id, rows[5].rows[0].rows[0].label.as_str()), (7, "Deepest"));
    }

    #[test]
    fn hidden_rows_and_idle_separators_are_left_out() {
        let hidden = |id| node(id, [("label", Value::from("hidden")), ("visible", Value::from(false))], vec![]);
        let children = vec![
            separator(1),
            plain(2, "a"),
            separator(3),
            hidden(4),
            separator(5),
            plain(6, "b"),
            separator(7),
            hidden(8),
            // Not a node at all.
            Value::from("junk"),
        ];
        let rows = rows(&children, "", "hicolor");
        assert_eq!(labels(&rows), ["a", "-", "b"]);
        assert!(!rows[1].enabled, "nobody picks a separator");
    }

    #[test]
    fn a_menu_without_end_ends() {
        let mut deep = plain(100, "bottom");
        for id in (0..20).rev() {
            deep = node(id, [("label", Value::from("level"))], vec![deep]);
        }
        let mut row = &rows(&[deep], "", "hicolor")[0];
        let mut levels = 1;
        while let Some(next) = row.rows.first() {
            (row, levels) = (next, levels + 1);
        }
        assert_eq!(levels, MAX_DEPTH as usize + 1);

        let wide: Vec<_> = (0..1500).map(|id| plain(id, "row")).collect();
        assert_eq!(rows(&wide, "", "hicolor").len(), MAX_ROWS);
    }

    fn menu() -> Menu {
        let children = vec![plain(1, "a"), node(2, [("label", Value::from("b"))], vec![node(3, [("label", Value::from("c"))], vec![plain(4, "d")])])];
        Menu { item: "k".into(), rows: rows(&children, "", "hicolor"), path: vec![] }
    }

    #[test]
    fn the_open_submenu_is_what_shows() {
        let mut menu = menu();
        assert_eq!(labels(menu.shown()), ["a", "b"]);
        let (row, path) = menu.find(4).unwrap();
        assert_eq!((row.label.as_str(), &path[..]), ("d", &[2, 3][..]));
        assert_eq!(menu.find(1).unwrap().1, [0; 0]);
        assert!(menu.find(9).is_none());
        menu.path = vec![2, 3];
        assert_eq!(labels(menu.shown()), ["d"]);
        menu.path = vec![2, 9];
        assert_eq!(labels(menu.shown()), [""; 0]);
    }

    #[test]
    fn new_rows_keep_open_what_is_still_there() {
        let mut open = menu();
        open.path = vec![2, 3];
        let same = open.rows.clone();
        open.renew(same);
        assert_eq!(open.path, [2, 3]);
        // The inner submenu went: its row is a plain one now.
        open.renew(rows(&[node(2, [("label", Value::from("b"))], vec![plain(3, "c")])], "", "hicolor"));
        assert_eq!((open.path.clone(), labels(open.shown())), (vec![2], vec!["c"]));
        open.renew(Vec::new());
        assert_eq!(open.path, [0; 0]);
    }

    #[test]
    fn the_rows_as_text() {
        let children = vec![
            node(1, [("label", Value::from("on")), ("toggle-type", Value::from("checkmark")), ("toggle-state", Value::from(1))], vec![]),
            node(2, [("label", Value::from("one")), ("toggle-type", Value::from("radio")), ("toggle-state", Value::from(1))], vec![]),
            node(3, [("label", Value::from("gone")), ("enabled", Value::from(false)), ("icon-data", Value::from(picture()))], vec![]),
            separator(4),
            node(5, [("label", Value::from("more"))], vec![plain(6, "inner")]),
        ];
        let mut out = String::new();
        describe(&rows(&children, "", "hicolor"), 1, &mut out);
        assert_eq!(out, "  [x] on\n  (x) one\n  gone (off) (icon)\n  ---\n  more\n    inner\n");
    }
}
