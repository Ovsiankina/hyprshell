//! The layer from the first frame to the last: picking, then the flash over
//! a picture, or a recording with its time.

use super::{Act, FLASH_ALPHA, FLASH_MS, FOLD_MS, How, Look, Rect, Says, Screen, Selection, Video};
use crate::motion::{Ease, FAST, Pace, Tween};
use std::time::Duration;

/// CSS `ease-out`.
const EASE_OUT: Ease = Ease(0.0, 0.0, 0.58, 1.0);

/// What the shell has to do with what was picked.
#[derive(Clone, PartialEq, Debug)]
pub enum Job {
    /// Cut it out of the frozen frame, and do what `how` says with it.
    Shot { screen: Screen, rect: Rect, how: How },
    /// Start a recorder and hand it to [`Snip::started`].
    /// Without `sound` the config decides.
    Record { screen: Screen, rect: Rect, sound: bool },
}

#[derive(Clone, PartialEq, Debug)]
enum Stage {
    Picking(Selection),
    /// Over the box of a picture that was taken.
    Flash { output: String, rect: Rect, alpha: Tween },
    /// The recorder is on its way.
    Starting { output: String, rect: Rect },
    Recording(Video),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Snip {
    stage: Stage,
    /// How far the tag is folded open, 0 to 1.
    fold: Tween,
    /// What the tag said last: it is still read while it folds.
    said: Option<Says>,
}

/// One surface at one moment.
#[derive(Clone, PartialEq, Debug)]
pub enum Sight {
    Pick {
        look: Look,
        /// The words in the tag and how much of them shows.
        says: Option<Says>,
        fold: f32,
        /// The size of the lit box, for its tab.
        size: String,
    },
    Flash { rect: Rect, alpha: f32 },
    Record { rect: Rect, time: String },
}

impl Snip {
    /// The tag is open in the first frame, if it has anything to say.
    pub fn picking(selection: Selection, now: Duration) -> Self {
        let says = selection.says(now);
        Self { stage: Stage::Picking(selection), fold: Tween::still(if says.is_some() { 1.0 } else { 0.0 }), said: says }
    }

    pub fn selection(&mut self) -> Option<&mut Selection> {
        match &mut self.stage {
            Stage::Picking(selection) => Some(selection),
            _ => None,
        }
    }

    pub fn is_picking(&self) -> bool {
        matches!(self.stage, Stage::Picking(_))
    }

    /// A recorder is running, or on its way.
    pub fn is_recording(&self) -> bool {
        matches!(self.stage, Stage::Starting { .. } | Stage::Recording(_))
    }

    pub fn video(&self) -> Option<&Video> {
        match &self.stage {
            Stage::Recording(video) => Some(video),
            _ => None,
        }
    }

    /// Follows what a call on [`Snip::selection`] answered. `Act::Close` is
    /// the caller's: it drops this.
    pub fn follow(&mut self, act: Act, now: Duration, pace: Pace) -> Option<Job> {
        let screen = |s: &Self, output: &str| match &s.stage {
            Stage::Picking(selection) => selection.screen(output).cloned(),
            _ => None,
        };
        let job = match act {
            Act::None | Act::Close => None,
            Act::Shot { output, rect, how } => {
                let screen = screen(self, &output)?;
                let mut alpha = Tween::still(FLASH_ALPHA);
                alpha.retarget(0.0, now, 0, pace.decor(FLASH_MS), EASE_OUT);
                self.stage = Stage::Flash { output, rect, alpha };
                Some(Job::Shot { screen, rect, how })
            }
            Act::Record { output, rect, sound } => {
                let screen = screen(self, &output)?;
                self.stage = Stage::Starting { output, rect };
                Some(Job::Record { screen, rect, sound })
            }
        };
        self.settle(now, pace);
        job
    }

    /// The recorder runs. One that nobody waits for any more comes back, to
    /// be stopped.
    pub fn started(&mut self, video: Video) -> Option<Video> {
        match self.stage {
            Stage::Starting { .. } => {
                self.stage = Stage::Recording(video);
                None
            }
            _ => Some(video),
        }
    }

    /// Fold the tag, or open it, when what it says came or went.
    pub fn settle(&mut self, now: Duration, pace: Pace) {
        let Stage::Picking(selection) = &self.stage else { return };
        let says = selection.says(now);
        let open = if says.is_some() { 1.0 } else { 0.0 };
        if self.fold.target() != open {
            self.fold.retarget(open, now, 0, pace.control(FOLD_MS), FAST);
        }
        self.said = says.or(self.said.take());
    }

    /// The flash has died away.
    pub fn gone(&self, now: Duration) -> bool {
        matches!(&self.stage, Stage::Flash { alpha, .. } if !alpha.running(now))
    }

    pub fn moving(&self, now: Duration) -> bool {
        match &self.stage {
            Stage::Picking(_) => self.fold.running(now),
            Stage::Flash { alpha, .. } => alpha.running(now),
            _ => false,
        }
    }

    /// When this next changes by itself, in shell time.
    pub fn deadline(&self, now: Duration) -> Option<Duration> {
        match &self.stage {
            Stage::Picking(selection) => selection.wake(now).map(|rest| now + rest),
            Stage::Recording(video) => Some(now + video.wake(now)),
            _ => None,
        }
    }

    /// Only your own box and a recording have paint.
    pub fn painted(&self) -> bool {
        match &self.stage {
            Stage::Picking(selection) => selection.own().is_some(),
            stage => !matches!(stage, Stage::Flash { .. }),
        }
    }

    pub fn holds(&self, name: &str) -> bool {
        match &self.stage {
            Stage::Picking(selection) => selection.screen(name).is_some(),
            Stage::Flash { output, .. } | Stage::Starting { output, .. } => output == name,
            Stage::Recording(video) => video.output == name,
        }
    }

    /// `None` for an output that shows nothing of it.
    pub fn sight(&self, name: &str, now: Duration) -> Option<Sight> {
        if !self.holds(name) {
            return None;
        }
        Some(match &self.stage {
            Stage::Picking(selection) => {
                let look = selection.look(name, now);
                let size = look.lit.as_ref().zip(selection.screen(name)).map(|(l, s)| s.size_text(l.rect)).unwrap_or_default();
                // Only the screen with the tag changes when the tag does.
                let (says, fold) = if look.tag.is_some() { (self.said.clone(), self.fold.value(now)) } else { (None, 0.0) };
                Sight::Pick { look, says, fold, size }
            }
            Stage::Flash { rect, alpha, .. } => Sight::Flash { rect: *rect, alpha: alpha.value(now) },
            Stage::Starting { rect, .. } => Sight::Record { rect: *rect, time: "00:00".into() },
            Stage::Recording(video) => Sight::Record { rect: video.rect, time: video.time(now) },
        })
    }
}
