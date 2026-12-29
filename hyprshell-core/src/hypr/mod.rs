//! Hyprland IPC client: JSON requests on `.socket.sock`, events on
//! `.socket2.sock`. Own tolerant serde structs: unknown fields are ignored and
//! missing ones default, so a Hyprland upgrade degrades instead of failing.
//!
//! Verified against Hyprland v0.56.2 source (`src/debug/HyprCtl.cpp`,
//! `src/managers/EventManager.cpp`). `Client`, `Status` and the new events
//! were checked against a running 0.57.2 with the Lua config.

pub mod event;
mod modes;

use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

pub use event::{Event, EventReader};
pub use modes::{effects_off, set_effects_off};

#[derive(Debug, thiserror::Error)]
pub enum HyprError {
    #[error("HYPRLAND_INSTANCE_SIGNATURE is not set; is Hyprland running?")]
    NoInstance,
    #[error("XDG_RUNTIME_DIR is not set")]
    NoRuntimeDir,
    #[error("hyprland socket {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("hyprland reply to {request:?} is not the JSON we expect: {source}")]
    Json {
        request: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("hyprland refuses: {0}")]
    Refused(String),
}

/// `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/`.
pub fn instance_dir() -> Result<PathBuf, HyprError> {
    let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")
        .filter(|s| !s.is_empty())
        .ok_or(HyprError::NoInstance)?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|s| !s.is_empty())
        .ok_or(HyprError::NoRuntimeDir)?;
    Ok(PathBuf::from(runtime).join("hypr").join(sig))
}

pub fn request_socket() -> Result<PathBuf, HyprError> {
    Ok(instance_dir()?.join(".socket.sock"))
}

pub fn event_socket() -> Result<PathBuf, HyprError> {
    Ok(instance_dir()?.join(".socket2.sock"))
}

/// The process of the Hyprland the shell runs in: the first line of the lock
/// file it writes into its folder, where `hyprctl instances` finds it too.
pub fn compositor_pid() -> Option<i32> {
    std::fs::read_to_string(instance_dir().ok()?.join("hyprland.lock")).ok()?.lines().next()?.trim().parse().ok()
}

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// One request, raw reply. `cmd` is what you would pass to `hyprctl`, e.g.
/// `"j/monitors"`. Blocking.
pub fn request(cmd: &str) -> Result<String, HyprError> {
    let path = request_socket()?;
    let io = |source| HyprError::Io { path: path.clone(), source };
    let mut stream = UnixStream::connect(&path).map_err(io)?;
    stream.set_read_timeout(Some(REQUEST_TIMEOUT)).map_err(io)?;
    stream.set_write_timeout(Some(REQUEST_TIMEOUT)).map_err(io)?;
    stream.write_all(cmd.as_bytes()).map_err(io)?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).map_err(io)?;
    Ok(reply)
}

fn request_json<T: serde::de::DeserializeOwned>(cmd: &str) -> Result<T, HyprError> {
    let reply = request(cmd)?;
    serde_json::from_str(&reply).map_err(|source| HyprError::Json { request: cmd.to_string(), source })
}

/// Whether caps lock is on, on any keyboard: `capsLock` in `j/devices`.
/// `None` when the reply is not what it should be.
pub fn caps_lock_of(devices: &str) -> Option<bool> {
    let reply: serde_json::Value = serde_json::from_str(devices).ok()?;
    Some(reply.get("keyboards")?.as_array()?.iter().any(|k| k.get("capsLock").and_then(|c| c.as_bool()) == Some(true)))
}

/// Asked, not tracked: a key event does not say what the lock is now.
pub fn caps_lock() -> Option<bool> {
    caps_lock_of(&request("j/devices").ok()?)
}

/// One entry of `hyprctl -j monitors`.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub transform: i32,
    pub focused: bool,
    pub disabled: bool,
    #[serde(rename = "dpmsStatus")]
    pub dpms_status: bool,
    #[serde(rename = "activeWorkspace")]
    pub active_workspace: WorkspaceRef,
    /// The open special workspace; id 0 when none is.
    #[serde(rename = "specialWorkspace")]
    pub special_workspace: WorkspaceRef,
}

#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkspaceRef {
    pub id: i64,
    pub name: String,
}

/// One entry of `hyprctl -j workspaces`.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub monitor: String,
    /// `null` while a workspace has no monitor (mid-hotplug).
    #[serde(rename = "monitorID")]
    pub monitor_id: Option<i64>,
    pub windows: u32,
    pub hasfullscreen: bool,
}

