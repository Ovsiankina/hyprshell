//! The workspaces cell of the bar: numbered dots, one row per monitor.
//! Derived from `j/monitors` and `j/workspaces`; nothing is counted from
//! events. Ask again after an event whose `changes_workspaces()` is true.

use crate::hypr::{ConfigProvider, Monitor, Workspace};
use std::collections::BTreeMap;

/// How many dots the cell has when the config does not say.
pub const DEFAULT_COUNT: u32 = 9;

/// The dots stand in groups of this many, about what one monitor uses.
pub const GROUP: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorkspaceState {
    /// The number only.
    Empty,
    /// Has windows.
    Occupied,
    /// The one this monitor shows, with or without windows.
    Active,
}

/// One numbered dot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WorkspaceDot {
    /// The workspace's id, which is also what the dot reads.
    pub number: u32,
    pub state: WorkspaceState,
    /// This workspace and the next both have windows, so the two dots are
    /// drawn as one shape. Never across two groups.
    pub joins_next: bool,
}

/// The dots `1..=count` for every monitor, by monitor name. Workspaces
/// outside that range (special, named, beyond `count`) have no dot.
pub fn dots(workspaces: &[Workspace], monitors: &[Monitor], count: u32) -> BTreeMap<String, Vec<WorkspaceDot>> {
    let has_windows = |n: u32| workspaces.iter().any(|w| w.id == i64::from(n) && w.windows > 0);
    monitors
        .iter()
        .map(|m| {
            let row = (1..=count)
                .map(|n| WorkspaceDot {
                    number: n,
                    state: if m.active_workspace.id == i64::from(n) {
                        WorkspaceState::Active
                    } else if has_windows(n) {
                        WorkspaceState::Occupied
                    } else {
                        WorkspaceState::Empty
                    },
                    joins_next: n < count && n % GROUP != 0 && has_windows(n) && has_windows(n + 1),
                })
                .collect();
            (m.name.clone(), row)
        })
        .collect()
}

/// What to send with `hypr::request` for a click on dot `number`.
pub fn dispatch(number: u32, provider: ConfigProvider) -> String {
    match provider {
        ConfigProvider::Legacy => format!("dispatch workspace {number}"),
        ConfigProvider::Lua => format!("dispatch hl.dsp.focus({{ workspace = {number} }})"),
    }
}

