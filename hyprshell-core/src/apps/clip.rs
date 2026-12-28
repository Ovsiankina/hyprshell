//! The clipboard history, as `cliphist` keeps it. The shell only reads it,
//! copies an entry back, pastes the last few, and deletes one or all: what is copied gets in through the
//! user's own `wl-paste --watch cliphist store`.
//!
//! Every function but `find` and `hide` blocks. What an entry says never goes
//! into the log.

use crate::snip::Runner;
use std::io;
use std::time::Duration;

/// One entry, as `cliphist list` tells it.
#[derive(Clone, PartialEq, Eq)]
pub struct Clip {
    pub id: u64,
    /// The beginning of the text on one line, or what kind of picture it is.
    pub text: String,
    pub image: bool,
    /// A picture not to show here; see [`hide`].
    pub hidden: bool,
}

/// Its text can be a password, and this can end up in a log.
impl std::fmt::Debug for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Clip({})", self.id)
    }
}

fn words(argv: &[&str]) -> Vec<String> {
    argv.iter().map(|w| w.to_string()).collect()
}

/// Everything in the history, newest first, or why there is none.
pub fn list(runner: &dyn Runner) -> Result<Vec<Clip>, String> {
    let said = runner.read(&words(&["cliphist", "list"])).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => "cliphist is not installed".to_string(),
        // It ends with an error when it never stored anything; what it said
        // is in the log.
        _ => "cliphist has no history".to_string(),
    })?;
    Ok(parse(&String::from_utf8_lossy(&said)))
}

fn parse(said: &str) -> Vec<Clip> {
    said.lines()
        .filter_map(|line| {
            let (id, text) = line.split_once('\t')?;
            // `[[ binary data 9 KiB png 1200x800 ]]`
            let binary = text.strip_prefix("[[ binary data ").and_then(|t| t.strip_suffix(" ]]")).and_then(|t| {
                let [size, unit, kind, pixels] = t.split(' ').collect::<Vec<_>>()[..] else { return None };
                let (w, h) = pixels.split_once('x').filter(|(w, h)| w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok())?;
                Some(format!("{kind}, {w} x {h}, {size} {}", unit.to_lowercase()))
            });
            Some(Clip { id: id.trim().parse().ok()?, image: binary.is_some(), text: binary.unwrap_or_else(|| text.trim().to_string()), hidden: false })
        })
        .collect()
}

/// Quickshell's rule: on a network that others may look over your shoulder on,
/// a picture copied right before or after a link of a certain kind is hidden.
/// Both lists are in lower case.
pub fn hide(clips: &mut [Clip], network: &str, networks: &[String], links: &[String]) {
    let network = network.to_lowercase();
    if !networks.iter().any(|n| network.contains(n)) {
        return;
    }
    let telling: Vec<bool> = clips.iter().map(|c| links.iter().any(|l| c.text.to_lowercase().contains(l))).collect();
    for (i, clip) in clips.iter_mut().enumerate() {
        let near = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().any(|n| telling.get(n) == Some(&true));
        clip.hidden = clip.image && near;
    }
}

/// The entries that have every typed word in them, newest first.
pub fn find(query: &str, clips: &[Clip]) -> Vec<Clip> {
    let query = query.to_lowercase();
    let has = |clip: &&Clip| {
        let text = clip.text.to_lowercase();
        query.split_whitespace().all(|word| text.contains(word))
    };
    clips.iter().filter(has).cloned().collect()
}

/// All of an entry.
pub fn bytes(runner: &dyn Runner, id: u64) -> io::Result<Vec<u8>> {
    runner.read(&words(&["cliphist", "decode", &id.to_string()]))
}

/// Put an entry back on the clipboard, whatever it is.
pub fn copy(runner: &dyn Runner, id: u64) -> io::Result<()> {
    runner.feed(&words(&["wl-copy"]), &bytes(runner, id)?)
}

pub fn delete(runner: &dyn Runner, id: u64) -> io::Result<()> {
    // It wants the line `list` gave, and reads no further than the tab.
    runner.feed(&words(&["cliphist", "delete"]), format!("{id}\t\n").as_bytes())
}

pub fn wipe(runner: &dyn Runner) -> io::Result<()> {
    runner.feed(&words(&["cliphist", "wipe"]), b"")
}

/// Between a copy and its paste, and before the next copy: the window has to
/// have fetched the one before the other replaces it.
const PASTE_WAIT: Duration = Duration::from_millis(50);

