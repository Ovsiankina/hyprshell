//! The wallpaper picker without its surface: a folder, its pictures and their
//! small versions, a filter and what is chosen. Nothing opens it yet: it waits
//! for its design.
//!
//! # How the shell wires it
//!
//! Keep an `Option<Picker>` in the state, opened by a command of its own.
//! [`Picker::open`] and every hand on it return a [`Then`]:
//!
//! - [`Then::List`]: [`list`] on the blocking pool, its result to
//!   [`Picker::listed`]
//! - [`Then::Choose`]: `State::choose_picture`, `Order::Save`, and close
//!
//! After [`Picker::listed`] run [`thumbnails`] on a thread of its own with
//! [`Picker::pictures`] and hand each result to [`Picker::made`]; it ends when
//! its callback returns `false`: do that when the picker closes or lists
//! another folder. A widget draws [`Picker::view`].

use crate::pictures::{self, Entry};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Then {
    Nothing,
    List(PathBuf),
    Choose(PathBuf),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Listing {
    Loading,
    Here,
    Failed(String),
}

/// A place to go besides a folder in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Go {
    /// The folder around this one.
    Up,
    Back,
    Forward,
}

#[derive(Clone, Debug)]
pub struct Picker {
    folder: PathBuf,
    listing: Listing,
    entries: Vec<Entry>,
    filter: String,
    /// Counts in what the filter leaves.
    selected: usize,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// By picture; `Err` when it cannot be read.
    small: BTreeMap<PathBuf, Result<PathBuf, String>>,
}

/// What a widget draws.
#[derive(Clone, PartialEq, Debug)]
pub struct PickerView {
    pub folder: String,
    pub listing: Listing,
    pub filter: String,
    pub cells: Vec<Cell>,
    /// How many small pictures are done, and of how many.
    pub made: (usize, usize),
    pub back: bool,
    pub forward: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub name: String,
    pub what: What,
    pub selected: bool,
    /// It is the wallpaper now.
    pub current: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Folder,
    /// Its small version is still being made.
    Waiting,
    Picture(PathBuf),
    /// It cannot be read.
    Broken,
}

impl Picker {
    pub fn open(folder: PathBuf) -> (Self, Then) {
        let then = Then::List(folder.clone());
        let picker = Self {
            folder,
            listing: Listing::Loading,
            entries: Vec::new(),
            filter: String::new(),
            selected: 0,
            back: Vec::new(),
            forward: Vec::new(),
            small: BTreeMap::new(),
        };
        (picker, then)
    }

    /// What [`list`] made of the path it was `asked` for. That of another one
    /// than this comes too late.
    pub fn listed(&mut self, asked: &Path, (folder, found): (PathBuf, Result<Vec<Entry>, String>)) {
        if asked != self.folder {
            return;
        }
        self.folder = folder;
        match found {
            Ok(entries) => (self.listing, self.entries) = (Listing::Here, entries),
            Err(why) => self.listing = Listing::Failed(why),
        }
    }

    pub fn made(&mut self, picture: PathBuf, small: Result<PathBuf, String>) {
        if self.entries.iter().any(|e| e.path == picture) {
            self.small.insert(picture, small);
        }
    }

    /// The pictures of the folder, for [`thumbnails`].
    pub fn pictures(&self) -> Vec<PathBuf> {
        self.entries.iter().filter(|e| !e.folder).map(|e| e.path.clone()).collect()
    }

    /// Every word has to be in the name.
    fn shown(&self) -> impl Iterator<Item = &Entry> {
        let words: Vec<String> = self.filter.split_whitespace().map(str::to_lowercase).collect();
        self.entries.iter().filter(move |e| {
            let name = e.name.to_lowercase();
            words.iter().all(|w| name.contains(w.as_str()))
        })
    }

    pub fn filter(&mut self, text: &str) {
        self.filter = text.into();
        self.selected = 0;
    }

    /// An arrow: 1 and -1, or a row of the grid down and up. It stops at both ends.
    pub fn step(&mut self, by: isize) {
        self.point(self.selected.saturating_add_signed(by));
    }

    /// The pointer on the cell with this number.
    pub fn point(&mut self, cell: usize) {
        self.selected = cell.min(self.shown().count().saturating_sub(1));
    }

    /// Enter or a click on the selected cell.
    pub fn pick(&mut self) -> Then {
        let selected = self.shown().nth(self.selected).cloned();
        match selected {
            None => Then::Nothing,
            Some(e) if e.folder => self.visit(e.path),
            Some(e) => Then::Choose(e.path),
        }
    }

    pub fn go(&mut self, go: Go) -> Then {
        let here = self.folder.clone();
        let (to, other) = match go {
            Go::Up => return here.parent().map_or(Then::Nothing, |up| self.visit(up.into())),
            Go::Back => (self.back.pop(), &mut self.forward),
            Go::Forward => (self.forward.pop(), &mut self.back),
        };
        let Some(to) = to else { return Then::Nothing };
        other.push(here);
        self.enter(to)
    }

    /// Another folder: one of the list, or a path that was typed or pasted.
    pub fn visit(&mut self, folder: PathBuf) -> Then {
        if folder == self.folder {
            return Then::Nothing;
        }
        self.back.push(self.folder.clone());
        self.forward.clear();
        self.enter(folder)
    }

    fn enter(&mut self, folder: PathBuf) -> Then {
        self.folder = folder.clone();
        self.listing = Listing::Loading;
        self.entries.clear();
        self.small.clear();
        self.filter("");
        Then::List(folder)
    }