/// The next workspace of the monitor, also an empty one, or the one before.
pub fn step(by: i32, provider: ConfigProvider) -> String {
    match provider {
        ConfigProvider::Legacy => format!("dispatch workspace r{by:+}"),
        ConfigProvider::Lua => format!("dispatch hl.dsp.focus({{ workspace = \"r{by:+}\" }})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::WorkspaceRef;
    use WorkspaceState::{Active, Empty, Occupied};

    fn monitor(name: &str, active: i64) -> Monitor {
        Monitor { name: name.into(), active_workspace: WorkspaceRef { id: active, name: active.to_string() }, ..Default::default() }
    }

    fn workspace(id: i64, windows: u32) -> Workspace {
        Workspace { id, name: id.to_string(), windows, ..Default::default() }
    }

    fn states(dots: &[WorkspaceDot]) -> Vec<WorkspaceState> {
        dots.iter().map(|d| d.state).collect()
    }

    fn joins(dots: &[WorkspaceDot]) -> Vec<u32> {
        dots.iter().filter(|d| d.joins_next).map(|d| d.number).collect()
    }

    #[test]
    fn each_monitor_gets_its_own_row() {
        // `j/monitors` and `j/workspaces` on 0.57.2, trimmed.
        let monitors: Vec<Monitor> = serde_json::from_str(
            r#"[{"id":0,"name":"DP-2","focused":true,"activeWorkspace":{"address":"1","id":1,"type":"normal","name":"1"}},
                {"id":1,"name":"DP-3","focused":false,"activeWorkspace":{"address":"2","id":2,"type":"normal","name":"2"}}]"#,
        )
        .unwrap();
        let workspaces: Vec<Workspace> = serde_json::from_str(
            r#"[{"address":"1","id":1,"type":"normal","name":"1","monitor":"DP-2","monitorID":0,"windows":1,"hasfullscreen":false,"ispersistent":false},
                {"address":"2","id":2,"type":"normal","name":"2","monitor":"DP-3","monitorID":1,"windows":1,"hasfullscreen":false,"ispersistent":false}]"#,
        )
        .unwrap();
        let rows = dots(&workspaces, &monitors, DEFAULT_COUNT);
        assert_eq!(rows.keys().collect::<Vec<_>>(), ["DP-2", "DP-3"]);
        assert_eq!(states(&rows["DP-2"]), [Active, Occupied, Empty, Empty, Empty, Empty, Empty, Empty, Empty]);
        assert_eq!(states(&rows["DP-3"]), [Occupied, Active, Empty, Empty, Empty, Empty, Empty, Empty, Empty]);
        assert_eq!(rows["DP-2"].iter().map(|d| d.number).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn neighbours_that_both_have_windows_join_up() {
        let workspaces = [workspace(1, 2), workspace(2, 1), workspace(3, 3), workspace(5, 1)];
        let rows = dots(&workspaces, &[monitor("DP-2", 1)], 8);
        // The active one joins like any other that has windows.
        assert_eq!(joins(&rows["DP-2"]), [1, 2]);
        let all: Vec<Workspace> = (1..=9).map(|n| workspace(n, 1)).collect();
        assert_eq!(joins(&dots(&all, &[monitor("DP-2", 1)], 9)["DP-2"]), [1, 2, 4, 5, 7, 8], "not over the gap between two groups");
    }

    #[test]
    fn an_active_workspace_without_windows_joins_nothing() {
        let workspaces = [workspace(1, 1), workspace(2, 0), workspace(3, 1)];
        let rows = dots(&workspaces, &[monitor("DP-2", 2)], 8);
        assert_eq!(states(&rows["DP-2"])[..3], [Occupied, Active, Occupied]);
        assert_eq!(joins(&rows["DP-2"]), [] as [u32; 0]);
    }

    #[test]
    fn a_workspace_that_exists_without_windows_is_empty() {
        // A persistent workspace, or the one shown on another monitor.
        let rows = dots(&[workspace(1, 1), workspace(4, 0)], &[monitor("DP-2", 1), monitor("DP-3", 4)], 8);
        assert_eq!(rows["DP-2"][3].state, Empty);
        assert_eq!(rows["DP-3"][3].state, Active);
    }

    #[test]
    fn the_row_ends_at_count() {
        let workspaces = [workspace(5, 1), workspace(6, 1), workspace(-98, 1)];
        let rows = dots(&workspaces, &[monitor("DP-2", 6)], 5);
        // Workspace 6 is shown on the monitor but has no dot, and 5 has
        // nothing to join. A special workspace has a negative id.
        assert_eq!(states(&rows["DP-2"]), [Empty, Empty, Empty, Empty, Occupied]);
        assert_eq!(joins(&rows["DP-2"]), [] as [u32; 0]);
        assert!(dots(&workspaces, &[monitor("DP-2", 6)], 0)["DP-2"].is_empty());
    }

    #[test]
    fn no_monitor_no_row() {
        assert!(dots(&[workspace(1, 1)], &[], 8).is_empty());
    }

    #[test]
    fn a_click_is_written_for_the_config_manager_in_use() {
        assert_eq!(dispatch(3, ConfigProvider::Legacy), "dispatch workspace 3");
        assert_eq!(dispatch(3, ConfigProvider::Lua), "dispatch hl.dsp.focus({ workspace = 3 })");
        assert_eq!(step(-1, ConfigProvider::Legacy), "dispatch workspace r-1");
        assert_eq!(step(2, ConfigProvider::Lua), "dispatch hl.dsp.focus({ workspace = \"r+2\" })");
    }
}
