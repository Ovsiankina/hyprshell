//! Notifications: the D-Bus server, the notes that pop up, and the history
//! for the control menu. [`Notes`] is plain data that is told the time;
//! [`Server`] is the thin layer over zbus.
//!
//! How the shell wires it:
//!
//! - **State** holds one [`Notes`] and, when it got the name, the [`Server`]
//!   beside it. `Notes::limits` comes from the config.
//! - **Before a note arrives** its [`Note::card`] is filled in with [`fit`]:
//!   only the shell has the fonts to measure with.
//! - **At start and on `hyprshellctl reload`**, unless there is a server
//!   already, call [`Server::start`] on the blocking pool. On
//!   [`NotifyError::Taken`] log one line and go on without: another daemon
//!   owns the name, and it is never taken from it.
//! - **A thread of its own** iterates [`Events`] and sends each [`Event`] into
//!   the loop. `Arrived(note)` goes to [`Notes::arrive`], `Close(id)` to
//!   [`Notes::withdraw`].
//! - **Time:** `now` is `State::now`. After every change sleep until
//!   [`Notes::next_deadline`], then call [`Notes::advance`]; on `None` do not
//!   sleep, nothing is due. Between deadlines only the motion of a card needs
//!   frames: it comes from `Popup::since` and leaves from `Popup::leaving`.
//! - **User actions:** the cross is [`Notes::dismiss`], a click on the title
//!   [`Notes::act`] with [`DEFAULT_ACTION`], the button (`Note::button`)
//!   [`Notes::act`] with its key, the pointer over the cards [`Notes::point`],
//!   "clear" [`Notes::clear`], the quiet button [`Notes::set_quiet`], opening
//!   and closing the control menu [`Notes::set_menu_open`].
//! - **Every method that returns signals** wants them handed to
//!   [`Server::emit`]: they are how a program learns what was clicked.
//! - **Without a widget yet:** groups ([`Notes::groups`], [`Notes::fold`],
//!   [`Notes::dismiss_app`]), copying ([`Note::copy`]), and pulling a note
//!   sideways ([`Notes::grab`], [`Notes::pull`], [`Notes::let_go`]).
//! - **Across a restart:** [`history`] has the file; the shell writes it when
//!   [`Notes::changes`] has moved on.
//! - A card whose life ran out is not reported as closed: it is still on the
//!   list and its actions still work there.

pub mod card;
pub(crate) mod clean;
pub mod history;
mod model;
mod server;

use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Local};

pub use card::{CardParts, CardText, fit};
pub use model::{DOTS, DRAG_OUT, EXTRA, Group, Limits, Notes, Popup};
pub use server::{Event, Events, NotifyError, Server, next_id};

/// The key of the action a click on the note itself stands for.
pub const DEFAULT_ACTION: &str = "default";

/// One notification. Its texts are already safe to draw.
#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub time: DateTime<Local>,
    pub title: String,
    pub body: String,
    pub urgent: bool,
    pub actions: Vec<Action>,
    /// Stays on the list after one of its actions was picked.
    pub resident: bool,
    /// Not kept across a restart: only true while it is said.
    pub transient: bool,
    /// How long the sender wants it on screen. `None` leaves it to the
    /// shell, zero means until someone deals with it.
    pub timeout: Option<Duration>,
    /// All that is kept of a note's pictures. Nothing was opened or checked:
    /// a view that draws a path must take regular files only.
    pub icon: Option<Icon>,
    /// A warning of the battery: nothing holds it back.
    pub alarm: Option<Alarm>,
    /// What of the texts fits on a card.
    pub card: CardText,
}

/// The battery's cards. They come through quiet, game mode and the control
/// menu, and wait behind nobody.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alarm {
    Low,
    /// Its title is on red and a heartbeat stands under it.
    Counts,
    /// The same, and nobody can close it.
    Firm,
}

impl Alarm {
    pub fn counts(self) -> bool {
        self != Alarm::Low
    }
}

impl Note {
    /// The last warning of the battery.
    pub fn counts(&self) -> bool {
        self.alarm.is_some_and(Alarm::counts)
    }

    /// The one action a card has room for: the first that is not the click
    /// on the note itself.
    pub fn button(&self) -> Option<&Action> {
        self.actions.iter().find(|a| a.key != DEFAULT_ACTION)
    }

    /// The one beside it. Only an alarm has two.
    pub fn second(&self) -> Option<&Action> {
        self.actions.get(1).filter(|_| self.alarm.is_some())
    }

    fn firm(&self) -> bool {
        self.alarm == Some(Alarm::Firm)
    }

    /// Its text for the clipboard, or its title when it has no text.
    pub fn copy(&self) -> crate::controls::Order {
        crate::controls::Order::Copy(if self.body.is_empty() { &self.title } else { &self.body }.clone())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Action {
    /// Goes back to the sender as it came.
    pub key: String,
    pub label: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Icon {
    /// From the icon theme.
    Name(String),
    Path(PathBuf),
}

/// What the sender of a note must be told.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Signal {
    Action { id: u32, key: String },
    Closed { id: u32, reason: Reason },
}

/// Why a note is gone, with the numbers of the notification spec.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    Expired = 1,
    Dismissed = 2,
    Withdrawn = 3,
}
