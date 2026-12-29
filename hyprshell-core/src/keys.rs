//! The keybinds Hyprland really has, as plain data for a cheatsheet.
//!
//! `j/binds` alone is not enough. With the Lua config its `dispatcher` is only
//! `HL.Dispatcher(exec_cmd)` or `function: 0x…`, and its `arg` is a number: the
//! place of the bind's function in Lua's registry. The command is an upvalue
//! of that function, and [`ASK`] reads them all, in one batch with the binds,
//! so that no reload can come in between. It changes nothing in Hyprland. With
//! a `hyprland.conf` the two fields say it themselves.
//!
//! Nothing draws this yet: it waits for its design. `hyprshellctl keys` prints
//! it. To wire a widget: call [`read`] on the blocking pool when the sheet
//! opens, and again on `Event::ConfigReloaded` while it is open; keep the
//! [`Sheet`] and show [`Sheet::filter`] of what is typed.

use crate::hypr::{self, HyprError};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;

/// All binds, in groups. No group is empty.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sheet {
    pub groups: Vec<Group>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Group {
    /// What its binds act on, or the submap they need.
    pub title: String,
    /// In the order of the config.
    pub binds: Vec<Bind>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Bind {
    /// The modifiers, then the key: `["super", "shift", "s"]`.
    pub keys: Vec<String>,
    pub when: When,
    /// Its description, or else the same as `does`.
    pub says: String,
    /// The command, or the words for what Hyprland itself does. On one line.
    pub does: String,
    pub described: bool,
    /// Goes on while the key is held.
    pub repeats: bool,
    /// Works on the lock screen too.
    pub locked: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Pressed,
    Released,
    /// After the key was held for a while.
    Held,
}

impl Bind {
    /// The keys as one text: `super + shift + s`.
    pub fn chord(&self) -> String {
        let when = match self.when {
            When::Pressed => "",
            When::Released => " (released)",
            When::Held => " (held)",
        };
        self.keys.join(" + ") + when
    }

    /// One typed letter means that key: a text has almost every letter in it.
    fn has(&self, word: &str) -> bool {
        self.keys.iter().any(|k| k == word)
            || word.chars().nth(1).is_some()
                && [&self.chord(), &self.says, &self.does].iter().any(|text| text.to_lowercase().contains(word))
    }
}

impl Sheet {
    /// The binds that have every typed word in their keys, their description,
    /// their command or the title of their group.
    pub fn filter(&self, typed: &str) -> Sheet {
        let typed = typed.to_lowercase();
        let words: Vec<&str> = typed.split(|c: char| c.is_whitespace() || c == '+').filter(|w| !w.is_empty()).collect();
        let keep = |group: &Group| {
            let titled = |word: &str| word.len() > 1 && group.title.contains(word);
            let binds = group.binds.iter().filter(|b| words.iter().all(|w| titled(w) || b.has(w))).cloned().collect();
            Group { title: group.title.clone(), binds }
        };
        Sheet { groups: self.groups.iter().map(keep).filter(|g| !g.binds.is_empty()).collect() }
    }
}

/// What `hyprshellctl keys` prints.
impl fmt::Display for Sheet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for group in &self.groups {
            writeln!(f, "{}", group.title)?;
            let rows: Vec<(String, &str)> = group.binds.iter().map(|b| (b.chord(), b.says.as_str())).collect();
            let width = rows.iter().map(|(chord, _)| chord.chars().count()).max().unwrap_or(0);
            for (chord, says) in rows {
                writeln!(f, "  {chord:width$}  {says}")?;
            }
        }
        Ok(())
    }
}

