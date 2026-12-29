//! `.socket2.sock` line parser. Lines are `EVENT>>DATA\n`, data at most 1024
//! bytes with newlines replaced by spaces (EventManager.cpp:128). Nothing is
//! sent to the socket; Hyprland streams as soon as we connect.
//!
//! Formats seen in the live stream of 0.57.2: `activewindow`,
//! `activewindowv2`, `openwindow`, `focusedmonv2`. A title change of the
//! focused window sends `activewindow` and `activewindowv2` again, after
//! `windowtitle`. `movewindowv2` is `{:x},{},{}` in the binary's strings.
//! `workspacev2`, `createworkspacev2`, `destroyworkspacev2`,
//! `moveworkspacev2` and `closewindow` are as the wiki gives them: nobody
//! switched workspace or closed a window while the stream was recorded.

use super::HyprError;
use crate::sysbus::Stop;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;

/// The events the shell reacts to. Everything else is `Other` so callers can
/// log it without us having to model Hyprland's whole vocabulary.
///
/// An address reads `0x…`, as `j/clients` prints it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// A window's fullscreen state changed (`1` entered, `0` left). Hyprland
    /// does not say which monitor, so the caller re-queries.
    Fullscreen(bool),
    /// `workspacev2>>ID,NAME`: a monitor switched workspace. Hyprland does
    /// not say which monitor.
    Workspace { id: i64, name: String },
    /// `createworkspacev2>>ID,NAME`.
    WorkspaceCreated { id: i64, name: String },
    /// `destroyworkspacev2>>ID,NAME`.
    WorkspaceDestroyed { id: i64, name: String },
    /// `moveworkspacev2>>ID,NAME,MONITOR`: a workspace went to another monitor.
    WorkspaceMoved { id: i64, name: String, monitor: String },
    /// `focusedmonv2>>MONITOR,WORKSPACE ID`.
    FocusedMonitor { name: String, workspace_id: i64 },
    /// `monitoraddedv2>>ID,NAME,DESCRIPTION`.
    MonitorAdded { id: i64, name: String },
    /// `monitorremovedv2>>ID,NAME,DESCRIPTION`.
    MonitorRemoved { id: i64, name: String },
    /// `activewindow>>CLASS,TITLE`: the focus moved, or the focused window
    /// changed its title. Both are empty when nothing is focused.
    ActiveWindow { class: String, title: String },
    /// `activewindowv2>>ADDRESS`, sent right after `activewindow`. `None`
    /// when nothing is focused.
    ActiveWindowAddress(Option<String>),
    /// `openwindow>>ADDRESS,WORKSPACE NAME,CLASS,TITLE`.
    WindowOpened { address: String, workspace: String, class: String, title: String },
    /// `closewindow>>ADDRESS`.
    WindowClosed { address: String },
    /// `movewindowv2>>ADDRESS,WORKSPACE ID,WORKSPACE NAME`.
    WindowMoved { address: String, workspace_id: i64, workspace_name: String },
    /// `activelayout>>KEYBOARD,LAYOUT NAME`: a keyboard, not always the main
    /// one, so the caller asks again.
    ActiveLayout,
    /// `configreloaded>>`: what was set at run time is gone.
    ConfigReloaded,
    /// `openlayer>>NAMESPACE`: somebody mapped a layer surface.
    LayerOpened(String),
    Other { name: String, data: String },
}

/// `5655205bb5b0` to `0x5655205bb5b0`. `None` unless it is hex.
fn address(hex: &str) -> Option<String> {
    (!hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("0x{hex}"))
}