/// One entry of `hyprctl -j clients`, and the reply to `j/activewindow`.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Client {
    /// `0x…`; an event's address reads the same.
    pub address: String,
    pub class: String,
    pub title: String,
    pub workspace: WorkspaceRef,
    /// The monitor's `id`. `at` counts from the layout's origin, not from
    /// the monitor's corner.
    pub monitor: i64,
    pub at: (i32, i32),
    pub size: (i32, i32),
    pub floating: bool,
    /// A member of a group that is not the one shown.
    pub hidden: bool,
    /// 0 none, 1 maximized, 2 fullscreen, 3 both.
    pub fullscreen: u8,
    /// 0 has the focus, 1 had it before that.
    #[serde(rename = "focusHistoryID")]
    pub focus_history_id: i32,
    /// The identifier of its foreign toplevel handle, which `grim -T` takes.
    #[serde(rename = "stableId")]
    pub stable_id: String,
    pub pid: i32,
}

/// Which config manager Hyprland runs. It decides how a dispatcher is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigProvider {
    /// `hyprland.lua`: `dispatch` takes a Lua expression.
    Lua,
    /// `hyprland.conf`, and every Hyprland before 0.57.
    #[default]
    #[serde(other)]
    Legacy,
}

/// What run does to a window it shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WindowOrder {
    Focus,
    /// Ask it to close, as its own cross does.
    Close,
    /// To this workspace, without going there.
    Move(u32),
}

impl WindowOrder {
    /// What to send with [`request`] for the window at `address`.
    pub fn dispatch(self, address: &str, provider: ConfigProvider) -> String {
        let window = format!("window = \"address:{address}\"");
        match (provider, self) {
            (ConfigProvider::Lua, WindowOrder::Focus) => format!("dispatch hl.dsp.focus({{ {window} }})"),
            (ConfigProvider::Lua, WindowOrder::Close) => format!("dispatch hl.dsp.window.close({{ {window} }})"),
            (ConfigProvider::Lua, WindowOrder::Move(to)) => {
                format!("dispatch hl.dsp.window.move({{ workspace = {to}, follow = false, {window} }})")
            }
            (ConfigProvider::Legacy, WindowOrder::Focus) => format!("dispatch focuswindow address:{address}"),
            (ConfigProvider::Legacy, WindowOrder::Close) => format!("dispatch closewindow address:{address}"),
            (ConfigProvider::Legacy, WindowOrder::Move(to)) => format!("dispatch movetoworkspacesilent {to},address:{address}"),
        }
    }
}

/// The reply to `j/status`.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Status {
    #[serde(rename = "configProvider")]
    pub config_provider: ConfigProvider,
    pub backend: String,
}

pub fn status() -> Result<Status, HyprError> {
    request_json("j/status")
}

/// One request. A Hyprland that does not know `status` has one manager only.
pub fn config_provider() -> ConfigProvider {
    match status() {
        Ok(s) => s.config_provider,
        Err(e) => {
            tracing::debug!("status: {e}");
            ConfigProvider::Legacy
        }
    }
}

pub fn clients() -> Result<Vec<Client>, HyprError> {
    request_json("j/clients")
}

/// One layer surface of `hyprctl -j layers`.
#[derive(Clone, PartialEq, Debug, Deserialize)]
#[serde(default)]
pub struct Layer {
    /// The output's name. Filled in from the reply's own structure, as is
    /// `level`.
    pub monitor: String,
    /// 0 background, 1 bottom, 2 top, 3 overlay.
    pub level: u8,
    pub namespace: String,
    /// Counted from the layout's origin, like a client's `at`.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub alpha: f32,
    pub pid: i64,
}

impl Default for Layer {
    fn default() -> Self {
        // A Hyprland that does not report the alpha has the layer in sight.
        Self { monitor: String::new(), level: 0, namespace: String::new(), x: 0, y: 0, w: 0, h: 0, alpha: 1.0, pid: 0 }
    }
}

fn layers_from(reply: &str) -> Result<Vec<Layer>, serde_json::Error> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Output {
        levels: BTreeMap<u8, Vec<Layer>>,
    }
    let outputs: BTreeMap<String, Output> = serde_json::from_str(reply)?;
    let mut all = Vec::new();
    for (monitor, output) in outputs {
        for (level, layers) in output.levels {
            all.extend(layers.into_iter().map(|l| Layer { monitor: monitor.clone(), level, ..l }));
        }
    }
    Ok(all)
}