/// Every function Lua's registry holds and what it was made with: records end
/// in `\30`, fields in `\31`. The first field is the place, each other one
/// starts with its kind. No `;` in it: Hyprland cuts a batch there.
const ASK: &str = r#"return (function()
local all = {}
for place, f in pairs(debug.getregistry()) do
  if math.type(place) == "integer" and type(f) == "function" then
    local out = { place }
    local info = debug.getinfo(f, "S")
    if info.what == "C" then
      for n = 1, 8 do
        local name, v = debug.getupvalue(f, n)
        if not name then break end
        local kind = type(v)
        out[#out + 1] = kind == "string" and "s" .. v or kind == "number" and string.format("n%.14g", v) or kind == "boolean" and "b" .. tostring(v) or "-"
      end
    else
      out[#out + 1] = "f" .. (info.source:match("^@.*/(.-)$") or info.short_src) .. ":" .. info.linedefined
    end
    all[#all + 1] = table.concat(out, "\31") .. "\30"
  end
end
return table.concat(all)
end)()"#;

fn request() -> String {
    format!("[[BATCH]]j/binds;repl {ASK}")
}

/// The binds of a Lua config whose line ends in `-- [hyprshell]`: the keys,
/// and the bind's description. Words behind the tag take its place.
pub fn tagged(lua: &str) -> Vec<(String, String)> {
    let quoted = |text: &str| text.split_once('"').and_then(|(_, rest)| rest.split_once('"')).map(|(words, _)| words.to_string());
    let line = |line: &str| {
        let (bind, words) = line.trim().split_once("-- [hyprshell]")?;
        let keys = quoted(bind.strip_prefix("hl.bind(")?)?;
        let says = match words.trim() {
            "" => bind.split_once("description =").and_then(|(_, rest)| quoted(rest)).unwrap_or_default(),
            words => words.into(),
        };
        let held = if bind.contains("long_press = true") { " (held)" } else { "" };
        let keys: Vec<String> = keys.split('+').map(|key| key_name(key.trim(), 0)).collect();
        Some((keys.join(" + ") + held, says.to_lowercase()))
    };
    lua.lines().filter_map(line).collect()
}

/// Ask the running Hyprland. Blocking.
pub fn read() -> Result<Sheet, HyprError> {
    parse(&hypr::request(&request())?).map_err(|source| HyprError::Json { request: "j/binds".into(), source })
}

/// One entry of `j/binds`. It does not say `transparent`, `ignore_mods`,
/// `click`, `drag` or a device.
// shortcut: of a bind on several plain keys at once (`a + b`) it names the
// last one only; the rest is nowhere in the reply, look again when it is.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Raw {
    modmask: u32,
    submap: String,
    /// A word, not a boolean like the others.
    submap_universal: String,
    /// As it was written. Empty with a keycode and for `catchall`.
    key: String,
    keycode: u32,
    catch_all: bool,
    description: String,
    dispatcher: String,
    arg: String,
    repeat: bool,
    locked: bool,
    release: bool,
    #[serde(rename = "longPress")]
    long_press: bool,
}

/// What a dispatcher was made with.
#[derive(Clone, PartialEq, Debug)]
enum Value {
    Text(String),
    Number(f64),
    Bool(bool),
    Nothing,
    /// The bind runs a function of the config, written here.
    Function(String),
}

fn values(reply: &str) -> HashMap<&str, Vec<Value>> {
    let value = |field: &str| {
        let Some((kind, rest)) = field.split_at_checked(1) else { return Value::Nothing };
        match kind {
            "s" => Value::Text(rest.into()),
            "n" => rest.parse().map_or(Value::Nothing, Value::Number),
            "b" => Value::Bool(rest == "true"),
            "f" => Value::Function(rest.into()),
            _ => Value::Nothing,
        }
    };
    reply
        .split_terminator('\u{1e}')
        .filter_map(|record| {
            let mut fields = record.split('\u{1f}');
            Some((fields.next()?, fields.map(value).collect()))
        })
        .collect()
}

/// In the order they are listed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Shell,
    Windows,
    Workspaces,
    Media,
    Programs,
    Session,
    Other,
}

