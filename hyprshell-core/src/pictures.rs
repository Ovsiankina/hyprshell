//! Image files as wallpaper: what is in a folder, decoding one for an output,
//! and small pictures of them for the menu. Everything here blocks: call it off
//! the loop. A file is only read, and nothing is written but the folder itself.

use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage, imageops};
use resvg::{tiny_skia, usvg};
use std::io::Read;
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

/// Quickshell's list.
const ENDINGS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "avif", "bmp", "svg"];

fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// The file's ending, or what its first bytes say when it has none: a file from
/// the web. Only for the two that the `image` crate does not know.
fn format(path: &Path) -> String {
    let ending = ending(path);
    if !ending.is_empty() {
        return ending;
    }
    let mut start = Vec::new();
    let _ = std::fs::File::open(path).and_then(|file| file.take(256).read_to_end(&mut start));
    let text = start.trim_ascii_start();
    match () {
        _ if start.get(4..12).is_some_and(|b| b == b"ftypavif" || b == b"ftypavis") => "avif".into(),
        _ if text.starts_with(b"<svg") || text.starts_with(b"<?xml") => "svg".into(),
        _ => String::new(),
    }
}

/// Make the folder when it is not there. A dry run makes none in the user's home.
pub fn make(dir: &Path) -> Result<(), String> {
    if dir.is_dir() {
        return Ok(());
    }
    if crate::control::dry_run() && std::env::home_dir().is_some_and(|home| dir.starts_with(home)) {
        return Err("a dry run makes no folder in the user's home".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())
}

/// The pictures in `dir`, the newest first. Hidden ones are left out, and names
/// that are no text: the config cannot hold them.
pub fn list(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| {
            let path = e.ok()?.path();
            path.file_name()?.to_str().filter(|n| !n.starts_with('.') && ENDINGS.contains(&ending(&path).as_str()))?;
            // Follows a link to where it leads.
            let meta = std::fs::metadata(&path).ok().filter(|meta| meta.is_file())?;
            Some((meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), path))
        })
        .collect();
    found.sort_by(|a, b| (b.0, &a.1).cmp(&(a.0, &b.1)));
    Ok(found.into_iter().map(|(_, path)| path).collect())
}

/// One of the pictures in `dir` that can be read, and not `current` when there
/// is another.
pub fn random(dir: &Path, current: &Path) -> Result<PathBuf, String> {
    let mut all = list(dir)?;
    if all.len() > 1 {
        all.retain(|p| p != current);
    }
    while !all.is_empty() {
        // A new `RandomState` has new keys: chance enough for a wallpaper.
        let one = all.swap_remove(RandomState::new().hash_one(0) as usize % all.len());
        match decode(&one, (1, 1)) {
            Ok(_) => return Ok(one),
            Err(e) => tracing::warn!("wallpaper: {}: {e}", one.display()),
        }
    }
    Err("there is no picture in it".into())
}

/// The pixels of an image file, as it is to be looked at. An SVG has none of
/// its own and is drawn large enough to cover `least`.
pub fn decode(path: &Path, least: (u32, u32)) -> Result<RgbaImage, String> {
    match format(path).as_str() {
        "svg" => svg(&std::fs::read(path).map_err(|e| e.to_string())?, least),
        "avif" => avif(path),
        _ => {
            let file = ImageReader::open(path).map_err(|e| e.to_string())?;
            read(file.with_guessed_format().map_err(|e| e.to_string())?)
        }
    }
}

fn read<R: std::io::BufRead + std::io::Seek>(file: ImageReader<R>) -> Result<RgbaImage, String> {
    let mut decoder = file.into_decoder().map_err(|e| e.to_string())?;
    // A photo says how the camera was held.
    let turned = decoder.orientation().map_err(|e| e.to_string())?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    picture.apply_orientation(turned);
    Ok(picture.into_rgba8())
}

/// Through ImageMagick: a decoder of our own would be a C library. It gets the
/// file on stdin, because it reads patterns and other things into a name.
/// It only reads, so it also runs in a dry run.
fn avif(path: &Path) -> Result<RgbaImage, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let magick = Command::new("magick").args(["avif:-", "bmp:-"]).stdin(file).stderr(Stdio::null()).output();
    let out = magick.map_err(|_| "an avif needs magick, which is not installed".to_string())?;
    if !out.status.success() {
        return Err("magick cannot read it".into());
    }
    read(ImageReader::with_format(std::io::Cursor::new(out.stdout), image::ImageFormat::Bmp))
}

/// As much as an image file may have.
const PIXELS: f32 = 1.2e8;

