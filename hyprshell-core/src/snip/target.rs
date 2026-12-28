//! What can be picked: the windows and panels of one screen, and the content
//! inside them.

use super::{Frame, Rect, content, cut};
use crate::hypr::{Client, Layer, Monitor};
use crate::window::FocusedWindow;

/// Nothing smaller is offered: some shells keep surfaces of one pixel.
const LEAST: i32 = 8;

/// A box as it is offered: the words of its tab, and where it is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pick {
    pub name: String,
    pub rect: Rect,
}

/// A window or a panel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Target {
    pub name: String,
    pub rect: Rect,
    /// Content boxes, empty until [`Screen::add_content`].
    pub kids: Vec<Rect>,
    /// False for a wallpaper: only its content can be picked.
    pub offered: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Left,
    Down,
    Up,
    Right,
}

/// One monitor and what is on it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Screen {
    pub name: String,
    /// Its corner in the layout, logical.
    pub origin: (i32, i32),
    pub size: (i32, i32),
    /// The size of its frame.
    pub pixels: (u32, u32),
    /// From the lowest up.
    pub targets: Vec<Target>,
}

impl Screen {
    /// `own_pid` and `own`: the shell's surfaces are larger than what is seen
    /// of them and all share one namespace, so they are left out and the
    /// caller names its visible panels itself, in this screen's coordinates.
    pub fn new(monitor: &Monitor, clients: &[Client], layers: &[Layer], own_pid: i64, own: &[(String, Rect)]) -> Screen {
        // Odd transforms are the ones turned by 90 or 270 degrees.
        let pixels = if monitor.transform % 2 == 0 { (monitor.width, monitor.height) } else { (monitor.height, monitor.width) };
        let logical = |v: u32| (v as f64 / if monitor.scale > 0.0 { monitor.scale } else { 1.0 }).round() as i32;
        let size = (logical(pixels.0), logical(pixels.1));
        let whole = Rect { x: 0, y: 0, w: size.0, h: size.1 };
        let place = |x: i32, y: i32, w: i32, h: i32| {
            Rect { x: x - monitor.x, y: y - monitor.y, w, h }.intersect(whole).filter(|b| b.w >= LEAST && b.h >= LEAST)
        };

        let panels = |levels: std::ops::RangeInclusive<u8>| {
            layers
                .iter()
                .filter(move |l| l.monitor == monitor.name && levels.contains(&l.level) && l.alpha > 0.0)
                .filter_map(|l| {
                    let rect = place(l.x, l.y, l.w, l.h)?;
                    // The whole screen has its own key. Below the windows it
                    // is a wallpaper, above them an empty cover.
                    let covers = rect == whole;
                    if if covers { l.level > 1 } else { l.pid == own_pid } {
                        return None;
                    }
                    let name = l.namespace.rsplit(':').next().unwrap_or_default().to_lowercase();
                    Some(Target { name, rect, kids: Vec::new(), offered: !covers })
                })
        };

        let special = monitor.special_workspace.id;
        let mut windows: Vec<&Client> = clients
            .iter()
            // shortcut: a floating window that hangs over from another monitor is not offered, add it when someone misses it.
            .filter(|c| c.monitor == monitor.id && !c.hidden)
            .filter(|c| c.workspace.id == monitor.active_workspace.id || (special != 0 && c.workspace.id == special))
            .collect();
        // Hyprland lists them from the bottom up, but tiled and floating ones
        // mixed. The sort is stable.
        windows.sort_by_key(|c| {
            let tier = if c.fullscreen & 2 != 0 { 3 } else if c.floating { 2 } else { c.fullscreen & 1 };
            (special != 0 && c.workspace.id == special, tier)
        });
        let covered = windows.iter().any(|c| c.fullscreen & 2 != 0);

        let mut all: Vec<Target> = panels(0..=1).collect();
        all.extend(windows.iter().filter_map(|c| {
            let name = FocusedWindow::new(&c.class, &c.title).app;
            let name = if name.is_empty() { "window".into() } else { name };
            Some(Target { name, rect: place(c.at.0, c.at.1, c.size.0, c.size.1)?, kids: Vec::new(), offered: true })
        }));
        // Hyprland hides the `top` level under a fullscreen window.
        all.extend(panels(if covered { 3..=3 } else { 2..=3 }));
        all.extend(own.iter().filter_map(|(name, b)| {
            Some(Target { name: name.clone(), rect: b.intersect(whole)?, kids: Vec::new(), offered: true })
        }));

        let targets = (0..all.len())
            .filter(|&i| !all[i + 1..].iter().any(|above| above.rect.intersect(all[i].rect) == Some(all[i].rect)))
            .map(|i| all[i].clone())
            .collect();
        Screen { name: monitor.name.clone(), origin: (monitor.x, monitor.y), size, pixels, targets }
    }

