//! The layer from the first frame to the last: picking, then the flash over
//! a picture, or a recording with its time.

use super::draw::{Drawing, Hand, INKS, Shape, Then, Tool};
use super::{Act, FLASH_ALPHA, FLASH_MS, FOLD_MS, Halt, How, Kind, Look, Rect, Says, Screen, Selection, Video, cut};
use crate::color::{Hsl, Rgba};
use crate::motion::{Ease, FAST, Pace, Tween};
use std::time::Duration;

/// CSS `ease-out`.
const EASE_OUT: Ease = Ease(0.0, 0.0, 0.58, 1.0);

/// What the shell has to do with what was picked.
#[derive(Clone, PartialEq, Debug)]
pub enum Job {
    /// Cut it out of the frozen frame with the shapes on it, and do what `how`
    /// says with it.
    Shot { screen: Screen, rect: Rect, how: How, shapes: Vec<Shape> },
    /// [`super::scroll`] on a thread; how tall it is goes to [`Snip::grew`].
    Scroll { screen: Screen, rect: Rect, halt: Halt },
    /// Start a recorder and hand it to [`Snip::started`].
    /// For `Kind::Video` the config decides about the sound.
    Record { screen: Screen, rect: Rect, kind: Kind },
}

#[derive(Clone, PartialEq, Debug)]
enum Stage {
    Picking(Selection),
    /// On the box that was picked. The selection keeps the screens.
    Drawing { selection: Selection, output: String, rect: Rect, drawing: Drawing, at: (i32, i32) },
    /// The page under the box is on its way through it.
    Scrolling { output: String, rect: Rect, halt: Halt, tall: Option<u32> },
    /// Over the box of a picture that was taken.
    Flash { output: String, rect: Rect, alpha: Tween },
    /// The recorder is on its way.
    Starting { output: String, rect: Rect },
    Recording(Video),
}

impl Stage {
    fn flash(output: String, rect: Rect, now: Duration, pace: Pace) -> Stage {
        let mut alpha = Tween::still(FLASH_ALPHA);
        alpha.retarget(0.0, now, 0, pace.decor(FLASH_MS), EASE_OUT);
        Stage::Flash { output, rect, alpha }
    }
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
    Draw { rect: Rect, desk: Desk },
    Flash { rect: Rect, alpha: f32 },
    /// A recording, or a page that scrolls: then the time is how tall it is.
    Record { rect: Rect, time: String },
}

/// What the plate with the tools shows.
#[derive(Clone, PartialEq, Debug)]
pub struct Desk {
    pub tool: Tool,
    pub inks: [Rgba; INKS],
    pub ink: usize,
    /// The wheel is open, on this color.
    pub wheel: Option<Hsl>,
    pub width: usize,
    pub undo: bool,
    pub redo: bool,
    /// Another number is another picture under it.
    pub changes: u32,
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

    /// The screen is frozen, and the surfaces on it take the keyboard.
    pub fn is_picking(&self) -> bool {
        matches!(self.stage, Stage::Picking(_) | Stage::Drawing { .. })
    }

    /// Its output, where the pointer is there, and the drawing.
    pub fn drawing(&mut self) -> Option<(&str, (i32, i32), &mut Drawing)> {
        match &mut self.stage {
            Stage::Drawing { output, drawing, at, .. } => Some((output, *at, drawing)),
            _ => None,
        }
    }

    pub fn is_drawing(&self) -> bool {
        matches!(self.stage, Stage::Drawing { .. })
    }

    /// `Err` when it is to be dropped.
    pub fn draw(&mut self, hand: Hand, now: Duration, pace: Pace) -> Result<Option<Job>, ()> {
        let Stage::Drawing { selection, output, rect, drawing, at } = &mut self.stage else { return Ok(None) };
        if let Hand::Moved(to) = hand {
            *at = to;
        }
        let how = match drawing.hand(hand) {
            Then::Nothing => return Ok(None),
            Then::Close => return Err(()),
            Then::Take(how) => how,
        };
        let job = selection.screen(output).cloned().map(|screen| Job::Shot { screen, rect: *rect, how, shapes: drawing.shapes().to_vec() });
        self.stage = Stage::flash(output.clone(), *rect, now, pace);
        Ok(job)
    }

    /// The halt of a page that scrolls.
    pub fn scrolling(&self) -> Option<&Halt> {
        match &self.stage {
            Stage::Scrolling { halt, .. } => Some(halt),
            _ => None,
        }
    }

    pub fn grew(&mut self, of: &Halt, now: u32) {
        if let Stage::Scrolling { halt, tall, .. } = &mut self.stage
            && halt == of
        {
            *tall = Some(now);
        }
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
    pub fn follow(&mut self, act: Act, inks: [Rgba; INKS], now: Duration, pace: Pace) -> Option<Job> {
        let screen = |s: &Self, output: &str| match &s.stage {
            Stage::Picking(selection) => selection.screen(output).cloned(),
            _ => None,
        };
        let job = match act {
            Act::None | Act::Close => None,
            Act::Shot { output, rect, how: How::Draw } => {
                let screen = screen(self, &output)?;
                let Stage::Picking(selection) = &self.stage else { return None };
                let scale = (screen.pixels.0 as f32 / screen.size.0 as f32, screen.pixels.1 as f32 / screen.size.1 as f32);
                let drawing = Drawing::new(cut(rect, screen.size, screen.pixels), scale, inks);
                self.stage = Stage::Drawing { selection: selection.clone(), output, rect, drawing, at: selection.at() };
                None
            }
            Act::Shot { output, rect, how: How::Scroll } => {
                let (screen, halt) = (screen(self, &output)?, Halt::default());
                self.stage = Stage::Scrolling { output, rect, halt: halt.clone(), tall: None };
                Some(Job::Scroll { screen, rect, halt })
            }
            Act::Shot { output, rect, how } => {
                let screen = screen(self, &output)?;
                self.stage = Stage::flash(output, rect, now, pace);
                Some(Job::Shot { screen, rect, how, shapes: Vec::new() })
            }
            Act::Record { output, rect, kind } => {
                let screen = screen(self, &output)?;
                self.stage = Stage::Starting { output, rect };
                Some(Job::Record { screen, rect, kind })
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
            Stage::Picking(selection) | Stage::Drawing { selection, .. } => selection.screen(name).is_some(),
            Stage::Flash { output, .. } | Stage::Starting { output, .. } | Stage::Scrolling { output, .. } => output == name,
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
            Stage::Drawing { output, rect, drawing, .. } if output == name => Sight::Draw {
                rect: *rect,
                desk: Desk {
                    tool: drawing.tool,
                    inks: drawing.inks,
                    ink: drawing.ink,
                    wheel: drawing.mixing.then(|| drawing.own()),
                    width: drawing.width,
                    undo: drawing.can_undo(),
                    redo: drawing.can_redo(),
                    changes: drawing.changes,
                },
            },
            // The others stay dark: a surface that goes takes the keyboard along.
            Stage::Drawing { .. } => Sight::Pick { look: Look::default(), says: None, fold: 0.0, size: String::new() },
            Stage::Scrolling { rect, tall, .. } => Sight::Record { rect: *rect, time: tall.map_or("scroll".into(), |t| format!("{t} px")) },
            Stage::Flash { rect, alpha, .. } => Sight::Flash { rect: *rect, alpha: alpha.value(now) },
            Stage::Starting { rect, .. } => Sight::Record { rect: *rect, time: "00:00".into() },
            Stage::Recording(video) => Sight::Record { rect: video.rect, time: video.time(now) },
        })
    }
}
