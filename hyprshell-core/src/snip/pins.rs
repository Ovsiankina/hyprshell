//! Pictures that float over the windows until they are closed. Only where they
//! are: the pixels are the shell's.

use super::Rect;

/// So much of a pin stays on its screen.
const STAYS: i32 = 48;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pin {
    pub id: u32,
    pub output: String,
    pub rect: Rect,
}

/// The last one lies on top.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Pins {
    list: Vec<Pin>,
    next: u32,
    /// Where the pointer is on the surface it is on.
    at: (i32, i32),
    /// The pin under the hand, and where on it the hand is.
    held: Option<(u32, (i32, i32))>,
}

impl Pins {
    /// Where it was taken from.
    pub fn add(&mut self, output: &str, rect: Rect) -> u32 {
        self.next += 1;
        self.list.push(Pin { id: self.next, output: output.into(), rect });
        self.next
    }

    pub fn has(&self, id: u32) -> bool {
        self.list.iter().any(|p| p.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn on<'a>(&'a self, output: &'a str) -> impl Iterator<Item = &'a Pin> {
        self.list.iter().filter(move |p| p.output == output)
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    pub fn grab(&mut self, id: u32) {
        let Some(i) = self.list.iter().position(|p| p.id == id) else { return };
        let pin = self.list.remove(i);
        self.held = Some((id, (self.at.0 - pin.rect.x, self.at.1 - pin.rect.y)));
        self.list.push(pin);
    }

    /// `size` is that of the screen.
    pub fn moved(&mut self, at: (i32, i32), size: (i32, i32)) {
        self.at = at;
        let Some((id, on)) = self.held else { return };
        if let Some(pin) = self.list.iter_mut().find(|p| p.id == id) {
            (pin.rect.x, pin.rect.y) = (at.0 - on.0, at.1 - on.1);
            keep_in(&mut pin.rect, size);
        }
    }

    pub fn let_go(&mut self) {
        self.held = None;
    }

    pub fn close(&mut self, id: u32) {
        self.list.retain(|p| p.id != id);
        self.held.take_if(|(held, _)| *held == id);
    }

    /// The screen is gone: its pins go to this one.
    pub fn rehome(&mut self, from: &str, to: &str, size: (i32, i32)) {
        self.held = None;
        for pin in self.list.iter_mut().filter(|p| p.output == from) {
            pin.output = to.into();
            keep_in(&mut pin.rect, size);
        }
    }
}

fn keep_in(b: &mut Rect, size: (i32, i32)) {
    // One that is smaller than that stays there whole.
    let place = |at: i32, long: i32, room: i32| {
        let stays = STAYS.min(long);
        at.clamp(stays - long, (room - stays).max(stays - long))
    };
    (b.x, b.y) = (place(b.x, b.w, size.0), place(b.y, b.h, size.1));
}