    /// `current` is the picture that is the wallpaper, if one is.
    pub fn view(&self, current: Option<&Path>) -> PickerView {
        let what = |e: &Entry| match self.small.get(&e.path) {
            _ if e.folder => What::Folder,
            None => What::Waiting,
            Some(Ok(small)) => What::Picture(small.clone()),
            Some(Err(_)) => What::Broken,
        };
        let cell = |(i, e): (usize, &Entry)| Cell { name: e.name.clone(), what: what(e), selected: i == self.selected, current: current == Some(&e.path) };
        PickerView {
            folder: self.folder.display().to_string(),
            listing: self.listing.clone(),
            filter: self.filter.clone(),
            cells: self.shown().enumerate().map(cell).collect(),
            made: (self.small.len(), self.entries.iter().filter(|e| !e.folder).count()),
            back: !self.back.is_empty(),
            forward: !self.forward.is_empty(),
        }
    }
}

/// [`pictures::list`], or for a path to a file the folder it is in. Blocks.
pub fn list(path: &Path) -> (PathBuf, Result<Vec<Entry>, String>) {
    let folder = if path.is_file() { path.parent().unwrap_or(path) } else { path };
    (folder.into(), pictures::list(folder))
}

/// The small version of each picture, one after the other, until `made` says
/// that nobody waits for more. Blocks for as long as that takes.
pub fn thumbnails(all: Vec<PathBuf>, side: u32, cache: &Path, mut made: impl FnMut(PathBuf, Result<PathBuf, String>) -> bool) {
    for picture in all {
        let small = pictures::thumbnail(&picture, side, cache);
        if !made(picture, small) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, folder: bool) -> Entry {
        Entry { path: Path::new("/w").join(name), name: name.into(), folder }
    }

    fn picker() -> Picker {
        let (mut p, then) = Picker::open("/w".into());
        assert_eq!((then, p.view(None).listing), (Then::List("/w".into()), Listing::Loading));
        let all = vec![entry("sea", true), entry("Blue Lake.png", false), entry("lake.jpg", false), entry("moon.webp", false)];
        p.listed(Path::new("/w"), ("/w".into(), Ok(all)));
        p
    }

    fn names(p: &Picker) -> Vec<String> {
        p.view(None).cells.into_iter().map(|c| c.name).collect()
    }

    #[test]
    fn the_filter_wants_every_word_and_starts_at_the_first_match() {
        let mut p = picker();
        p.step(3);
        p.filter("LAKE blue");
        assert_eq!(names(&p), ["Blue Lake.png"]);
        assert_eq!(p.pick(), Then::Choose("/w/Blue Lake.png".into()));
        p.filter("lake");
        p.step(1);
        assert_eq!(p.pick(), Then::Choose("/w/lake.jpg".into()));
        p.filter("nothing like it");
        p.step(1);
        assert_eq!((p.pick(), names(&p).len()), (Then::Nothing, 0));
    }

    #[test]
    fn the_selection_stops_at_both_ends() {
        let mut p = picker();
        p.step(-4);
        assert!(p.view(None).cells[0].selected);
        p.step(4);
        assert!(p.view(None).cells[3].selected);
        p.point(1);
        assert!(p.view(None).cells[1].selected);
    }

    #[test]
    fn folders_are_entered_and_left_again() {
        let mut p = picker();
        assert_eq!(p.pick(), Then::List("/w/sea".into()));
        assert!(names(&p).is_empty());
        p.listed(Path::new("/w"), ("/w".into(), Ok(vec![entry("late.png", false)])));
        assert!(names(&p).is_empty(), "the answer for the folder before");
        assert_eq!(p.go(Go::Back), Then::List("/w".into()));
        assert_eq!(p.go(Go::Back), Then::Nothing);
        assert_eq!(p.go(Go::Forward), Then::List("/w/sea".into()));
        assert_eq!(p.go(Go::Up), Then::List("/w".into()));
        let v = p.view(None);
        assert_eq!((v.back, v.forward), (true, false));
        p.listed(Path::new("/w"), ("/w".into(), Err("no".into())));
        assert_eq!(p.view(None).listing, Listing::Failed("no".into()));
        // The path of a file leads to its folder.
        assert_eq!(p.visit("/x/a.png".into()), Then::List("/x/a.png".into()));
        p.listed(Path::new("/x/a.png"), ("/x".into(), Ok(Vec::new())));
        assert_eq!(p.view(None).folder, "/x");
    }

    #[test]
    fn small_pictures_arrive_one_by_one() {
        let mut p = picker();
        assert_eq!(p.pictures().len(), 3);
        p.made("/w/lake.jpg".into(), Ok("/c/1.png".into()));
        p.made("/w/moon.webp".into(), Err("cut short".into()));
        p.made("/elsewhere.png".into(), Ok("/c/2.png".into()));
        let v = p.view(Some(Path::new("/w/lake.jpg")));
        let what: Vec<_> = v.cells.iter().map(|c| c.what.clone()).collect();
        assert_eq!(what, [What::Folder, What::Waiting, What::Picture("/c/1.png".into()), What::Broken]);
        assert_eq!((v.made, v.cells.iter().filter(|c| c.current).count()), ((2, 3), 1));
    }

    #[test]
    fn making_them_ends_when_nobody_waits() {
        let dir = std::env::temp_dir().join(format!("hyprshell-picker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["a.png", "b.png", "c.png"] {
            image::RgbaImage::from_pixel(8, 8, image::Rgba([9, 9, 9, 255])).save(dir.join(name)).unwrap();
        }
        let (folder, found) = list(&dir.join("a.png"));
        assert_eq!((&folder, found.as_ref().map(Vec::len)), (&dir, Ok(3)));
        let mut done = 0;
        thumbnails(found.unwrap().into_iter().map(|e| e.path).collect(), 4, &dir, |_, small| {
            assert!(small.unwrap().exists());
            done += 1;
            done < 2
        });
        assert_eq!(done, 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
