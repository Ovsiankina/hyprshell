//! The player in the wallpaper: a case, the cover of what is playing cut round
//! and turning in it, and an arm. Where it is and how it moves is
//! `hyprshell_core::cd`.

use crate::quads::{Quads, Shape};
use crate::wall;
use hyprshell_core::Rgba;
use hyprshell_core::cd::{COVER, Cd, CdView, Disc, Exit, Place, draw};
use hyprshell_core::sound::{self, Block, CELLS, GREEN, Ink, SILENT, YELLOW};
use hyprshell_core::theme::{NIGHT, Palette};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Renderer as _, renderer};
use iced::widget::{Space, container, image, mouse_area, pin, stack, svg};
use iced::{Color, ContentFit, Element, Length, Point, Radians, Rectangle, Renderer, Size, Subscription, Task, Theme, Vector, mouse};
use std::f32::consts::TAU;
use std::time::Duration;

/// A cover that is ready to be shown.
pub type Cut = (Disc, image::Handle);

/// How clear the arm is under the pointer (David).
const PEEK: f32 = 0.7;

/// What became of a disc: `None` for one without a cover.
pub type Made = Result<Option<image::Handle>, String>;

pub fn make(disc: Disc, wait: Duration) -> Task<(Disc, Made)> {
    Task::future(tokio::time::sleep(wait)).then(move |()| {
        let disc = disc.clone();
        crate::blocking(move || (disc.file.is_some().then(|| cut(&disc)).transpose(), disc)).map(|(made, disc)| (disc, made))
    })
}

/// Keeps this one, and of the others the one the arm still takes out.
pub fn keep(cuts: &mut Vec<Cut>, disc: Disc, made: Made, cd: &Cd) {
    cuts.retain(|(of, _)| cd.holds(of) && *of != disc);
    if let Ok(Some(picture)) = made {
        cuts.push((disc, picture));
    }
}

/// The picture in this file as a round one, its middle where that of the file
/// is. The bytes say what kind it is, as in `music::picture`.
pub fn cut(disc: &Disc) -> Result<image::Handle, String> {
    let bytes = std::fs::read(disc.file.as_deref().ok_or("no file")?).map_err(|e| e.to_string())?;
    let reader = ::image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut picture = reader.decode().map_err(|e| e.to_string())?.resize_to_fill(disc.size, disc.size, ::image::imageops::FilterType::Triangle).into_rgba8();
    round(&mut picture);
    Ok(image::Handle::from_rgba(picture.width(), picture.height(), picture.into_raw()))
}

/// Clears what is outside of the circle, with a soft edge. It is a pixel
/// smaller than the picture, so that no edge is cut when it turns.
fn round(picture: &mut ::image::RgbaImage) {
    let r = picture.width() as f32 / 2.0;
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let far = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r);
        pixel[3] = (f32::from(pixel[3]) * (r - 1.0 - far + 0.5).clamp(0.0, 1.0)).round() as u8;
    }
}

/// The output is listened to for as long as this is there. It has no messages:
/// each frame of the paint reads what was heard.
pub fn sound<Message: Send + 'static>(fps: u32) -> Subscription<Message> {
    Subscription::run_with(fps, |fps| {
        let fps = *fps;
        iced::stream::channel(1, async move |_: iced::futures::channel::mpsc::Sender<Message>| {
            let _stop = sound::listen(fps).inspect_err(|e| tracing::warn!("no sound on the player's screen: cava: {e}"));
            std::future::pending::<()>().await
        })
    })
}

/// A bar of the screen and the gap after it.
const BAR: f32 = 5.0;
const PITCH: f32 = 7.0;
/// From the edge of the screen to its cells.
const RIM: f32 = 4.0;

