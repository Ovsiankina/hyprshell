//! Image files as wallpaper: what is in a folder, decoding one for an output,
//! and small pictures of them for a picker. Everything here blocks: call it off
//! the loop. A file is only read.

use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage, imageops};
use resvg::{tiny_skia, usvg};
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

/// Quickshell's list.
const ENDINGS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "avif", "bmp", "svg"];

/// Something in a folder that a picker shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub path: PathBuf,
    /// As it is written on disk.
    pub name: String,
    pub folder: bool,
}

fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// The folders in `dir` and then its pictures, the newest first. Hidden ones
/// are left out, and names that are no text: the config cannot hold them.
pub fn list(dir: &Path) -> Result<Vec<Entry>, String> {
    let mut found: Vec<(bool, SystemTime, Entry)> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| {
            let path = e.ok()?.path();
            let name = path.file_name()?.to_str().filter(|n| !n.starts_with('.'))?.to_string();
            // Follows a link to where it leads.
            let meta = std::fs::metadata(&path).ok()?;
            let picture = meta.is_file() && ENDINGS.contains(&ending(&path).as_str());
            (meta.is_dir() || picture).then(|| (picture, meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), Entry { path, name, folder: !picture }))
        })
        .collect();
    found.sort_by(|a, b| (a.0, b.1, &a.2.name).cmp(&(b.0, a.1, &b.2.name)));
    Ok(found.into_iter().map(|(.., entry)| entry).collect())
}

/// One of the pictures in `dir` that can be read, and not `current` when there
/// is another.
pub fn random(dir: &Path, current: &Path) -> Result<PathBuf, String> {
    let mut all: Vec<PathBuf> = list(dir)?.into_iter().filter(|e| !e.folder).map(|e| e.path).collect();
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
    match ending(path).as_str() {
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

/// A PNG of the picture that is at most `side` wide and high, made once for
/// each state of the file. Two calls for one file must not overlap.
// shortcut: nothing sweeps the small pictures of files that are gone, some
// 100 kB each; do it when somebody has thousands.
pub fn thumbnail(path: &Path, side: u32, cache: &Path) -> Result<PathBuf, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let mut hash = DefaultHasher::new();
    (path, meta.len(), meta.modified().ok(), side).hash(&mut hash);
    let small = cache.join("thumbnails").join(format!("{:016x}.png", hash.finish()));
    if small.exists() {
        return Ok(small);
    }
    let picture = decode(path, (side, side))?;
    let scale = (side as f32 / picture.width().max(picture.height()) as f32).min(1.0);
    let to = |n: u32| ((n as f32 * scale).round() as u32).max(1);
    let picture = imageops::thumbnail(&picture, to(picture.width()), to(picture.height()));
    // Under another name until it is whole.
    let part = small.with_extension(std::process::id().to_string());
    std::fs::create_dir_all(cache.join("thumbnails")).map_err(|e| e.to_string())?;
    picture.save_with_format(&part, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    std::fs::rename(&part, &small).map_err(|e| e.to_string())?;
    Ok(small)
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
    fn a_folder_lists_its_folders_and_then_its_pictures_the_newest_first() {
        let dir = folder("list");
        for (name, age) in [("old.PNG", 30), ("new.jpg", 10), ("mid.webp", 20), (".hidden.png", 1), ("notes.txt", 1), ("film.mp4", 1)] {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_modified(SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
        }
        std::fs::create_dir(dir.join("sea.png")).unwrap();
        let names: Vec<_> = list(&dir).unwrap().into_iter().map(|e| (e.name, e.folder)).collect();
        assert_eq!(names, [("sea.png".into(), true), ("new.jpg".into(), false), ("mid.webp".into(), false), ("old.PNG".into(), false)]);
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
        let small = thumbnail(&path, 64, &dir).unwrap();
        assert_eq!(decode(&small, (1, 1)).unwrap().dimensions(), (64, 16));
        std::fs::write(&small, "kept").unwrap();
        assert_eq!(thumbnail(&path, 64, &dir), Ok(small.clone()));
        assert_eq!(std::fs::read_to_string(&small).unwrap(), "kept");
        assert_ne!(thumbnail(&path, 32, &dir), Ok(small.clone()));
        halves(40, 10).save(&path).unwrap();
        let other = thumbnail(&path, 64, &dir).unwrap();
        assert_ne!(other, small);
        assert_eq!(decode(&other, (1, 1)).unwrap().dimensions(), (40, 10), "never made larger");
        assert_eq!(std::fs::read_dir(dir.join("thumbnails")).unwrap().count(), 3, "and nothing half done");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
