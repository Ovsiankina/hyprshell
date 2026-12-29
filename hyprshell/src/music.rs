//! What the readout above the media cell shows: the cover, the title and who
//! it is by, three controls, the program, and where the track is.

use crate::face::Face;
use crate::lettering::{chip, ink, known_width, small, words};
use crate::options;
use crate::plate::Plate;
use crate::readout::{RIM, SIDE, TOP, WIDE};
use crate::swirl::Swirl;
use crate::tray::cut;
use hyprshell_core::Rgba;
use hyprshell_core::media::{Do, MusicView, Playback};
use hyprshell_core::readout::Hand;
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::alignment::Horizontal;
use iced::widget::{Space, container, image, pin, shader, stack, svg};
use iced::{ContentFit, Element};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

pub const HEIGHT: f32 = 158.0;
const COVER: f32 = 92.0;
/// The ring that cuts a picture's corners.
const RING: f32 = 6.0;
/// Field units across the output's diagonal, for the paint without a cover.
const UNITS: f32 = 60.0;
const TEXT_X: f32 = SIDE + COVER + 16.0;
const RIGHT: f32 = WIDE - SIDE;
/// The controls: where they begin, a button's side, `pause`, the gap.
const CONTROLS: (f32, f32) = (118.0, 67.0);
const BUTTON: f32 = 30.0;
const PAUSE: f32 = 86.0;
const GAP: f32 = 4.0;
/// `pause` is smaller here than other words of its kind. Its line is 2 less
/// than the design's: the lettering sits a pixel low in iced.
const PAUSE_SIZE: (f32, f32) = (22.0, 28.0);
/// The room for the dots; less when the time has hours.
const DOTS: f32 = 236.0;
const DOTS_LONG: f32 = 210.0;

/// The two arrows, with a heavier line than other icons.
static ARROWS: LazyLock<[svg::Handle; 2]> = LazyLock::new(|| {
    [include_str!("../assets/icons/prev.svg"), include_str!("../assets/icons/next.svg")]
        .map(|file| svg::Handle::from_memory(file.replace("stroke-width=\"1.5\"", "stroke-width=\"2.4\"").into_bytes()))
});