impl Kind {
    fn title(self) -> &'static str {
        match self {
            Kind::Shell => "shell",
            Kind::Windows => "windows",
            Kind::Workspaces => "workspaces",
            Kind::Media => "sound and light",
            Kind::Programs => "programs",
            Kind::Session => "session",
            Kind::Other => "other",
        }
    }
}

fn parse(reply: &str) -> Result<Sheet, serde_json::Error> {
    // A batch puts this between its answers. JSON has no such gap inside.
    let (binds, made_with) = reply.split_once("\n\n\n").unwrap_or((reply, ""));
    let raws: Vec<Raw> = serde_json::from_str(binds)?;
    let made_with = values(made_with);

    // Some keep every bind in a submap of their own that is always on. So the
    // one with the most binds is the one in use, whatever its name.
    let mut sizes: Vec<(&str, usize)> = Vec::new();
    for raw in &raws {
        match sizes.iter_mut().find(|(name, _)| *name == raw.submap) {
            Some((_, n)) => *n += 1,
            None => sizes.push((&raw.submap, 1)),
        }
    }
    let home = sizes.iter().rev().max_by_key(|(_, n)| *n).map_or("", |(name, _)| *name);

    let mut kinds: Vec<(Kind, Bind)> = Vec::new();
    let mut submaps: Vec<Group> = Vec::new();
    for raw in &raws {
        let (kind, bind) = bind(raw, made_with.get(raw.arg.as_str()).map_or(&[], Vec::as_slice));
        if raw.submap == home || raw.submap_universal == "true" {
            kinds.push((kind, bind));
            continue;
        }
        let title = format!("in {}", if raw.submap.is_empty() { "default" } else { &raw.submap });
        match submaps.iter_mut().find(|g| g.title == title) {
            Some(group) => group.binds.push(bind),
            None => submaps.push(Group { title, binds: vec![bind] }),
        }
    }
    kinds.sort_by_key(|(kind, _)| *kind);
    let mut groups: Vec<Group> = kinds
        .chunk_by(|a, b| a.0 == b.0)
        .map(|part| Group { title: part[0].0.title().into(), binds: part.iter().map(|(_, bind)| bind.clone()).collect() })
        .collect();
    groups.append(&mut submaps);
    Ok(Sheet { groups })
}

fn bind(raw: &Raw, values: &[Value]) -> (Kind, Bind) {
    let (kind, does) = action(raw, values);
    // Commands may be whole scripts. Their lines become one.
    let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let (does, description) = (line(&does), line(&raw.description));
    let key = if raw.catch_all { "any key".into() } else { key_name(&raw.key, raw.keycode) };
    // `Super_L` alone has the bit of super as well: the key says it already.
    let itself = |modifier: &str| key.strip_prefix("left ").or(key.strip_prefix("right ")) == Some(modifier);
    let mut keys: Vec<String> = modifiers(raw.modmask).into_iter().filter(|m| !itself(m)).map(String::from).collect();
    keys.push(key);
    let when = match (raw.long_press, raw.release) {
        (true, _) => When::Held,
        (_, true) => When::Released,
        _ => When::Pressed,
    };
    let described = !description.is_empty();
    let says = if described { description } else { does.clone() };
    (kind, Bind { keys, when, says, does, described, repeats: raw.repeat, locked: raw.locked })
}