/// Every mapped layer surface: by output, then from the lowest level up.
pub fn layers() -> Result<Vec<Layer>, HyprError> {
    let cmd = "j/layers";
    layers_from(&request(cmd)?).map_err(|source| HyprError::Json { request: cmd.to_string(), source })
}

/// `{}` is Hyprland's answer when nothing is focused.
fn active_window_from(reply: &str) -> Result<Option<Client>, serde_json::Error> {
    let window: Client = serde_json::from_str(reply)?;
    Ok((!window.address.is_empty()).then_some(window))
}

/// The focused window, `None` on an empty desktop.
pub fn active_window() -> Result<Option<Client>, HyprError> {
    let cmd = "j/activewindow";
    active_window_from(&request(cmd)?).map_err(|source| HyprError::Json { request: cmd.to_string(), source })
}

/// The name of the monitor that has the focus.
pub fn focused_monitor(monitors: &[Monitor]) -> Option<&str> {
    monitors.iter().find(|m| m.focused).map(|m| m.name.as_str())
}

/// The name of the monitor that has the focus. Blocking.
pub fn ask_focused_monitor() -> Option<String> {
    let monitors = monitors().map_err(|e| tracing::warn!("focused monitor query: {e}")).ok()?;
    focused_monitor(&monitors).map(String::from)
}

pub fn monitors() -> Result<Vec<Monitor>, HyprError> {
    request_json("j/monitors")
}

/// `None` when the main keyboard has one layout only.
pub fn layout() -> Result<Option<crate::layout::Layout>, HyprError> {
    Ok(crate::layout::Layout::of(&request_json("j/devices")?))
}

/// The layout in use on the main keyboard, as xkb wants it.
pub fn keyboard() -> Result<Option<crate::layout::Rules>, HyprError> {
    Ok(crate::layout::Rules::of(&request_json("j/devices")?))
}

/// How the keys of the on-screen keyboard repeat in a window: times a second,
/// and ms before the first. Said before the keyboard is made, a running one
/// does not hear it.
fn osk_repeat(provider: ConfigProvider) -> String {
    // Hyprland's name for the virtual keyboard of a program called hyprshell.
    // The second one is there while a new layout takes the place of the last.
    let names = ["hl-virtual-keyboard-hyprshell", "hl-virtual-keyboard-hyprshell-1"];
    let (rate, delay) = (29, 380);
    match provider {
        ConfigProvider::Lua => {
            let line = |name| format!("hl.device({{ name = \"{name}\", repeat_rate = {rate}, repeat_delay = {delay} }})");
            format!("eval {}", names.map(line).join(" "))
        }
        ConfigProvider::Legacy => {
            let lines = |name| format!("keyword device[{name}]:repeat_rate {rate};keyword device[{name}]:repeat_delay {delay}");
            format!("[[BATCH]]{}", names.map(lines).join(";"))
        }
    }
}

/// Blocking. Without it the keys repeat as those of any other keyboard.
pub fn set_osk_repeat(provider: ConfigProvider) -> Result<(), HyprError> {
    modes::tell(&osk_repeat(provider))
}

pub fn workspaces() -> Result<Vec<Workspace>, HyprError> {
    request_json("j/workspaces")
}