/// Type the last `count` entries into the window that has the keyboard, the
/// oldest of them first, with ctrl and v. `Err` says what is missing.
pub fn paste(runner: &dyn Runner, count: usize, images: bool) -> Result<(), String> {
    let last: Vec<_> = list(runner)?.into_iter().filter(|c| c.image || !images).take(count).collect();
    if last.is_empty() {
        return Err(if images { "no image in the history" } else { "the history is empty" }.into());
    }
    // All of them before the first copy: each copy is a new entry.
    let read: io::Result<Vec<_>> = last.iter().rev().map(|c| bytes(runner, c.id)).collect();
    for entry in read.map_err(|e| format!("cliphist: {e}"))? {
        runner.feed(&words(&["wl-copy"]), &entry).map_err(|e| format!("wl-copy: {e}"))?;
        std::thread::sleep(PASTE_WAIT);
        runner.feed(&words(&["wtype", "-M", "ctrl", "v", "-m", "ctrl"]), b"").map_err(|e| format!("wtype: {e}"))?;
        std::thread::sleep(PASTE_WAIT);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snip::Process;
    use std::sync::Mutex;

    /// What `cliphist` 0.7 printed for three things stored in a test database.
    const SAID: &str = "3\t[[ binary data 9 KiB png 1200x800 ]]\n2\thttps://Rule34.example/x\n1\tthe first text with two lines\nnot a line of its\n";

    fn clips() -> Vec<Clip> {
        parse(SAID)
    }

    fn ids(clips: &[Clip]) -> Vec<u64> {
        clips.iter().map(|c| c.id).collect()
    }

    #[test]
    fn a_list_is_read() {
        let clips = clips();
        assert_eq!(ids(&clips), [3, 2, 1]);
        assert_eq!((clips[0].image, clips[0].text.as_str()), (true, "png, 1200 x 800, 9 kib"));
        assert_eq!((clips[2].image, clips[2].text.as_str()), (false, "the first text with two lines"));
        // Something else that is binary has no picture to show.
        assert!(!parse("1\t[[ binary data 9 KiB ]]")[0].image);
        assert_eq!(format!("{:?}", clips[2]), "Clip(1)", "what was copied stays out of the log");
    }

    #[test]
    fn every_typed_word_has_to_be_there() {
        assert_eq!(ids(&find("", &clips())), [3, 2, 1]);
        assert_eq!(ids(&find("LINES first", &clips())), [1]);
        assert_eq!(ids(&find("png", &clips())), [3]);
        assert!(find("first png", &clips()).is_empty());
    }

    #[test]
    fn a_picture_beside_a_telling_link_is_hidden_among_strangers() {
        let (networks, links) = (["eduroam".to_string()], ["rule34".to_string()]);
        let hidden = |network: &str| {
            let mut clips = clips();
            hide(&mut clips, network, &networks, &links);
            clips.iter().map(|c| c.hidden).collect::<Vec<_>>()
        };
        assert_eq!(hidden("EduRoam 5G"), [true, false, false]);
        assert_eq!(hidden("home"), [false; 3]);
        assert_eq!(hidden(""), [false; 3]);
    }

    #[derive(Default)]
    struct Fake(Mutex<Vec<(String, Vec<u8>)>>);

    impl Runner for Fake {
        fn has(&self, _: &str) -> bool {
            true
        }
        fn read(&self, argv: &[String]) -> io::Result<Vec<u8>> {
            match argv.join(" ").as_str() {
                "cliphist list" => Ok(SAID.into()),
                "cliphist decode 2" => Ok(b"two".into()),
                "cliphist decode 3" => Ok(vec![137, 0, 255]),
                _ => Err(io::ErrorKind::NotFound.into()),
            }
        }
        fn feed(&self, argv: &[String], input: &[u8]) -> io::Result<()> {
            self.0.lock().unwrap().push((argv.join(" "), input.to_vec()));
            Ok(())
        }
        fn launch(&self, _: &[String]) -> io::Result<()> {
            unreachable!()
        }
        fn start(&self, _: &[String]) -> io::Result<Box<dyn Process>> {
            unreachable!()
        }
    }

    #[test]
    fn an_entry_goes_back_byte_for_byte_and_is_deleted_by_its_number() {
        let fake = Fake::default();
        assert_eq!(list(&fake).unwrap().len(), 3);
        copy(&fake, 3).unwrap();
        delete(&fake, 2).unwrap();
        assert!(copy(&fake, 9).is_err());
        assert_eq!(*fake.0.lock().unwrap(), [("wl-copy".to_string(), vec![137, 0, 255]), ("cliphist delete".to_string(), b"2\t\n".to_vec())]);
    }

    #[test]
    fn the_last_ones_are_pasted_oldest_first() {
        let fake = Fake::default();
        paste(&fake, 2, false).unwrap();
        let v = || ("wtype -M ctrl v -m ctrl".to_string(), vec![]);
        let copy = |what: &[u8]| ("wl-copy".to_string(), what.to_vec());
        assert_eq!(*fake.0.lock().unwrap(), [copy(b"two"), v(), copy(&[137, 0, 255]), v()]);
        // Only the image. One that cannot be read stops it before anything is pasted.
        let fake = Fake::default();
        paste(&fake, 9, true).unwrap();
        assert_eq!(*fake.0.lock().unwrap(), [copy(&[137, 0, 255]), v()]);
        let fake = Fake::default();
        assert!(paste(&fake, 3, false).is_err());
        assert!(fake.0.lock().unwrap().is_empty());
    }
}