/// What a bind does, in words, and the group that puts it in.
fn action(raw: &Raw, values: &[Value]) -> (Kind, String) {
    if raw.dispatcher.starts_with("function") {
        let at = match values {
            [Value::Function(at)] => format!("a function at {at}"),
            _ => "a function".into(),
        };
        return (Kind::Other, at);
    }
    let lua = raw.dispatcher.strip_prefix("HL.Dispatcher(").and_then(|d| d.strip_suffix(')'));
    let name = lua.unwrap_or(&raw.dispatcher);
    let words = name.replace('_', " ");
    let texts: Vec<&str> = match lua {
        Some(_) => values.iter().filter_map(|v| if let Value::Text(t) = v { Some(t.as_str()) } else { None }).collect(),
        None => vec![raw.arg.as_str()],
    };
    let first = texts.first().copied().unwrap_or("");

    if name.starts_with("exec") {
        let command = if first.is_empty() { &words } else { first };
        return (command_kind(&raw.key, command), command.into());
    }
    if name == "global" {
        return (Kind::Shell, if first.is_empty() { words } else { first.into() });
    }
    // How each one is made: LuaBindingsDispatchers.cpp of 0.57.2.
    let does = match (name, values) {
        // An offset such as `+1` counts workspaces or monitors: not known.
        ("focus", [Value::Text(to)]) if is_workspace(to) => format!("focus workspace {to}"),
        ("move", [Value::Text(to), ..]) if is_workspace(to) => format!("move to workspace {to}"),
        ("move", [Value::Text(to), ..]) => format!("move to {to}"),
        ("focus", [Value::Number(n)]) | ("move" | "swap", [Value::Number(n), _]) => format!("{name} {}", direction(*n)),
        ("move" | "resize", [Value::Number(x), Value::Number(y), Value::Bool(by), _]) => {
            format!("{name} {} {x} {y}", if *by { "by" } else { "to" })
        }
        ("swap", [Value::Bool(next), _]) => format!("swap {}", if *next { "next" } else { "previous" }),
        ("fullscreen", [Value::Number(mode), ..]) => if *mode == 1.0 { "maximize" } else { "fullscreen" }.into(),
        ("float" | "pseudo" | "pin" | "lock" | "lock_active" | "dpms" | "deny_from_group", [Value::Number(n), rest @ ..]) => {
            let to = rest.iter().find_map(|v| if let Value::Text(t) = v { Some(format!(" {t}")) } else { None }).unwrap_or_default();
            match *n as i64 {
                1 => format!("{words} on{to}"),
                2 => format!("{words} off{to}"),
                _ => format!("toggle {words}{to}"),
            }
        }
        ("close" | "kill", _) => format!("{words} window {}", texts.join(" ")),
        _ => format!("{words} {}", texts.join(" ")),
    };
    let named = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
    let kind = if named(&["exit", "dpms", "idle", "reload"]) {
        Kind::Session
    } else if named(&["submap", "event", "no_op", "pass", "send", "input_capture", "cursor"]) {
        Kind::Other
    } else if named(&["workspace", "special", "monitor"]) || matches!((name, values), ("focus" | "move", [Value::Text(to), ..]) if !is_window(to)) {
        Kind::Workspaces
    } else {
        Kind::Windows
    };
    (kind, does)
}

/// By the program a command starts with, and by the key for what is on every
/// keyboard's top row.
fn command_kind(key: &str, command: &str) -> Kind {
    if key.starts_with("XF86Audio") || key.starts_with("XF86MonBrightness") {
        return Kind::Media;
    }
    let program = command.split_whitespace().find(|word| !word.contains('=')).unwrap_or("");
    match program.rsplit('/').next().unwrap_or("") {
        "hyprshellctl" | "hyprshell" | "qs" | "quickshell" => Kind::Shell,
        "wpctl" | "pactl" | "pamixer" | "playerctl" | "brightnessctl" | "ddcutil" => Kind::Media,
        "systemctl" | "loginctl" | "hyprlock" | "wlogout" => Kind::Session,
        script if script.contains("workspace") => Kind::Workspaces,
        script if script.contains("window") => Kind::Windows,
        _ => Kind::Programs,
    }
}

/// Only what cannot be a monitor or a window.
fn is_workspace(to: &str) -> bool {
    let offset = to.strip_prefix(['r', 'm', 'e']).is_some_and(|rest| rest.starts_with(['+', '-', '~']));
    offset || !to.is_empty() && to.bytes().all(|b| b.is_ascii_digit()) || ["name:", "special", "previous", "empty"].iter().any(|p| to.starts_with(p))
}

