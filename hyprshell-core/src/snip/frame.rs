//! The frozen screen as pixels, and cutting a box out of it.

use super::Rect;

/// One output, 8 bits each of red, green and blue, rows from the top.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// The pixels a box covers, for a screen of `size` logical pixels whose frame
/// has `pixels`. Each edge is rounded by itself, as Hyprland does when it
/// draws a window (`CBox::round`), so the cut is what the window was drawn on.
pub fn cut(b: Rect, size: (i32, i32), pixels: (u32, u32)) -> Rect {
    let edge = |v: i32, size: i32, pixels: u32| {
        (v as f64 * pixels as f64 / size.max(1) as f64).round().clamp(0.0, pixels as f64) as i32
    };
    let (x, y) = (edge(b.x, size.0, pixels.0), edge(b.y, size.1, pixels.1));
    Rect { x, y, w: edge(b.right(), size.0, pixels.0) - x, h: edge(b.bottom(), size.1, pixels.1) - y }
}

impl Frame {
    /// A binary PPM (`P6`) as grim writes it. `None` when it is anything else
    /// or cut short.
    pub fn ppm(bytes: &[u8]) -> Option<Frame> {
        // shortcut: no `#` comments in the header, grim writes none.
        let mut parts = bytes.splitn(4, |b| b.is_ascii_whitespace());
        let magic = parts.next()?;
        let mut number = || std::str::from_utf8(parts.next()?).ok()?.parse::<u32>().ok();
        let (width, height) = (number()?, number()?);
        let body = parts.next()?.strip_prefix(b"255\n")?;
        let len = (width as usize).checked_mul(height as usize)?.checked_mul(3)?;
        (magic == b"P6" && len > 0 && body.len() == len).then(|| Frame { width, height, rgb: body.to_vec() })
    }

    /// The part inside `b`, which counts in this frame's pixels.
    pub fn crop(&self, b: Rect) -> Frame {
        let all = Rect { x: 0, y: 0, w: self.width as i32, h: self.height as i32 };
        let b = b.intersect(all).unwrap_or_default();
        let mut rgb = Vec::with_capacity(b.area() as usize * 3);
        for y in b.y..b.bottom() {
            let row = (y as usize * self.width as usize + b.x as usize) * 3;
            rgb.extend_from_slice(&self.rgb[row..row + b.w as usize * 3]);
        }
        Frame { width: b.w as u32, height: b.h as u32, rgb }
    }

    /// The largest part of the middle that has the shape of `w` by `h`.
    pub fn middle(&self, w: u32, h: u32) -> Rect {
        let scale = (self.width as f64 / w as f64).min(self.height as f64 / h as f64);
        let part = |of: u32, whole: u32| ((of as f64 * scale).round() as u32).clamp(1, whole.max(1)) as i32;
        let (w, h) = (part(w, self.width), part(h, self.height));
        Rect { x: (self.width as i32 - w) / 2, y: (self.height as i32 - h) / 2, w, h }
    }

    /// Shrunk until no side is longer than `side`.
    pub fn at_most(self, side: u32) -> Frame {
        let long = self.width.max(self.height);
        if long <= side {
            return self;
        }
        let part = |of: u32| (of as u64 * side as u64 / long as u64).max(1) as u32;
        let (width, height) = (part(self.width), part(self.height));
        let Some(all) = image::RgbImage::from_raw(self.width, self.height, self.rgb) else { return Frame::default() };
        let rgb = image::imageops::resize(&all, width, height, image::imageops::FilterType::Lanczos3).into_raw();
        Frame { width, height, rgb }
    }

    /// The bytes of a JPEG file, good enough to read small text in.
    pub fn jpeg(&self) -> Result<Vec<u8>, image::ImageError> {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode(&self.rgb, self.width, self.height, image::ExtendedColorType::Rgb8)?;
        Ok(out)
    }

    /// The same pixels, opaque, for a texture.
    pub fn rgba(&self) -> Vec<u8> {
        self.rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
    }

    /// The bytes of a PNG file. Blocking work: tens of ms for a whole screen.
    pub fn png(&self) -> Result<Vec<u8>, png::EncodingError> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header()?.write_image_data(&self.rgb)?;
        Ok(out)
    }
}
