//! Hyprshell core: config, Hyprland IPC, state and view-model.
//!
//! No iced, no wgpu, no display needed. Everything here is unit-testable.

pub mod agenda;
pub mod apps;
pub mod ask;
pub mod bluetooth;
pub mod clock;
pub mod color;
pub mod color_menu;
pub mod config;
pub mod dots;
pub mod control;
pub mod controls;
pub mod ctl;
pub mod game;
pub mod hypr;
pub mod jotter;
pub mod keys;
pub mod little;
pub mod mark;
pub mod media;
pub mod motion;
pub mod polkit;
pub mod pomodoro;
pub mod readout;
pub mod run;
pub mod quit;
pub mod session;
pub mod net;
pub mod notify;
pub mod side;
pub mod snip;
pub mod song;
pub mod state;
pub mod stopwatch;
pub mod system;
pub mod sysbus;
pub mod theme;
pub mod tray;
pub mod updates;
pub mod view;
pub mod wall;
pub mod weather;
pub mod vitals;
pub mod wheel;
pub mod window;
pub mod workspaces;

pub use color::Rgba;
pub use config::Config;
pub use state::State;
pub use side::Side;
pub use view::{SideView, ViewModel};
pub use vitals::{Level, Reading, Sampler, Vital};
pub use window::FocusedWindow;
pub use workspaces::{WorkspaceDot, WorkspaceState};
