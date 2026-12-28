//! Hyprland IPC client: JSON requests on `.socket.sock`, events on
//! `.socket2.sock`. Own tolerant serde structs: unknown fields are ignored and
//! missing ones default, so a Hyprland upgrade degrades instead of failing.
//!
//! Verified against Hyprland v0.56.2 source (`src/debug/HyprCtl.cpp`,
//! `src/managers/EventManager.cpp`). `Client`, `Status` and the new events
//! were checked against a running 0.57.2 with the Lua config.

pub mod event;

use crate::color::Rgba;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

pub use event::{Event, EventReader};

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

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// One request, raw reply. `cmd` is what you would pass to `hyprctl`, e.g.
/// `"j/monitors"` or `"j/getoption general:border_size"`. Blocking.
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

/// `hyprctl -j getoption <name>`. Exactly one of the value fields is set,
/// depending on the option's type.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct OptionValue {
    pub option: String,
    pub int: Option<i64>,
    pub float: Option<f64>,
    pub str: Option<String>,
    /// Complex types print as a string. The legacy `.conf` config manager
    /// reports gradients under `custom`, the Lua manager under `gradient`.
    pub custom: Option<String>,
    pub gradient: Option<String>,
    pub set: bool,
}

impl OptionValue {
    /// The gradient string whichever key Hyprland used.
    pub fn gradient_str(&self) -> Option<&str> {
        self.gradient.as_deref().or(self.custom.as_deref())
    }
}

pub fn get_option(name: &str) -> Result<OptionValue, HyprError> {
    request_json(&format!("j/getoption {name}"))
}

/// The Hyprland options the shell uses as defaults. `None` when the option
/// could not be read or parsed; the config's own default applies then.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Defaults {
    /// First stop of `general:col.active_border`.
    pub active_border: Option<Rgba>,
    /// `general:border_size`.
    pub border_size: Option<u32>,
    /// `decoration:rounding`.
    pub rounding: Option<u32>,
}

impl Defaults {
    /// Three requests; each failure is logged and leaves that field `None`.
    pub fn fetch() -> Self {
        let int = |name: &str| match get_option(name) {
            Ok(v) => v.int.and_then(|i| u32::try_from(i).ok()),
            Err(e) => {
                tracing::warn!("getoption {name}: {e}");
                None
            }
        };
        let active_border = match get_option("general:col.active_border") {
            Ok(v) => v.gradient_str().and_then(|s| match Rgba::parse_hyprland_gradient(s) {
                Ok(c) => Some(c),
                Err(e) => {
                    tracing::warn!("cannot parse col.active_border {s:?}: {e}");
                    None
                }
            }),
            Err(e) => {
                tracing::warn!("getoption general:col.active_border: {e}");
                None
            }
        };
        Self {
            active_border,
            border_size: int("general:border_size"),
            rounding: int("decoration:rounding"),
        }
    }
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
    /// The identifier of its foreign toplevel handle, which `grim -T` takes.
    #[serde(rename = "stableId")]
    pub stable_id: String,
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
    use super::*;

    #[test]
    fn getoption_shapes() {
        let v: OptionValue =
            serde_json::from_str(r#"{"option": "general:col.active_border", "custom": "77919191 0deg", "set": true }"#)
                .unwrap();
        assert_eq!(v.gradient_str(), Some("77919191 0deg"));
        assert!(v.set);
        let v: OptionValue =
            serde_json::from_str(r#"{"option": "general:col.active_border", "gradient": "ff00ff00 -45deg", "set": true }"#)
                .unwrap();
        assert_eq!(v.gradient_str(), Some("ff00ff00 -45deg"));
        let v: OptionValue = serde_json::from_str(r#"{"option": "general:border_size", "int": 1, "set": true }"#).unwrap();
        assert_eq!(v.int, Some(1));
        // Unknown fields and a new type must not break us.
        let v: OptionValue = serde_json::from_str(r#"{"option": "x", "vec2": [1,2], "future": {}}"#).unwrap();
        assert_eq!(v.int, None);
        assert!(!v.set);
    }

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
                 "class":"zen","title":"a page, with a comma","pid":1535,"grouped":[],"stableId":"18000002"},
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
                stable_id: "18000002".into(),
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
