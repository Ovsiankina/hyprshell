//! The player in the wallpaper: a case, the cover of what is playing cut round
//! and turning in it, and an arm. Where it is and how it moves is
//! `hyprshell_core::cd`.

use crate::wall;
use hyprshell_core::Rgba;
use hyprshell_core::cd::{COVER, CdView, Disc, Exit, Place, draw};
use hyprshell_core::theme::Palette;
use iced::widget::{Space, container, image, pin, stack, svg};
use iced::{Color, ContentFit, Element, Length, Radians};
use std::f32::consts::TAU;

/// A cover that is ready to be shown.
pub type Cut = (Disc, image::Handle);

/// The picture in this file as a round one, its middle where that of the file
/// is. The bytes say what kind it is, as in `music::picture`.
pub fn cut(disc: &Disc) -> Result<image::Handle, String> {
    let bytes = std::fs::read(&disc.file).map_err(|e| e.to_string())?;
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

/// `open` is how far the paint has made room: the case is there from the half
/// of it on.
pub fn view<'a, Message: 'a>(v: &CdView, place: Place, open: f32, disc: Option<&Cut>, p: &Palette, (w, h): (f32, f32)) -> Element<'a, Message> {
    let alpha = (open * 2.0 - 1.0).clamp(0.0, 1.0);
    let (side, unit) = (place.side, place.side / 100.0);
    let [x, y] = place.at;
    let still = |layers: Vec<draw::Layer>, w: f32, h: f32| {
        let layer = |(color, picture): draw::Layer| {
            let color = Color::from_rgb(color.r, color.g, color.b);
            svg(svg::Handle::from_memory(picture.into_bytes())).width(w).height(h).opacity(alpha).style(move |_: &iced::Theme, _| svg::Style { color: Some(color) }).into()
        };
        pin(stack(layers.into_iter().map(layer))).x(x).y(y)
    };
    let across = side * COVER;
    let cover = disc.filter(|(of, _)| v.disc.as_ref() == Some(of)).map(|(_, picture)| {
        let turning = image(picture.clone()).width(across).height(across).content_fit(ContentFit::Fill).rotation(Radians(v.turn * TAU)).opacity(alpha);
        pin(turning).x(x + (side - across) / 2.0).y(y + (side - across) / 2.0)
    });
    let (wide, tall) = match place.exit {
        Exit::Right => (w - x, side * 1.03),
        Exit::Floor => (side * 1.03, h - y),
    };
    let arm = (v.arm < 1.0).then(|| still(draw::arm(p, unit, place.exit, (wide / unit, tall / unit), v.arm).into(), wide, tall));
    let all = stack![
        Space::new().width(Length::Fill).height(Length::Fill),
        still(draw::case(p, unit).into(), side, side),
        cover,
        // iced joins layers of pictures and then draws every SVG under the
        // cover. A layer that begins with a quad is not joined to the last one.
        wall::slab(Rgba { a: 0.0, ..p.plate }, 1.0, 1.0),
        still(draw::hub(p, unit).into(), side, side),
        arm,
    ];
    container(all).width(w).height(h).clip(true).into()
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
        let image::Handle::Rgba { width, height, pixels, .. } = cut(&Disc { file: file.clone(), title: None, size: 60 }).unwrap() else { panic!("not pixels") };
        let at = |x: usize, y: usize| &pixels[(y * 60 + x) * 4..][..4];
        assert_eq!((width, height, at(30, 30), at(5, 30)), (60, 60, &[200, 0, 0, 255][..], &[200, 0, 0, 255][..]));
        assert_eq!((at(0, 0)[3], at(59, 0)[3], at(0, 59)[3], at(4, 4)[3]), (0, 0, 0, 0));
        std::fs::write(&file, "no picture").unwrap();
        assert!(cut(&Disc { file, title: None, size: 60 }).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