// shortcut: text in it is not drawn, as in the marks: `resvg` would need the
// system's fonts.
fn svg(bytes: &[u8], least: (u32, u32)) -> Result<RgbaImage, String> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = (least.0 as f32 / size.width()).max(least.1 as f32 / size.height());
    let (w, h) = ((size.width() * scale).ceil(), (size.height() * scale).ceil());
    let map = Some((w, h)).filter(|_| w * h <= PIXELS).and_then(|_| tiny_skia::Pixmap::new(w as u32, h as u32));
    let mut map = map.ok_or("it is too long and thin")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
    let straight = map.pixels().iter().map(|p| p.demultiply()).flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect();
    RgbaImage::from_raw(map.width(), map.height(), straight).ok_or_else(|| "it has no size".into())
}

/// The largest part of the middle that has the shape of an output, in exactly
/// its pixels. The colors are multiplied by their alpha, as a surface wants.
pub fn cover(picture: &RgbaImage, (w, h): (u32, u32)) -> RgbaImage {
    let part = crate::snip::Frame { width: picture.width(), height: picture.height(), rgb: Vec::new() }.middle(w, h);
    let mut part = imageops::crop_imm(picture, part.x as u32, part.y as u32, part.w as u32, part.h as u32).to_image();
    for p in part.pixels_mut().filter(|p| p[3] < 255) {
        let alpha = p[3] as u16;
        for c in &mut p.0[..3] {
            *c = ((*c as u16 * alpha + 127) / 255) as u8;
        }
    }
    if part.dimensions() == (w, h) { part } else { imageops::resize(&part, w, h, imageops::FilterType::Lanczos3) }
}

/// A side of the small cover in the bar, one pixel for each of the screen's.
pub const ART: u32 = 24;
/// The shades of each color in it. With 4 it is all noise, with 8 none is seen.
const SHADES: f32 = 6.0;

/// A record's cover as the bar has it: few pixels in few shades, and an ordered
/// dither (Bayer, 4 x 4) between them.
pub fn art(path: &Path) -> Result<RgbaImage, String> {
    let mut art = cover(&decode(path, (ART, ART))?, (ART, ART));
    for (x, y, p) in art.enumerate_pixels_mut() {
        let across = x ^ y;
        let step = ((across & 1) << 3) | ((y & 1) << 2) | (across & 2) | ((y & 2) >> 1);
        let push = (step as f32 + 0.5) / 16.0;
        for c in &mut p.0[..3] {
            *c = ((*c as f32 / 255.0 * (SHADES - 1.0) + push).floor() / (SHADES - 1.0) * 255.0) as u8;
        }
    }
    Ok(art)
}