impl Event {
    /// Parse one line without its trailing newline. `None` for malformed lines.
    ///
    /// A title is always the last field and is taken whole, commas and all.
    pub fn parse(line: &str) -> Option<Event> {
        let (name, data) = line.split_once(">>")?;
        // ID,NAME where the name is the rest of the line.
        let id_name = || -> Option<(i64, String)> {
            let (id, name) = data.split_once(',')?;
            Some((id.parse().ok()?, name.to_string()))
        };
        // ID,NAME,MORE.
        let id_name_more = || -> Option<(i64, String, String)> {
            let mut parts = data.splitn(3, ',');
            let id = parts.next()?.parse().ok()?;
            Some((id, parts.next()?.to_string(), parts.next().unwrap_or("").to_string()))
        };
        Some(match name {
            "fullscreen" => Event::Fullscreen(data.trim() == "1"),
            "workspacev2" => {
                let (id, name) = id_name()?;
                Event::Workspace { id, name }
            }
            "createworkspacev2" => {
                let (id, name) = id_name()?;
                Event::WorkspaceCreated { id, name }
            }
            "destroyworkspacev2" => {
                let (id, name) = id_name()?;
                Event::WorkspaceDestroyed { id, name }
            }
            "moveworkspacev2" => {
                let (id, name, monitor) = id_name_more()?;
                Event::WorkspaceMoved { id, name, monitor }
            }
            "focusedmonv2" => {
                let (name, id) = data.rsplit_once(',')?;
                Event::FocusedMonitor { name: name.to_string(), workspace_id: id.parse().ok()? }
            }
            "monitoraddedv2" => {
                let (id, name, _) = id_name_more()?;
                Event::MonitorAdded { id, name }
            }
            "monitorremovedv2" => {
                let (id, name, _) = id_name_more()?;
                Event::MonitorRemoved { id, name }
            }
            "activewindow" => {
                let (class, title) = data.split_once(',')?;
                Event::ActiveWindow { class: class.to_string(), title: title.to_string() }
            }
            "activewindowv2" => Event::ActiveWindowAddress(if data.is_empty() { None } else { Some(address(data)?) }),
            "openwindow" => {
                let mut parts = data.splitn(4, ',');
                Event::WindowOpened {
                    address: address(parts.next()?)?,
                    workspace: parts.next()?.to_string(),
                    class: parts.next()?.to_string(),
                    title: parts.next()?.to_string(),
                }
            }
            "activelayout" => Event::ActiveLayout,
            "configreloaded" => Event::ConfigReloaded,
            "openlayer" => Event::LayerOpened(data.to_string()),
            "closewindow" => Event::WindowClosed { address: address(data)? },
            "movewindowv2" => {
                let (addr, rest) = data.split_once(',')?;
                let (id, name) = rest.split_once(',')?;
                Event::WindowMoved { address: address(addr)?, workspace_id: id.parse().ok()?, workspace_name: name.to_string() }
            }
            _ => Event::Other { name: name.to_string(), data: data.to_string() },
        })
    }

    /// Whether `j/monitors` and `j/workspaces` may answer differently after
    /// this event: which workspaces exist, which hold windows, which one each
    /// monitor shows. The shell asks again instead of counting.
    pub fn changes_workspaces(&self) -> bool {
        matches!(
            self,
            Event::Workspace { .. }
                | Event::WorkspaceCreated { .. }
                | Event::WorkspaceDestroyed { .. }
                | Event::WorkspaceMoved { .. }
                | Event::WindowOpened { .. }
                | Event::WindowClosed { .. }
                | Event::WindowMoved { .. }
                | Event::MonitorAdded { .. }
                | Event::MonitorRemoved { .. }
        )
    }
}

/// One line without its newline, `None` at the end of the stream. Bytes that
/// are not UTF-8 become U+FFFD: Hyprland cuts a long title at a byte count,
/// and an error here would make the caller drop the connection.
fn read_line(stream: &mut impl BufRead) -> Option<std::io::Result<String>> {
    let mut line = Vec::new();
    match stream.read_until(b'\n', &mut line) {
        Ok(0) => None,
        Ok(_) => {
            if line.last() == Some(&b'\n') {
                line.pop();
            }
            Some(Ok(String::from_utf8_lossy(&line).into_owned()))
        }
        Err(e) => Some(Err(e)),
    }
}

/// Blocking line reader over `.socket2.sock`. Iterate it on its own thread.
pub struct EventReader {
    stream: BufReader<UnixStream>,
}