pub fn view<'a, Message: Clone + 'a>(m: &MusicView, p: &Palette, screen: (u32, u32), on: impl Fn(Hand) -> Message + Clone + 'a) -> Element<'a, Message> {
    let v = &m.player;
    let cover: Element<'a, Message> = match (v.cover.as_deref().and_then(known_picture), m.paint) {
        // An image has round corners only: the plate's own color, as a ring
        // around it, cuts the design's ellipse out of it.
        (Some(handle), _) => {
            let ring = Plate { slot: 1, color: p.plate, radii: [[size::CORNER_SM_X + RING, size::CORNER_SM_Y + RING]; 4], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: RING };
            let side = COVER + 2.0 * RING;
            stack![
                // A stack is as large as its first layer.
                Space::new().width(side).height(side),
                pin(image(handle).width(COVER).height(COVER).content_fit(ContentFit::Cover)).x(RING).y(RING),
                shader(ring).width(side).height(side),
            ]
            .into()
        }
        (None, paint) => {
            let paint = Swirl {
                slot: 0,
                phase: paint.unwrap_or_default(),
                origin: [-(RIM + SIDE), -(RIM + TOP)],
                eye: [COVER * 0.3, COVER * 0.7],
                diagonal: (screen.0 as f32).hypot(screen.1 as f32),
                units: UNITS,
                radii: small(),
                inset: [0.0; 4],
                inks: p.swirl,
                dim: p.swirl_dim,
                half: false,
            };
            container(shader(paint).width(COVER).height(COVER)).padding(RING).into()
        }
    };
    let text = |text: Option<&String>, at: (f32, f32), color: Rgba| {
        let text = text.map(|t| cut(t, type_::TEXT, at.0, RIGHT - TEXT_X, "\u{2026}")).unwrap_or_default();
        words(text, type_::TEXT, at, ink(color))
    };

    // What the player cannot do is left out, and its place stays: as in the lock.
    let button = |face: Element<'a, Message>, slot: u32, can: bool, what: Do| -> Element<'a, Message> {
        match can {
            true => Face::new(face).hover(chip(slot, p.plate_hi)).on_press(Some(on(Hand::Do(what)))).into(),
            false => Space::new().into(),
        }
    };
    let accent = ink(p.accent);
    let arrow = |i: usize, can: bool, what: Do| {
        let glyph = svg(ARROWS[i].clone()).width(16.0).height(16.0).style(move |_, _| svg::Style { color: Some(accent) });
        button(container(glyph).center(BUTTON).into(), 2 + i as u32, can, what)
    };
    let word = if v.status == Playback::Playing { "pause" } else { "play" };
    let word = container(words(word.into(), type_::LETTERING, PAUSE_SIZE, accent)).center_x(PAUSE).height(BUTTON);
    let toggle = button(word.into(), 4, v.can_play_pause, Do::PlayPause);
    let (x, y) = CONTROLS;
    let next = x + BUTTON + PAUSE + 2.0 * GAP;

    // With another player to show, its name is the way to it.
    let name = cut(&v.name.to_lowercase(), type_::TEXT, type_::SMALL.0, RIGHT - next - BUTTON - 2.0 * GAP, "\u{2026}");
    let wide = known_width(&name, type_::TEXT, type_::SMALL.0);
    let name = Face::new(container(words(name, type_::TEXT, type_::SMALL, ink(p.ink_2))).padding([5.0, GAP]));
    let name = if m.more { name.hover(chip(5, p.plate_hi)).on_press(Some(on(Hand::Another))) } else { name };

    let time = match (&v.position, &v.length) {
        (Some(at), Some(length)) => format!("{at} / {length}"),
        (Some(at), None) => at.clone(),
        _ => String::new(),
    };
    let hours = v.length.as_ref().is_some_and(|l| l.matches(':').count() > 1);
    let (slide, step) = (on.clone(), on.clone());
    let dots = if hours { DOTS_LONG } else { DOTS };
    let line = v.part.map(|at| match v.can_seek {
        true => options::dots(p, 0, dots, at, false, move |at| slide(Hand::Slide(at)), move |by| step(Hand::Step(by))),
        false => container(crate::grain::bare(crate::grain::Grain::new(p, 0, hyprshell_core::grain::Grid::row(dots), at, false))).padding([5.0, 0.0]).into(),
    });

    stack![
        Space::new().width(WIDE).height(HEIGHT),
        pin(cover).x(SIDE - RING).y(TOP - RING),
        pin(text(v.title.as_ref(), (type_::OPTION.0, 26.0), p.ink)).x(TEXT_X).y(13.0),
        pin(text(v.artist.as_ref(), type_::SMALL, p.ink_2)).x(TEXT_X).y(39.0),
        pin(arrow(0, v.can_previous, Do::Previous)).x(x).y(y),
        pin(toggle).x(x + BUTTON + GAP).y(y),
        pin(arrow(1, v.can_next, Do::Next)).x(next).y(y),
        pin(name).x(RIGHT - wide - GAP).y(y),
        pin(container(words(time, type_::TEXT, type_::SMALL, ink(p.ink_2))).width(130.0).align_x(Horizontal::Right)).x(RIGHT - 130.0).y(118.0),
        line.map(|line| pin(line).x(SIDE).y(113.0)),
    ]
    .into()
}

/// The picture in this file. The bytes say what kind it is: a cover the shell
/// fetched has no ending, and other programs give theirs a wrong one or none.
/// `None` when it is no picture.
pub fn picture(path: &Path) -> Option<image::Handle> {
    let bytes = std::fs::read(path).ok()?;
    ::image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    Some(image::Handle::from_bytes(bytes))
}

/// [`picture`] for a view, which asks for the same one every second. A handle
/// made anew would be decoded anew.
fn known_picture(path: &Path) -> Option<image::Handle> {
    type Last = (PathBuf, Option<SystemTime>, Option<image::Handle>);
    thread_local!(static LAST: RefCell<Option<Last>> = const { RefCell::new(None) });
    let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    LAST.with_borrow_mut(|last| {
        if last.as_ref().is_none_or(|(of, at, _)| of != path || *at != changed) {
            *last = Some((path.into(), changed, picture(path)));
        }
        last.as_ref().and_then(|(.., handle)| handle.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_is_known_by_its_bytes() {
        let dir = std::env::temp_dir().join(format!("hyprshell-cover-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let shown = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            picture(&path).is_some_and(|handle| iced::advanced::graphics::image::load(&handle).is_ok())
        };
        let one = ::image::RgbImage::from_pixel(8, 8, ::image::Rgb([200, 40, 90]));
        for format in [::image::ImageFormat::Jpeg, ::image::ImageFormat::Png, ::image::ImageFormat::WebP] {
            let mut bytes = std::io::Cursor::new(Vec::new());
            one.write_to(&mut bytes, format).unwrap();
            assert!(shown("00ff", bytes.get_ref()), "{format:?} as the shell keeps a fetched one");
            assert!(shown("cover.png", bytes.get_ref()), "{format:?} with the wrong ending");
        }
        assert!(!shown("words.jpg", b"not a picture") && picture(&dir.join("gone.jpg")).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