fn is_window(to: &str) -> bool {
    ["class:", "title:", "initialclass:", "initialtitle:", "tag:", "pid:", "address:", "activewindow", "floating", "tiled"]
        .iter()
        .any(|p| to.starts_with(p))
}

/// `Math::eDirection`.
fn direction(n: f64) -> &'static str {
    match n as i64 {
        0 => "up",
        1 => "right",
        2 => "down",
        3 => "left",
        _ => "",
    }
}

/// `Input::ModifierMask`, in the order people say them.
fn modifiers(mask: u32) -> Vec<&'static str> {
    [(64, "super"), (4, "ctrl"), (8, "alt"), (1, "shift"), (2, "caps lock"), (16, "num lock"), (32, "mod3"), (128, "mod5")]
        .into_iter()
        .filter_map(|(bit, name)| (mask & bit != 0).then_some(name))
        .collect()
}

/// The keys from code 9 on, as a US keyboard has them printed: a code names a
/// place on the keyboard, not a letter. `_` is a space, `?` a code of no key.
const CODES: &str = "escape 1 2 3 4 5 6 7 8 9 0 - = backspace tab q w e r t y u i o p [ ] enter left_ctrl \
    a s d f g h j k l ; ' ` left_shift \\ z x c v b n m , . / right_shift keypad_* left_alt space caps_lock \
    f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 num_lock scroll_lock keypad_7 keypad_8 keypad_9 keypad_- keypad_4 keypad_5 keypad_6 \
    keypad_+ keypad_1 keypad_2 keypad_3 keypad_0 keypad_. ? ? < f11 f12 ? ? ? ? ? ? ? keypad_enter right_ctrl keypad_/ \
    print right_alt ? home up page_up left right end down page_down insert delete ? mute volume_down volume_up ? ? ? pause \
    ? ? ? ? ? left_super right_super menu";