    pub fn whole(&self) -> Rect {
        Rect { x: 0, y: 0, w: self.size.0, h: self.size.1 }
    }

    /// The content of every target, in their order. Slow: tens of ms.
    pub fn content(&self, frame: &Frame) -> Vec<Vec<Rect>> {
        self.targets.iter().map(|t| content(frame, t.rect, self.size)).collect()
    }

    /// Takes what [`Screen::content`] found, without what lies mostly under
    /// something else: there the frame shows the thing on top.
    pub fn add_content(&mut self, found: Vec<Vec<Rect>>) {
        for (i, mut kids) in found.into_iter().enumerate().take(self.targets.len()) {
            let above: Vec<Rect> = self.targets[i + 1..].iter().map(|t| t.rect).collect();
            kids.retain(|k| {
                let hidden: i64 = above.iter().filter_map(|a| a.intersect(*k)).map(Rect::area).sum();
                (hidden as f64) < k.area() as f64 * 0.6
            });
            self.targets[i].kids = kids;
        }
    }

    /// The index of what lies on top at a point.
    pub(super) fn top(&self, at: (i32, i32)) -> Option<usize> {
        self.targets.iter().rposition(|t| t.rect.contains(at))
    }

    /// The boxes a click at a point could take, the innermost first. The
    /// wheel walks through them.
    pub fn stack(&self, at: (i32, i32)) -> Vec<Pick> {
        let Some(top) = self.top(at).map(|i| &self.targets[i]) else { return Vec::new() };
        let mut stack: Vec<Pick> = top.kids.iter().filter(|k| k.contains(at)).map(|k| part(*k)).collect();
        stack.sort_by_key(|p| p.rect.area());
        stack.extend(top.offered.then(|| Pick { name: top.name.clone(), rect: top.rect }));
        stack
    }

    /// The nearest box to one side of `from`. Being off to the side counts
    /// double, and too far off does not count at all.
    pub fn next(&self, from: Rect, way: Way) -> Option<Pick> {
        // Twice the centre, so that it stays whole.
        let centre = |b: Rect| (2 * b.x + b.w, 2 * b.y + b.h);
        let (cx, cy) = centre(from);
        let picks = self.targets.iter().flat_map(|t| {
            let own = t.offered.then(|| Pick { name: t.name.clone(), rect: t.rect });
            own.into_iter().chain(t.kids.iter().map(|k| part(*k)))
        });
        picks
            .filter(|p| p.rect != from)
            .filter_map(|p| {
                let (x, y) = centre(p.rect);
                let (dx, dy) = (x - cx, y - cy);
                let (ahead, aside) = match way {
                    Way::Left => (-dx, dy.abs()),
                    Way::Right => (dx, dy.abs()),
                    Way::Up => (-dy, dx.abs()),
                    Way::Down => (dy, dx.abs()),
                };
                (ahead >= 12 && aside as f32 <= ahead as f32 * 2.4).then_some((ahead + aside * 2, p))
            })
            .min_by_key(|(distance, _)| *distance)
            .map(|(_, p)| p)
    }

    /// The picture of a box, cut out of this screen's frame.
    pub fn picture(&self, frame: &Frame, b: Rect) -> Frame {
        frame.crop(cut(b, self.size, (frame.width, frame.height)))
    }

    /// `936 × 1016`, in the pixels the picture will have.
    pub fn size_text(&self, b: Rect) -> String {
        let b = cut(b, self.size, self.pixels);
        format!("{} × {}", b.w, b.h)
    }
}

fn part(rect: Rect) -> Pick {
    Pick { name: "part".into(), rect }
}
