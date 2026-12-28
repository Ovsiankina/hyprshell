//! Hyprshell core: config, Hyprland IPC, state and view-model.
//!
//! No iced, no wgpu, no display needed. Everything here is unit-testable.

pub mod apps;
pub mod bluetooth;
pub mod clock;
pub mod color;
pub mod config;
pub mod ctl;
pub mod hypr;
pub mod media;
pub mod motion;
pub mod net;
pub mod side;
pub mod state;
pub mod sysbus;
pub mod theme;
pub mod updates;
pub mod view;
pub mod vitals;
pub mod window;
pub mod workspaces;

pub use color::Rgba;
pub use config::Config;
pub use state::State;
pub use side::Side;
pub use view::{ClockView, SideView, TickRate, ViewModel};
pub use vitals::{Level, Reading, Sampler, Vital};
pub use window::FocusedWindow;
pub use workspaces::{WorkspaceDot, WorkspaceState};
