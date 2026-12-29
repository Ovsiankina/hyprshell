//! Snip and record: pick a part of the frozen screen, as a picture or as a
//! video. `docs/design/specs/snip.md`; where it is silent, `7-snip.js`.
//!
//! Every `Rect` here is in logical pixels from the corner of its screen,
//! except what [`cut`] returns, which is in pixels of the frame.
//!
//! `draw` holds what is drawn on a picture and `paint` makes its pixels, `pins`
//! says where pinned pictures are, and `scroll` takes a page that is longer than
//! the screen.
//!
//! # How the shell wires it
//!
//! [`runner`] gives the [`Runner`]. "Worker" is the blocking pool; nothing below
//! may run on the UI thread except the calls on [`Selection`].
//!
//! **Open** (`hyprshellctl snip` or `record`), when nothing is open:
//! 1. On a worker, before any surface is mapped: `hypr::monitors()`,
//!    `hypr::clients()`, `hypr::layers()`, [`pointer`], and [`capture`] for
//!    each monitor. Make one [`Screen`] per monitor with [`Screen::new`]; give
//!    it the shell's own process id and the boxes of its own visible panels.
//!    `(Vec<Screen>, Vec<Frame>, pointer)` crosses into the loop.
//! 2. In the loop: [`Selection::new`], then map one `overlay` surface per
//!    output. [`Frame::rgba`] is the texture, uploaded once.
//! 3. On a worker, per output: [`Screen::content`]. The result goes into
//!    [`Selection::add_content`].
//!
//! The command again while it is open is [`Selection::again`]; while a video
//! is running it is [`Video::stop`].
//!
//! **From then on** the shell talks to [`Snip`], which goes from picking to
//! the flash or to the recording. Input goes to [`Snip::selection`]: `moved`,
//! `press`, `release`, `scroll` and `key`. What they answer goes through
//! [`Snip::follow`], which says what is to be done:
//! - [`Job::Shot`]: [`Screen::picture`] on a worker, then what its [`How`] says:
//!   [`save_shot`], [`copy_text`], [`translate`] or [`search`]; notify with what
//!   came of it. For [`How::Ask`] the picture goes to `State::ask_hand`.
//! - [`Job::Record`]: [`Video::start`], [`Snip::started`] and [`Video::wait`],
//!   the first and the last on one thread that does nothing else: it returns
//!   when the file is finished, or when the recorder died, and the recorder is
//!   told to stop when that thread or the whole shell ends. `stop`, the bar's
//!   cell and both commands call [`Video::stop`].
//!
//! **View:** [`Snip::sight`] per output is the view-model, and
//! [`Snip::deadline`] the only timer: the tag, and the time of a recording.
//! Text widths are the view's to measure: [`name_tab`], [`tag_place`] and
//! [`time_plate`] take them.

mod content;
mod draw;
mod frame;
mod output;
mod paint;
mod pins;
mod place;
mod read;
mod scroll;
mod select;
mod stage;
mod target;
#[cfg(test)]
mod tests;
mod video;
mod wheel;

pub use content::content;
#[cfg(test)]
use content::without_twins;
pub use draw::{Hand, INKS, OWN, Shape, Tool, WIDTHS, inks};
pub use frame::{Frame, cut};
pub use output::{EDITOR, PICTURES, Process, Runner, Shot, SnipError, System, capture, capture_window, edit, folder, runner, save_shot};
pub use paint::{paint, painted};
pub use pins::{Pin, Pins};
pub use place::{Border, Side, TagPlace, name_tab, tag_place, time_plate, tools_plate, wheel_plate};
pub use read::{Translation, copy_text, search, translate};
pub use scroll::{End, Halt, scroll};
pub use select::{Act, How, Key, Kind, Look, Says, Selection, TIP_MS, Tag};
pub use stage::{Desk, Job, Sight, Snip};
pub use target::{Pick, Screen, Target, Way};
pub use video::{VIDEOS, Video};

/// The tag folding to its icon, and opening again.
pub const FOLD_MS: u64 = 130;
/// The flash over a box that was taken.
pub const FLASH_MS: u64 = 200;
pub const FLASH_ALPHA: f32 = 0.85;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub fn area(self) -> i64 {
        self.w as i64 * self.h as i64
    }

    /// Both edges count, so a pointer at the very edge of the screen is inside.
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.x && y >= self.y && x <= self.right() && y <= self.bottom()
    }

    /// The smallest box around both.
    pub fn around(self, other: Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect { x, y, w: self.right().max(other.right()) - x, h: self.bottom().max(other.bottom()) - y }
    }

    /// `None` when they share no pixel.
    pub fn intersect(self, other: Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (w, h) = (self.right().min(other.right()) - x, self.bottom().min(other.bottom()) - y);
        (w > 0 && h > 0).then_some(Rect { x, y, w, h })
    }
}

/// In memory and nobody else's, where there is such a folder.
pub fn private_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, Into::into)
}

/// Where the pointer is, from the layout's origin. Blocking, one request.
pub fn pointer() -> Option<(i32, i32)> {
    #[derive(serde::Deserialize)]
    struct Position {
        x: i32,
        y: i32,
    }
    let reply = crate::hypr::request("j/cursorpos").ok()?;
    serde_json::from_str(&reply).ok().map(|p: Position| (p.x, p.y))
}