/// The screen on the arm: bars of green, yellow and red cells as on a meter,
/// or a flat line when nothing is heard, and now and then a glitch. `size` is
/// that of the arm, `by` how far it is away.
fn screen(v: &CdView, p: &Palette, exit: Exit, unit: f32, size: Size, by: Vector, alpha: f32) -> Option<Quads> {
    let [x, y, w, h] = draw::screen(exit, (size.width / unit, size.height / unit))?.map(|n| (n * unit).round());
    let at = Point::new(x, y) + by;
    let (long, high) = if exit == Exit::Right { (w, h) } else { (h, w) };
    let light = v.glitch.map_or(1.0, |g| g.light);
    let ink = |c: Rgba, a: f32| Color::from_rgba(c.r, c.g, c.b, c.a * a * alpha);
    // `along` the arm from the bass, `up` from the foot of the bars. To the
    // floor the screen is turned as the arm is: the bass is at the bottom.
    let part = |along: f32, up: f32, l: f32, t: f32| match exit {
        Exit::Right => Rectangle { x: at.x + along, y: at.y + high - up - t, width: l, height: t },
        Exit::Floor => Rectangle { x: at.x + high - up - t, y: at.y + long - along - l, width: t, height: l },
    };
    // The well is dark by day too, so its colors are those of the night.
    let zones = NIGHT.vitals;
    let zone = |cell: usize| zones[usize::from(cell >= GREEN) + usize::from(cell >= YELLOW)];
    let mut shapes: Vec<Shape> = vec![
        (part(0.0, 0.0, long, high), 3.0, ink(p.on_well, 0.45)),
        (part(1.0, 1.0, long - 2.0, high - 2.0), 2.0, ink(p.well, 1.0)),
    ];
    let (inner, tall) = (long - 2.0 * RIM, high - 2.0 * RIM);
    let bars = ((inner + PITCH - BAR) / PITCH) as usize;
    let edge = (long - (bars as f32 * PITCH - (PITCH - BAR))) / 2.0;
    let step = tall / CELLS as f32;
    let lit = sound::cells(&v.levels, bars);
    let silent = v.levels == SILENT;
    let blocks = v.glitch.map_or_else(Vec::new, |g| g.blocks.to_vec());
    // The last block that lies over this bar.
    let over = |i: usize, has: &dyn Fn(&Block) -> bool| {
        blocks.iter().rev().find(|b| {
            let from = (b.at * bars as f32) as usize;
            (from..from + b.bars).contains(&i) && has(b)
        })
    };
    for i in 0..bars {
        let along = edge + i as f32 * PITCH;
        for cell in 0..CELLS {
            let up = RIM + cell as f32 * step;
            let block = over(i, &|b| (b.cell..b.cell + b.cells).contains(&cell));
            let from = i.checked_add_signed(block.map_or(0, |b| b.slip)).unwrap_or(0).min(bars - 1);
            let color = match block.map_or(Ink::Own, |b| b.ink) {
                Ink::Red => p.glitch_red,
                Ink::Cyan => p.glitch_cyan,
                Ink::Own if cell < lit[from] => zone(cell),
                Ink::Own => {
                    shapes.push((part(along, up, BAR, step - 1.0), 0.0, ink(p.on_well, 0.07)));
                    continue;
                }
            };
            shapes.push((part(along - 1.0, up - 0.5, BAR + 2.0, step), 1.0, ink(color, 0.25 * light)));
            shapes.push((part(along, up, BAR, step - 1.0), 0.0, ink(color, light)));
        }
        if silent {
            // A block takes its piece of the line with it, by whole cells.
            let by = over(i, &|_| true).map_or(0.0, |b| b.slip.signum() as f32 * b.cells.min(2) as f32 * step);
            let (from, to) = (if i == 0 { RIM } else { along }, if i + 1 == bars { long - RIM } else { along + PITCH });
            let middle = high / 2.0 + by;
            shapes.push((part(from, middle - 2.5, to - from, 5.0), 0.0, ink(zones[0], 0.2 * light)));
            shapes.push((part(from, middle - 0.75, to - from, 1.5), 0.0, ink(zones[0], light)));
        }
    }
    Some(Quads { size, shapes })
}