impl EventReader {
    pub fn connect() -> Result<Self, HyprError> {
        let path = super::event_socket()?;
        let stream = UnixStream::connect(&path).map_err(|source| HyprError::Io { path, source })?;
        Ok(Self { stream: BufReader::new(stream) })
    }

    /// Dropping it ends the reader, also one that blocks.
    pub fn stop(&self) -> std::io::Result<Stop> {
        let stream = self.stream.get_ref().try_clone()?;
        Ok(Stop::new(move || drop(stream.shutdown(std::net::Shutdown::Both))))
    }
}

impl Iterator for EventReader {
    type Item = std::io::Result<Event>;

    /// Ends when Hyprland closes the socket (it exited).
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match read_line(&mut self.stream)? {
                Ok(line) => {
                    if let Some(ev) = Event::parse(&line) {
                        return Some(Ok(ev));
                    }
                    tracing::debug!("ignoring malformed hyprland event line {line:?}");
                }
                Err(e) => return Some(Err(e)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_the_stop_ends_a_reader_that_blocks() {
        let (ours, _hyprland) = UnixStream::pair().unwrap();
        let mut reader = EventReader { stream: BufReader::new(ours) };
        let stop = reader.stop().unwrap();
        let blocked = std::thread::spawn(move || reader.next().is_none());
        drop(stop);
        assert!(blocked.join().unwrap());
    }

    #[test]
    fn parses_the_events_we_use() {
        assert_eq!(Event::parse("fullscreen>>1"), Some(Event::Fullscreen(true)));
        assert_eq!(Event::parse("fullscreen>>0"), Some(Event::Fullscreen(false)));
        assert_eq!(
            Event::parse("monitoraddedv2>>2,HEADLESS-1,"),
            Some(Event::MonitorAdded { id: 2, name: "HEADLESS-1".into() })
        );
        assert_eq!(
            Event::parse("monitorremovedv2>>0,DP-2,AOC AG276QZD2 2OMR3JA012634"),
            Some(Event::MonitorRemoved { id: 0, name: "DP-2".into() })
        );
        assert_eq!(Event::parse("workspacev2>>3,3"), Some(Event::Workspace { id: 3, name: "3".into() }));
        assert_eq!(
            Event::parse("submap>>resize"),
            Some(Event::Other { name: "submap".into(), data: "resize".into() })
        );
        assert_eq!(Event::parse("openlayer>>quickshell:background"), Some(Event::LayerOpened("quickshell:background".into())));
        assert_eq!(Event::parse("garbage"), None);
        assert_eq!(Event::parse("monitoraddedv2>>notanumber,DP-1,x"), None);
    }

    #[test]
    fn active_window_keeps_the_commas_of_a_title() {
        assert_eq!(
            Event::parse("activewindow>>kitty,host: build, test, ship"),
            Some(Event::ActiveWindow { class: "kitty".into(), title: "host: build, test, ship".into() })
        );
        // The title may hold the event separator too.
        assert_eq!(
            Event::parse("activewindow>>kitty,a >> b"),
            Some(Event::ActiveWindow { class: "kitty".into(), title: "a >> b".into() })
        );
    }

    #[test]
    fn nothing_focused_is_an_empty_active_window() {
        assert_eq!(
            Event::parse("activewindow>>,"),
            Some(Event::ActiveWindow { class: String::new(), title: String::new() })
        );
        assert_eq!(Event::parse("activewindowv2>>"), Some(Event::ActiveWindowAddress(None)));
    }

    #[test]
    fn addresses_read_as_the_json_queries_print_them() {
        assert_eq!(
            Event::parse("activewindowv2>>5655205bb5b0"),
            Some(Event::ActiveWindowAddress(Some("0x5655205bb5b0".into())))
        );
        assert_eq!(
            Event::parse("closewindow>>56551e52b640"),
            Some(Event::WindowClosed { address: "0x56551e52b640".into() })
        );
        assert_eq!(Event::parse("closewindow>>not hex"), None);
    }

    #[test]
    fn window_events() {
        // Captured on 0.57.2: ADDRESS,WORKSPACE NAME,CLASS,TITLE.
        assert_eq!(
            Event::parse("openwindow>>56551e52b640,2,aquamarine,aquamarine - WAYLAND-1"),
            Some(Event::WindowOpened {
                address: "0x56551e52b640".into(),
                workspace: "2".into(),
                class: "aquamarine".into(),
                title: "aquamarine - WAYLAND-1".into(),
            })
        );
        assert_eq!(
            Event::parse("openwindow>>56551e52b640,2,kitty,one, two"),
            Some(Event::WindowOpened {
                address: "0x56551e52b640".into(),
                workspace: "2".into(),
                class: "kitty".into(),
                title: "one, two".into(),
            })
        );
        assert_eq!(
            Event::parse("movewindowv2>>56551e52b640,3,3"),
            Some(Event::WindowMoved { address: "0x56551e52b640".into(), workspace_id: 3, workspace_name: "3".into() })
        );
        assert_eq!(
            Event::parse("movewindowv2>>56551e52b640,-98,special:magic"),
            Some(Event::WindowMoved {
                address: "0x56551e52b640".into(),
                workspace_id: -98,
                workspace_name: "special:magic".into(),
            })
        );
    }

    #[test]
    fn workspace_events() {
        assert_eq!(
            Event::parse("createworkspacev2>>4,4"),
            Some(Event::WorkspaceCreated { id: 4, name: "4".into() })
        );
        assert_eq!(
            Event::parse("destroyworkspacev2>>4,4"),
            Some(Event::WorkspaceDestroyed { id: 4, name: "4".into() })
        );
        assert_eq!(
            Event::parse("moveworkspacev2>>4,4,DP-3"),
            Some(Event::WorkspaceMoved { id: 4, name: "4".into(), monitor: "DP-3".into() })
        );
        assert_eq!(
            Event::parse("focusedmonv2>>DP-3,2"),
            Some(Event::FocusedMonitor { name: "DP-3".into(), workspace_id: 2 })
        );
        assert_eq!(Event::parse("createworkspacev2>>four,4"), None);
    }

    #[test]
    fn the_first_versions_stay_other() {
        // Each comes with a v2 twin; passing both on would wake the shell twice.
        for line in ["workspace>>3", "focusedmon>>DP-3,2", "createworkspace>>4", "destroyworkspace>>4", "movewindow>>56551e52b640,3"] {
            assert!(matches!(Event::parse(line), Some(Event::Other { .. })), "{line}");
        }
    }

    #[test]
    fn says_which_events_change_the_workspaces() {
        let changes = |line: &str| Event::parse(line).unwrap().changes_workspaces();
        for line in [
            "workspacev2>>3,3",
            "createworkspacev2>>4,4",
            "destroyworkspacev2>>4,4",
            "moveworkspacev2>>4,4,DP-3",
            "openwindow>>56551e52b640,2,kitty,~",
            "closewindow>>56551e52b640",
            "movewindowv2>>56551e52b640,3,3",
            "monitoraddedv2>>2,HEADLESS-1,",
            "monitorremovedv2>>2,HEADLESS-1,",
        ] {
            assert!(changes(line), "{line}");
        }
        for line in ["activewindow>>kitty,~", "activewindowv2>>5655205bb5b0", "focusedmonv2>>DP-3,2", "fullscreen>>1", "configreloaded>>"] {
            assert!(!changes(line), "{line}");
        }
    }

    #[test]
    fn a_title_cut_inside_a_character_does_not_end_the_stream() {
        // Hyprland cuts a line at a byte count, which can split a character.
        let mut stream: &[u8] = b"activewindow>>kitty,caf\xc3\nfullscreen>>1\n";
        assert_eq!(read_line(&mut stream).unwrap().unwrap(), "activewindow>>kitty,caf\u{fffd}");
        assert_eq!(read_line(&mut stream).unwrap().unwrap(), "fullscreen>>1");
        assert!(read_line(&mut stream).is_none());
    }
}