/// The picture as it covers this size, and its own size; a drawing has none.
/// Made once for each state of the file and kept as a PNG in the cache. Two
/// calls for one file must not overlap.
// shortcut: nothing sweeps the small pictures of files that are gone, some
// 200 kB each; do it when somebody has thousands.
pub fn small(path: &Path, size: (u32, u32), cache: Option<&Path>) -> Result<(RgbaImage, Option<(u32, u32)>), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let mut hash = DefaultHasher::new();
    (path, meta.len(), meta.modified().ok(), size).hash(&mut hash);
    let name = format!("{:016x}-", hash.finish());
    let folder = cache.map(|cache| cache.join("thumbnails"));
    // Its own size is in the name.
    let known = folder.iter().flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten()).find_map(|e| {
        let file = e.ok()?.path();
        let own = file.file_name()?.to_str()?.strip_prefix(&name)?.strip_suffix(".png")?.to_string();
        Some((decode(&file, size).ok().filter(|p| p.dimensions() == size)?, own.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))))
    });
    if let Some(known) = known {
        return Ok(known);
    }
    let picture = decode(path, size)?;
    let own = Some(picture.dimensions()).filter(|_| ending(path) != "svg");
    let small = cover(&picture, size);
    if let Some(folder) = folder {
        let own = own.map_or_else(|| "drawing".into(), |(w, h)| format!("{w}x{h}"));
        let file = folder.join(format!("{name}{own}.png"));
        // Under another name until it is whole.
        let part = file.with_extension(std::process::id().to_string());
        let kept = std::fs::create_dir_all(&folder).map_err(|e| e.to_string());
        let kept = kept.and_then(|()| small.save_with_format(&part, image::ImageFormat::Png).map_err(|e| e.to_string()));
        if let Err(e) = kept.and_then(|()| std::fs::rename(&part, &file).map_err(|e| e.to_string())) {
            tracing::warn!("a small picture is not kept: {}: {e}", folder.display());
        }
    }
    Ok((small, own))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hyprshell-pictures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Red on the left, blue on the right.
    fn halves(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, _| if x < w / 2 { Rgba([200, 0, 0, 255]) } else { Rgba([0, 0, 200, 255]) })
    }

    #[test]
    fn a_file_without_a_name_for_it_is_known_by_its_bytes() {
        let dir = folder("bytes");
        let svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#f00"/></svg>"##;
        std::fs::write(dir.join("0a1b"), svg).unwrap();
        assert_eq!(decode(&dir.join("0a1b"), (40, 20)).unwrap().dimensions(), (40, 20));
        halves(4, 2).save_with_format(dir.join("0a1c"), image::ImageFormat::Png).unwrap();
        assert_eq!(decode(&dir.join("0a1c"), (1, 1)).unwrap().dimensions(), (4, 2));
        std::fs::write(dir.join("0a1d"), b"\0\0\0\x20ftypavif").unwrap();
        assert_eq!(format(&dir.join("0a1d")), "avif");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_that_is_not_there_is_made_with_all_above_it() {
        let dir = folder("make");
        let deep = dir.join("Pictures/Wallpapers");
        assert_eq!((make(&deep), list(&deep)), (Ok(()), Ok(Vec::new())));
        std::fs::write(deep.join("a.png"), "").unwrap();
        assert_eq!((make(&deep), list(&deep).map(|all| all.len())), (Ok(()), Ok(1)), "one that is there stays as it is");
        assert!(make(&deep.join("a.png/b")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_lists_its_pictures_the_newest_first() {
        let dir = folder("list");
        for (name, age) in [("old.PNG", 30), ("new.jpg", 10), ("mid.webp", 20), (".hidden.png", 1), ("notes.txt", 1), ("film.mp4", 1)] {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_modified(SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
        }
        std::fs::create_dir(dir.join("sea.png")).unwrap();
        assert_eq!(list(&dir).unwrap(), ["new.jpg", "mid.webp", "old.PNG"].map(|name| dir.join(name)));
        assert!(list(&dir.join("none")).is_err());

        let current = dir.join("new.jpg");
        assert!(random(&dir, &current).is_err(), "none of them is one");
        halves(4, 4).save(dir.join("mid.webp")).unwrap();
        halves(4, 4).save(dir.join("old.PNG")).unwrap();
        std::fs::write(dir.join("broken.png"), "no").unwrap();
        for _ in 0..20 {
            let one = random(&dir, &current).unwrap();
            assert!([dir.join("mid.webp"), dir.join("old.PNG")].contains(&one));
        }
        for gone in ["mid.webp", "broken.png", "new.jpg"] {
            std::fs::remove_file(dir.join(gone)).unwrap();
        }
        assert_eq!(random(&dir, &dir.join("old.PNG")), Ok(dir.join("old.PNG")), "the only one stays");
        assert!(random(&dir.join("sea.png"), Path::new("")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_cover_in_the_bar_has_few_shades_and_keeps_its_lightness() {
        let dir = folder("art");
        let of = |shade: u8| {
            let file = dir.join("cover");
            RgbaImage::from_pixel(100, 60, Rgba([shade, shade, shade, 255])).save_with_format(&file, image::ImageFormat::Png).unwrap();
            art(&file).unwrap()
        };
        let grey = of(120);
        assert_eq!(grey.dimensions(), (ART, ART));
        let shades: std::collections::BTreeSet<u8> = grey.pixels().map(|p| p[0]).collect();
        assert_eq!(Vec::from_iter(shades), [102, 153]);
        let mean = grey.pixels().map(|p| p[0] as f32).sum::<f32>() / (ART * ART) as f32;
        assert!((mean - 120.0).abs() < 3.0, "{mean}");
        assert!(of(0).pixels().all(|p| p[0] == 0) && of(255).pixels().all(|p| p[0] == 255), "no dots on black or white");
        assert!(art(&dir.join("gone")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_picture_covers_an_output_from_its_middle() {
        let picture = halves(400, 100);
        let c = cover(&picture, (100, 100));
        assert_eq!(c.dimensions(), (100, 100));
        assert_eq!((c.get_pixel(20, 50).0, c.get_pixel(80, 50).0), ([200, 0, 0, 255], [0, 0, 200, 255]));
        // The output's own size goes through as it is.
        assert_eq!(cover(&picture, (400, 100)), picture);
        assert_eq!(cover(&picture, (800, 800)).dimensions(), (800, 800));
        assert_eq!(cover(&halves(1, 1), (30, 20)).dimensions(), (30, 20));
        let glass = RgbaImage::from_pixel(4, 4, Rgba([200, 100, 0, 128]));
        assert_eq!(cover(&glass, (4, 4)).get_pixel(0, 0).0, [100, 50, 0, 128]);
    }

    #[test]
    fn the_kinds_of_file_are_read_by_what_is_in_them() {
        let dir = folder("kinds");
        let picture = DynamicImage::ImageRgba8(halves(40, 20)).into_rgb8();
        for name in ["a.png", "a.jpg", "a.bmp", "a.webp"] {
            picture.save(dir.join(name)).unwrap();
            let read = decode(&dir.join(name), (1, 1)).unwrap();
            assert_eq!(read.dimensions(), (40, 20), "{name}");
            assert!(read.get_pixel(5, 10)[0] > 180 && read.get_pixel(35, 10)[2] > 180, "{name}");
        }
        // A name that lies.
        std::fs::rename(dir.join("a.bmp"), dir.join("b.jpg")).unwrap();
        assert_eq!(decode(&dir.join("b.jpg"), (1, 1)).unwrap().dimensions(), (40, 20));
        std::fs::write(dir.join("c.png"), "no picture").unwrap();
        assert!(decode(&dir.join("c.png"), (1, 1)).is_err());
        let half = std::fs::read(dir.join("a.png")).unwrap();
        std::fs::write(dir.join("d.png"), &half[..half.len() / 2]).unwrap();
        assert!(decode(&dir.join("d.png"), (1, 1)).is_err(), "cut short");
        assert!(decode(&dir, (1, 1)).is_err() && decode(&dir.join("none.svg"), (1, 1)).is_err());

        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="10" height="10" fill="#ff0000"/></svg>"##;
        std::fs::write(dir.join("a.svg"), svg).unwrap();
        let drawn = decode(&dir.join("a.svg"), (300, 300)).unwrap();
        assert_eq!(drawn.dimensions(), (600, 300));
        assert_eq!((drawn.get_pixel(100, 100).0, drawn.get_pixel(500, 100)[3]), ([255, 0, 0, 255], 0));
        std::fs::write(dir.join("b.svg"), svg.replace("0 0 20 10", "0 0 900000 1")).unwrap();
        assert!(decode(&dir.join("b.svg"), (300, 300)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_photo_stands_as_it_was_taken() {
        let dir = folder("exif");
        let path = dir.join("a.jpg");
        DynamicImage::ImageRgba8(halves(40, 20)).into_rgb8().save(&path).unwrap();
        // An Exif block that says: turn it by 90 degrees (6).
        let plain = std::fs::read(&path).unwrap();
        let tiff = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut turned = plain[..2].to_vec();
        turned.extend([0xff, 0xe1, 0, tiff.len() as u8 + 2]);
        turned.extend(tiff);
        turned.extend(&plain[2..]);
        std::fs::write(&path, turned).unwrap();
        let read = decode(&path, (1, 1)).unwrap();
        assert_eq!(read.dimensions(), (20, 40));
        assert!(read.get_pixel(10, 5)[0] > 180, "what was left is above");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_small_picture_is_made_once_and_again_when_the_file_changes() {
        let dir = folder("small");
        let path = dir.join("a.png");
        halves(400, 100).save(&path).unwrap();
        let (one, own) = small(&path, (64, 36), Some(&dir)).unwrap();
        assert_eq!((one.dimensions(), own), ((64, 36), Some((400, 100))));
        // What is in the cache is taken, unless it is broken.
        let kept = || std::fs::read_dir(dir.join("thumbnails")).unwrap().map(|e| e.unwrap().path()).collect::<Vec<_>>();
        let file = kept().pop().unwrap();
        halves(64, 36).save_with_format(&file, image::ImageFormat::Png).unwrap();
        assert_eq!(small(&path, (64, 36), Some(&dir)), Ok((halves(64, 36), Some((400, 100)))));
        std::fs::write(&file, "no").unwrap();
        assert_eq!(small(&path, (64, 36), Some(&dir)), Ok((one, own)));
        halves(40, 10).save(&path).unwrap();
        assert_eq!(small(&path, (64, 36), Some(&dir)).unwrap().1, Some((40, 10)));
        assert_eq!(kept().len(), 2, "and nothing half done");
        assert_eq!(small(&path, (8, 8), None).unwrap().0.dimensions(), (8, 8));
        assert!(small(&dir.join("none.png"), (8, 8), Some(&dir)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