/// `open` is how far the paint has made room: the case is there from the half
/// of it on.
pub fn view<'a, Message: Clone + 'a>(v: &CdView, place: Place, open: f32, cuts: &[Cut], p: &Palette, (w, h): (f32, f32), on_peek: impl Fn(bool) -> Message) -> Element<'a, Message> {
    let alpha = (open * 2.0 - 1.0).clamp(0.0, 1.0);
    let (side, unit) = (place.side, place.side / 100.0);
    let [x, y] = place.at;
    let still = |layers: Vec<draw::Layer>, w: f32, h: f32, alpha: f32| {
        let layer = |(color, picture): draw::Layer| {
            let color = Color::from_rgb(color.r, color.g, color.b);
            svg(svg::Handle::from_memory(picture.into_bytes())).width(w).height(h).opacity(alpha).style(move |_: &iced::Theme, _| svg::Style { color: Some(color) }).into()
        };
        stack(layers.into_iter().map(layer))
    };
    let across = side * COVER;
    let cover = cuts.iter().find(|(of, _)| v.disc.as_ref() == Some(of)).map(|(_, picture)| {
        let turning = image(picture.clone()).width(across).height(across).content_fit(ContentFit::Fill).rotation(Radians(v.turn * TAU)).opacity(alpha);
        pin(turning).x((side - across) / 2.0).y((side - across) / 2.0)
    });
    let (wide, tall) = match place.exit {
        Exit::Right => (w - x, side * 1.03),
        Exit::Floor => (side * 1.03, h - y),
    };
    let arm = (v.arm < 1.0).then(|| pin(still(draw::arm(p, unit, place.exit, (wide / unit, tall / unit), v.arm).into(), wide, tall, alpha * (1.0 - PEEK * v.peek))).x(x).y(y));
    let away = match place.exit {
        Exit::Right => Vector::new(v.arm * wide, 0.0),
        Exit::Floor => Vector::new(0.0, v.arm * tall),
    };
    // It begins with a quad, so it is a layer of its own over the arm.
    let screen = (v.arm < 1.0).then(|| screen(v, p, place.exit, unit, Size::new(wide, tall), away, alpha * (1.0 - PEEK * v.peek))).flatten().map(|s| pin(s).x(x).y(y));
    // Under the pointer nothing of the disc's middle hides the cover: what is
    // seen there is the arm, as clear as the rest of it.
    let [shade, hole @ ..] = draw::hub(p, unit);
    let disc = stack![
        still(draw::disc(p, unit).into(), side, side, alpha),
        cover,
        // iced joins layers of pictures and then draws every SVG under the
        // cover. A layer that begins with a quad is not joined to the last one.
        wall::slab(Rgba { a: 0.0, ..p.plate }, 1.0, 1.0),
        still(vec![shade], side, side, alpha),
        still(hole.into(), side, side, alpha * (1.0 - v.peek)),
    ];
    let by = if v.carried { away } else { Vector::ZERO };
    let all = stack![
        Space::new().width(Length::Fill).height(Length::Fill),
        pin(still(draw::case(p, unit).into(), side, side, alpha)).x(x).y(y),
        pin(Carried { what: disc.into(), by }).x(x).y(y),
        arm,
        screen,
        pin(mouse_area(Space::new().width(side).height(side)).on_enter(on_peek(true)).on_exit(on_peek(false))).x(x).y(y),
    ];
    container(all).width(w).height(h).clip(true).into()
}

/// Something drawn so far from its place, also over the edge, where a pinned
/// widget would be made smaller.
struct Carried<'a, Message> {
    what: Element<'a, Message>,
    by: Vector,
}

impl<Message> Widget<Message, Theme, Renderer> for Carried<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.what)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.what));
    }

    fn size(&self) -> Size<Length> {
        self.what.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.what.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle) {
        renderer.with_translation(self.by, |r| self.what.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, &layout.bounds()));
    }
}

impl<'a, Message: 'a> From<Carried<'a, Message>> for Element<'a, Message> {
    fn from(carried: Carried<'a, Message>) -> Self {
        Element::new(carried)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_of_any_shape_is_cut_round_from_its_middle() {
        let dir = std::env::temp_dir().join(format!("hyprshell-disc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cover");
        let wide = ::image::RgbaImage::from_fn(300, 100, |x, _| ::image::Rgba(if (100..200).contains(&x) { [200, 0, 0, 255] } else { [0, 0, 200, 255] }));
        wide.save_with_format(&file, ::image::ImageFormat::Png).unwrap();
        let image::Handle::Rgba { width, height, pixels, .. } = cut(&Disc { file: Some(file.clone()), title: None, size: 60 }).unwrap() else { panic!("not pixels") };
        let at = |x: usize, y: usize| &pixels[(y * 60 + x) * 4..][..4];
        assert_eq!((width, height, at(30, 30), at(5, 30)), (60, 60, &[200, 0, 0, 255][..], &[200, 0, 0, 255][..]));
        assert_eq!((at(0, 0)[3], at(59, 0)[3], at(0, 59)[3], at(4, 4)[3]), (0, 0, 0, 0));
        std::fs::write(&file, "no picture").unwrap();
        assert!(cut(&Disc { file: Some(file), title: None, size: 60 }).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