/// Monitor names whose active workspace currently holds a fullscreen window.
/// Pure so it can be tested on canned JSON.
pub fn fullscreen_monitors(monitors: &[Monitor], workspaces: &[Workspace], clients: &[Client]) -> Vec<String> {
    monitors
        .iter()
        .filter(|m| {
            let shown = m.active_workspace.id;
            // `hasfullscreen` is also set for a maximized window, which
            // leaves the bar in sight: only real fullscreen covers.
            workspaces.iter().any(|w| w.id == shown && w.hasfullscreen)
                && clients.iter().any(|c| c.workspace.id == shown && c.fullscreen & 2 != 0)
        })
        .map(|m| m.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_languages_say_how_the_on_screen_keyboard_repeats() {
        use super::{ConfigProvider::*, osk_repeat};
        assert!(osk_repeat(Lua).starts_with(r#"eval hl.device({ name = "hl-virtual-keyboard-hyprshell", repeat_rate = 29, repeat_delay = 380 }) hl.device("#));
        assert!(osk_repeat(Legacy).starts_with("[[BATCH]]keyword device[hl-virtual-keyboard-hyprshell]:repeat_rate 29;keyword device[hl-virtual-keyboard-hyprshell]:repeat_delay 380;keyword"));
    }

    #[test]
    fn caps_lock_is_read_from_the_devices() {
        let reply = |a: bool, b: bool| format!(r#"{{"mice": [], "keyboards": [{{"name": "a", "capsLock": {a}, "main": false}}, {{"name": "b", "capsLock": {b}}}]}}"#);
        assert_eq!(super::caps_lock_of(&reply(false, false)), Some(false));
        assert_eq!(super::caps_lock_of(&reply(false, true)), Some(true));
        assert_eq!(super::caps_lock_of(r#"{"keyboards": [{"name": "old"}]}"#), Some(false));
        assert_eq!(super::caps_lock_of("unknown request"), None);
    }

    use super::*;

    #[test]
    fn monitors_and_workspaces_tolerate_unknown_fields() {
        let ms: Vec<Monitor> = serde_json::from_str(
            r#"[{"id":0,"name":"DP-2","width":2560,"height":1440,"scale":1,"focused":true,
                 "activeWorkspace":{"id":1,"name":"1"},"availableModes":["x"],"newField":null}]"#,
        )
        .unwrap();
        assert_eq!(ms[0].name, "DP-2");
        assert_eq!(ms[0].active_workspace.id, 1);
        let ws: Vec<Workspace> = serde_json::from_str(
            r#"[{"id":1,"name":"1","monitor":"DP-2","monitorID":0,"hasfullscreen":true,"tiledLayout":"dwindle"},
                {"id":3,"name":"3","monitor":"DP-3","monitorID":1,"hasfullscreen":false},
                {"id":7,"name":"7","monitor":"?","monitorID":null,"hasfullscreen":false}]"#,
        )
        .unwrap();
        assert!(ws[0].hasfullscreen);
        assert_eq!(ws[2].monitor_id, None);
        let mut ms2 = ms.clone();
        ms2.push(Monitor { name: "DP-3".into(), active_workspace: WorkspaceRef { id: 3, name: "3".into() }, ..Default::default() });
        // `hasfullscreen` is also set for a maximized window, which leaves
        // the bar in sight: only a client in real fullscreen covers.
        let client = |fullscreen| Client { workspace: WorkspaceRef { id: 1, name: "1".into() }, fullscreen, ..Default::default() };
        assert!(fullscreen_monitors(&ms2, &ws, &[client(1)]).is_empty());
        assert!(fullscreen_monitors(&ms2, &ws, &[]).is_empty());
        assert_eq!(fullscreen_monitors(&ms2, &ws, &[client(1), client(2)]), vec!["DP-2".to_string()]);
        assert_eq!(fullscreen_monitors(&ms2, &ws, &[client(3)]), vec!["DP-2".to_string()]);
    }

    #[test]
    fn clients_read_what_the_launcher_draws() {
        // Two entries of `j/clients` on 0.57.2, trimmed, titles replaced.
        let cs: Vec<Client> = serde_json::from_str(
            r#"[{"address":"0x56551f60e050","mapped":true,"hidden":false,"at":[6,6],"size":[3428,1428],
                 "workspace":{"address":"2","id":2,"type":"normal","name":"2"},"floating":false,"monitor":1,
                 "class":"zen","title":"a page, with a comma","pid":1535,"grouped":[],"focusHistoryID":3,"stableId":"18000002"},
                {"address":"0x5655205bb5b0","mapped":true,"hidden":false,"at":[468,1446],"size":[2548,1428],
                 "workspace":{"address":"1","id":1,"type":"normal","name":"1"},"floating":true,"monitor":0,
                 "class":"kitty","title":"~"}]"#,
        )
        .unwrap();
        assert_eq!(
            cs[0],
            Client {
                address: "0x56551f60e050".into(),
                class: "zen".into(),
                title: "a page, with a comma".into(),
                workspace: WorkspaceRef { id: 2, name: "2".into() },
                monitor: 1,
                at: (6, 6),
                size: (3428, 1428),
                floating: false,
                hidden: false,
                fullscreen: 0,
                focus_history_id: 3,
                stable_id: "18000002".into(),
                pid: 1535,
            }
        );
        assert!(cs[1].floating);
        assert_eq!(cs[1].at, (468, 1446));
    }

    #[test]
    fn layers_are_flattened_with_their_monitor_and_level() {
        // The shape of `j/layers` on 0.57.2, trimmed.
        let ls = layers_from(
            r#"{"DP-2": {"levels": {"0": [], "2": [{"address": "0x56551f0f1030", "x": 462, "y": 2817, "w": 2560, "h": 63,
                 "alpha": 1, "namespace": "quickshell:bar", "pid": 1068}]}}, "DP-3": {"levels": {"3": [{"namespace": "x"}]}}}"#,
        )
        .unwrap();
        let bar = Layer {
            monitor: "DP-2".into(),
            level: 2,
            namespace: "quickshell:bar".into(),
            x: 462,
            y: 2817,
            w: 2560,
            h: 63,
            alpha: 1.0,
            pid: 1068,
        };
        assert_eq!(ls[0], bar);
        assert_eq!((ls[1].monitor.as_str(), ls[1].level, ls[1].alpha), ("DP-3", 3, 1.0));
    }

    #[test]
    fn no_active_window_is_none() {
        assert_eq!(active_window_from("{}").unwrap(), None);
        let w = active_window_from(r#"{"address":"0x5655205bb5b0","class":"kitty","title":"~","monitor":0}"#).unwrap();
        assert_eq!(w.map(|w| w.class), Some("kitty".to_string()));
        assert!(active_window_from("Invalid").is_err());
    }

    #[test]
    fn the_focused_monitor_is_the_one_hyprland_marks() {
        let m = |name: &str, focused| Monitor { name: name.into(), focused, ..Default::default() };
        assert_eq!(focused_monitor(&[m("DP-2", false), m("DP-3", true)]), Some("DP-3"));
        assert_eq!(focused_monitor(&[m("DP-2", false)]), None);
        assert_eq!(focused_monitor(&[]), None);
    }

    #[test]
    fn the_config_provider_is_read_from_status() {
        // The whole reply to `j/status` on 0.57.2.
        let s: Status = serde_json::from_str("{\n    \"configProvider\": \"lua\",\n    \"backend\": \"drm\"\n}\n").unwrap();
        assert_eq!(s.config_provider, ConfigProvider::Lua);
        // Any other name, or none, is the manager that reads `.conf`.
        let s: Status = serde_json::from_str(r#"{"configProvider": "something else"}"#).unwrap();
        assert_eq!(s.config_provider, ConfigProvider::Legacy);
        let s: Status = serde_json::from_str("{}").unwrap();
        assert_eq!(s.config_provider, ConfigProvider::Legacy);
    }

    #[test]
    fn an_order_for_a_window_is_written_for_the_config_manager_in_use() {
        let say = |order: WindowOrder, provider| order.dispatch("0x5a", provider);
        assert_eq!(say(WindowOrder::Focus, ConfigProvider::Lua), r#"dispatch hl.dsp.focus({ window = "address:0x5a" })"#);
        assert_eq!(say(WindowOrder::Close, ConfigProvider::Lua), r#"dispatch hl.dsp.window.close({ window = "address:0x5a" })"#);
        assert_eq!(say(WindowOrder::Move(3), ConfigProvider::Lua), r#"dispatch hl.dsp.window.move({ workspace = 3, follow = false, window = "address:0x5a" })"#);
        assert_eq!(say(WindowOrder::Move(3), ConfigProvider::Legacy), "dispatch movetoworkspacesilent 3,address:0x5a");
    }

    /// `cargo test -p hyprshell-core -- --ignored live`. Five read-only
    /// requests; prints shapes, never a title.
    #[test]
    #[ignore = "asks the running Hyprland"]
    fn live_queries_parse() {
        let monitors = monitors().unwrap();
        let workspaces = workspaces().unwrap();
        let clients = clients().unwrap();
        let active = active_window().unwrap();
        let status = status().unwrap();
        assert!(clients.iter().all(|c| c.address.starts_with("0x") && c.size.0 > 0));
        if let Some(w) = &active {
            assert!(clients.iter().any(|c| c.address == w.address));
        }
        let rows = crate::workspaces::dots(&workspaces, &monitors, crate::workspaces::DEFAULT_COUNT);
        assert_eq!(rows.len(), monitors.len());
        println!(
            "monitors {}, focused {:?}, workspaces {}, clients {}, active class {:?}, provider {:?}",
            monitors.len(),
            focused_monitor(&monitors),
            workspaces.len(),
            clients.len(),
            active.map(|w| w.class),
            status.config_provider,
        );
        for (name, row) in rows {
            let row: Vec<String> = row.iter().map(|d| format!("{}{:?}{}", d.number, d.state, if d.joins_next { "+" } else { "" })).collect();
            println!("{name}: {}", row.join(" "));
        }
    }
}