/// A key as people say it, from the name of its keysym or from its code.
fn key_name(key: &str, code: u32) -> String {
    if key.is_empty() {
        let name = (code as usize).checked_sub(9).and_then(|i| CODES.split_whitespace().nth(i)).filter(|name| *name != "?");
        return name.map_or_else(|| format!("key {code}"), |name| name.replace('_', " "));
    }
    let lower = key.to_lowercase();
    let known = match lower.as_str() {
        "slash" => "/",
        "backslash" => "\\",
        "period" => ".",
        "comma" => ",",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "bracketleft" => "[",
        "bracketright" => "]",
        "minus" => "-",
        "equal" => "=",
        "plus" => "+",
        "less" => "<",
        "hash" | "numbersign" => "#",
        "return" => "enter",
        "prior" => "page up",
        "next" => "page down",
        "super_l" => "left super",
        "super_r" => "right super",
        "control_l" => "left ctrl",
        "control_r" => "right ctrl",
        "alt_l" => "left alt",
        "alt_r" => "right alt",
        "shift_l" => "left shift",
        "shift_r" => "right shift",
        "mouse:272" => "left button",
        "mouse:273" => "right button",
        "mouse:274" => "middle button",
        "mouse:275" => "back button",
        "mouse:276" => "forward button",
        "mouse_up" => "scroll up",
        "mouse_down" => "scroll down",
        "mouse_left" => "scroll left",
        "mouse_right" => "scroll right",
        "xf86audioraisevolume" => "volume up",
        "xf86audiolowervolume" => "volume down",
        "xf86audiomute" => "mute",
        "xf86audiomicmute" => "mute microphone",
        "xf86audionext" => "next track",
        "xf86audioprev" => "previous track",
        "xf86audioplay" => "play",
        "xf86audiopause" => "pause track",
        "xf86audiostop" => "stop track",
        "xf86monbrightnessup" => "brightness up",
        "xf86monbrightnessdown" => "brightness down",
        _ => "",
    };
    if !known.is_empty() {
        return known.into();
    }
    if let Some(name) = key.strip_prefix("XF86") {
        // `TouchpadToggle`: a space before each capital.
        let spaced: String = name.chars().flat_map(|c| [c.is_uppercase().then_some(' '), Some(c)]).flatten().collect();
        return spaced.trim().to_lowercase();
    }
    if let Some(button) = lower.strip_prefix("mouse:") {
        return format!("button {button}");
    }
    if let Some(switch) = lower.strip_prefix("switch:") {
        // `switch:on:name`, or `switch:name` for either way.
        return switch.split_once(':').map_or(switch.into(), |(to, name)| format!("{name} {to}"));
    }
    match lower.strip_prefix("kp_") {
        Some(rest) => format!("keypad {}", rest.replace('_', " ")),
        None => lower.replace('_', " "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bench's Hyprland 0.57.2 after `binds.lua`, answering [`request`].
    const REPLY: &str = include_str!("../tests/fixtures/keys/binds.reply");

    fn bench() -> Sheet {
        parse(REPLY).unwrap()
    }

    /// `title: keys = says`, for the bind on these keys.
    fn line(sheet: &Sheet, chord: &str) -> String {
        let all: Vec<String> = sheet
            .groups
            .iter()
            .flat_map(|g| g.binds.iter().filter(|b| b.chord() == chord).map(|b| format!("{}: {}", g.title, b.says)))
            .collect();
        all.join(" | ")
    }

    #[test]
    fn commands_are_read_out_of_the_lua_config() {
        let s = bench();
        for (chord, says) in [
            ("super + q", "windows: close window"),
            ("super + f", "windows: toggle float"),
            ("super + shift + f", "windows: maximize"),
            ("super + left button", "windows: drag"),
            ("super + right button", "windows: resize"),
            ("super + shift + l", "windows: resize by 30 0"),
            ("super + left", "windows: focus left"),
            ("super + shift + up", "windows: move up"),
            ("super + s", "windows: swap next"),
            ("super + ;", "windows: layout splitratio -0.1"),
            ("super + 1", "workspaces: focus workspace 1"),
            ("super + page down", "workspaces: focus workspace r+1"),
            ("super + shift + 1", "workspaces: move to workspace 1"),
            ("super + keypad 1", "workspaces: ~/bin/workspace_action.sh workspace 1"),
            ("super + back button", "workspaces: toggle special music"),
            ("super + o", "workspaces: focus DP-3"),
            ("super + p", "shell: Run"),
            ("super + /", "shell: Keys, \"all\" of them"),
            ("left super", "shell: quickshell:workspaceNumber"),
            ("any key", "shell: quickshell:interrupt"),
            ("volume up", "sound and light: wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+"),
            ("super + shift + n", "sound and light: playerctl next"),
            ("super + enter", "programs: ${TERMINAL}"),
            ("ctrl + print", "programs: mkdir -p ~/shots; grim ~/shots/a.png"),
            ("super + w", "programs: kitty"),
            ("super + tab (held)", "programs: echo held"),
            ("super + m", "session: exit"),
            ("super + ctrl + alt + shift + delete", "session: systemctl poweroff"),
            ("super + alt + f1 (released)", "in virtual-machine: submap global"),
        ] {
            assert_eq!(line(&s, chord), says, "{chord}");
        }
        assert!(line(&s, "super + alt + f1").starts_with("other: a function at "), "{}", line(&s, "super + alt + f1"));
        // Outside the submap in use, but it works in every one.
        assert_eq!(line(&s, "super + x"), "session: dpms off");
    }

    #[test]
    fn a_bind_keeps_its_command_and_how_it_acts() {
        let s = bench();
        let find = |chord: &str| s.groups.iter().flat_map(|g| &g.binds).find(|b| b.chord() == chord).unwrap().clone();
        let run = find("super + p");
        assert_eq!((run.says.as_str(), run.does.as_str(), run.described), ("Run", "hyprshellctl run", true));
        let up = find("volume up");
        assert!(up.repeats && up.locked && !up.described);
        assert_eq!(find("super + tab (held)").when, When::Held);
        assert_eq!(s.groups.iter().map(|g| g.binds.len()).sum::<usize>(), 32);
        let titles: Vec<&str> = s.groups.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["shell", "windows", "workspaces", "sound and light", "programs", "session", "other", "in virtual-machine"]);
    }

    fn bind(mask: u32, key: &str, dispatcher: &str, arg: &str, rest: &str) -> String {
        format!(r#"{{"modmask":{mask},"key":"{key}","dispatcher":"{dispatcher}","arg":"{arg}"{rest}}}"#)
    }

    #[test]
    fn a_hyprland_conf_says_its_commands_itself() {
        // `repl` is refused there: the second half of the batch is prose.
        let reply = format!(
            "[{},{},{},{}]\n\n\neval is only supported with the lua config manager",
            bind(64, "Return", "exec", "kitty -1", ""),
            bind(64, "3", "workspace", "3", ""),
            bind(65, "Left", "movewindow", "l", ""),
            bind(64, "P", "global", "quickshell:searchToggle", r#","description":"Toggle search","has_description":true"#),
        );
        let s = parse(&reply).unwrap();
        assert_eq!(line(&s, "super + enter"), "programs: kitty -1");
        assert_eq!(line(&s, "super + 3"), "workspaces: workspace 3");
        assert_eq!(line(&s, "super + shift + left"), "windows: movewindow l");
        assert_eq!(line(&s, "super + p"), "shell: Toggle search");
    }

    #[test]
    fn without_the_registry_the_kind_of_a_bind_is_still_there() {
        let reply = format!(
            "[{},{}]\n\n\nerror: attempt to index a nil value (global 'debug')",
            bind(64, "Return", "HL.Dispatcher(exec_cmd)", "9", ""),
            bind(72, "F1", "function: 0x5655", "12", ""),
        );
        let s = parse(&reply).unwrap();
        assert_eq!(line(&s, "super + enter"), "programs: exec cmd");
        assert_eq!(line(&s, "super + alt + f1"), "other: a function");
        assert!(parse("unknown request").is_err());
        assert_eq!(parse("[]").unwrap(), Sheet::default());
    }

    #[test]
    fn binds_as_a_user_writes_them_all_live_in_one_submap() {
        // The shape of a config whose every bind is in a submap `global`:
        // two binds on one key, and a second submap that turns them off.
        let g = r#","submap":"global""#;
        let us = "\u{1f}";
        let reply = format!(
            "[{},{},{},{},{}]\n\n\n3{us}shyprshellctl clipboard{us}-\u{1e}6{us}sqs -c ii ipc call x || pkill fuzzel{us}-\u{1e}9{us}s~/scripts/zoom.sh in{us}-\u{1e}",
            bind(64, "V", "HL.Dispatcher(exec_cmd)", "3", &format!(r#"{g},"description":"Clipboard history""#)),
            bind(64, "V", "HL.Dispatcher(exec_cmd)", "6", g),
            bind(64, "Equal", "HL.Dispatcher(exec_cmd)", "9", g),
            bind(72, "F1", "function: 0x1", "10", r#","submap":"virtual-machine""#),
            bind(64, "K", "HL.Dispatcher(exit)", "11", ""),
        );
        let s = parse(&reply).unwrap();
        assert_eq!(line(&s, "super + v"), "shell: Clipboard history | shell: qs -c ii ipc call x || pkill fuzzel");
        assert_eq!(line(&s, "super + ="), "programs: ~/scripts/zoom.sh in");
        assert_eq!(line(&s, "super + alt + f1"), "in virtual-machine: a function");
        // Hyprland calls the submap without a name `default`.
        assert_eq!(line(&s, "super + k"), "in default: exit");
    }

    #[test]
    fn only_tagged_lines_are_on_the_card() {
        let lua = r#"
hl.bind("SUPER + SHIFT + S", shell("snip", "hyprshot"), { description = "Picture of a part" }) -- [hyprshell]
hl.bind("SUPER + Tab", shell("run"), { description = "Run", long_press = true }) -- [hyprshell]
  hl.bind("Super_L", shell("peek on"), { transparent = true }) -- [hyprshell] Hold to show the bar
hl.bind("SUPER + Q", hl.dsp.window.close(), { description = "Close" }) -- Close
-- hl.bind("SUPER + W", shell("ask"), { description = "Old" }) -- [hyprshell]
-- Lines that end in `-- [hyprshell]` are shown
"#;
        let pair = |keys: &str, says: &str| (keys.to_string(), says.to_string());
        let want = [pair("super + shift + s", "picture of a part"), pair("super + tab (held)", "run"), pair("left super", "hold to show the bar")];
        assert_eq!(tagged(lua), want);
    }

    #[test]
    fn keys_have_the_names_people_say() {
        let name = |key: &str| key_name(key, 0);
        assert_eq!(name("BracketLeft"), "[");
        assert_eq!(name("Prior"), "page up");
        assert_eq!(name("KP_Enter"), "keypad enter");
        assert_eq!(name("XF86AudioMicMute"), "mute microphone");
        assert_eq!(name("XF86MonBrightnessDown"), "brightness down");
        assert_eq!(name("XF86TouchpadToggle"), "touchpad toggle");
        assert_eq!(name("mouse:280"), "button 280");
        assert_eq!(name("mouse_left"), "scroll left");
        assert_eq!(name("switch:on:Lid Switch"), "lid switch on");
        assert_eq!(name("eacute"), "eacute");
        assert_eq!(key_name("", 9), "escape");
        assert_eq!(key_name("", 24), "q");
        assert_eq!(key_name("", 61), "/");
        assert_eq!(key_name("", 91), "keypad .");
        assert_eq!(key_name("", 95), "f11");
        assert_eq!(key_name("", 119), "delete");
        assert_eq!(key_name("", 134), "right super");
        assert_eq!(key_name("", 250), "key 250");
        assert_eq!(modifiers(1 | 2 | 4 | 8 | 16 | 32 | 64 | 128), ["super", "ctrl", "alt", "shift", "caps lock", "num lock", "mod3", "mod5"]);
    }

    #[test]
    fn a_filter_looks_at_keys_descriptions_and_commands() {
        let s = bench();
        let found = |typed: &str| -> Vec<String> { s.filter(typed).groups.iter().flat_map(|g| g.binds.iter().map(Bind::chord)).collect() };
        assert_eq!(found("cheatsheet"), ["super + /"]);
        assert_eq!(found("RUN"), ["super + p"]);
        assert_eq!(found("playerctl next"), ["super + shift + n"]);
        // One letter is a key, not every word with that letter in it.
        assert_eq!(found("super+q"), ["super + q"]);
        assert_eq!(found("volume"), ["volume up"]);
        // The name of a group finds all of it.
        assert_eq!(found("sound and light").len(), 2);
        assert_eq!(s.filter("  "), s);
        assert_eq!(s.filter("nothing like it"), Sheet::default());
    }

    #[test]
    fn the_text_is_one_line_a_bind_under_its_group() {
        let text = bench().filter("playerctl").to_string() + &bench().filter("float").to_string();
        assert_eq!(text, "sound and light\n  super + shift + n  playerctl next\nwindows\n  super + f  toggle float\n");
        let text = bench().filter("session").to_string();
        assert!(text.contains("\n  super + m                            exit\n"), "{text}");
        assert_eq!(Sheet::default().to_string(), "");
    }

    /// `cargo test -p hyprshell-core -- --ignored live`: counts, no command.
    #[test]
    #[ignore = "asks the running Hyprland"]
    fn live_binds_parse() {
        let s = read().unwrap();
        println!("{:?}", s.groups.iter().map(|g| (g.title.as_str(), g.binds.len())).collect::<Vec<_>>());
    }
}
