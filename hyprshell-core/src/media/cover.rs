//! The picture of what is playing. Most players hand over a file; some name
//! an address on the web, theirs to choose, and that is fetched with `curl`
//! as Quickshell does: for the bar's player when its track changes, because
//! the lock shows it and asks nothing of the web, and for another player while
//! the readout shows it. See [`crate::view::ViewModel::cover`].

use crate::control::Runner;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// So many covers are kept: each lies in memory.
const KEEP: usize = 20;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cover {
    File(PathBuf),
    /// `http` or `https`.
    Remote(String),
}

impl Cover {
    /// `mpris:artUrl`. `None` for a scheme the shell does not read.
    pub fn read(url: &str) -> Option<Cover> {
        let url = url.trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            return Some(Cover::Remote(url.into()));
        }
        let path = match url.strip_prefix("file://") {
            Some(path) => percent_decode(path.strip_prefix("localhost").unwrap_or(path)),
            None => url.to_string(),
        };
        path.starts_with('/').then(|| Cover::File(path.into()))
    }
}

/// `%41` as `A`; a `%` that starts nothing stays.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|b| (*b as char).to_digit(16));
        match (bytes[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (byte, ..) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where fetched covers are kept: gone when the user logs out.
pub fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("hyprshell-covers"))
}

/// Where the cover of this address is once [`fetch`] has put it there. The
/// lock, which never goes to the web, looks for it.
pub fn kept(url: &str, dir: &Path) -> PathBuf {
    let mut hash = DefaultHasher::new();
    url.hash(&mut hash);
    dir.join(format!("{:016x}", hash.finish()))
}

/// The file of a cover on the web, fetched once. Blocks for up to 10 s.
pub fn fetch(runner: &dyn Runner, url: &str, dir: &Path) -> Option<PathBuf> {
    let path = kept(url, dir);
    if path.exists() {
        return Some(path);
    }
    // Under another name until it is whole.
    let part = path.with_extension(std::process::id().to_string());
    let to = part.to_str()?;
    let web = "=http,https";
    let curl = [
        "curl", "--silent", "--show-error", "--fail", "--globoff", "--location", "--proto", web, "--proto-redir", web,
        "--max-time", "8", "--max-filesize", "10000000", "--output", to, "--url", url,
    ];
    let got = std::fs::create_dir_all(dir)
        .map_err(|e| e.to_string())
        .and_then(|()| runner.run(&curl).map_err(|e| e.to_string()))
        .and_then(|_| std::fs::rename(&part, &path).map_err(|e| e.to_string()));
    if let Err(e) = got {
        let _ = std::fs::remove_file(&part);
        tracing::warn!("no cover: {e}");
        return None;
    }
    forget(dir);
    Some(path)
}

/// Every track leaves a picture: only the newest stay.
fn forget(dir: &Path) {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut files: Vec<_> = files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    files.sort();
    for (_, old) in files.iter().rev().skip(KEEP) {
        let _ = std::fs::remove_file(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::RunError;
    use std::sync::Mutex;

    #[test]
    fn a_cover_is_a_file_or_an_address_on_the_web() {
        let file = |path: &str| Some(Cover::File(path.into()));
        assert_eq!(Cover::read("file:///tmp/a%20b%C3%A9.png"), file("/tmp/a bé.png"));
        assert_eq!(Cover::read("file://localhost/tmp/100%.png"), file("/tmp/100%.png"));
        assert_eq!(Cover::read("/tmp/a%20b.png"), file("/tmp/a%20b.png"));
        let web = "https://i.example/image/ab67?x=1";
        assert_eq!(Cover::read(web), Some(Cover::Remote(web.into())));
        for other in ["", "data:image/png;base64,AA", "file://host/a.png", "ftp://x/a.png", "a.png", "--output"] {
            assert_eq!(Cover::read(other), None, "{other:?}");
        }
    }

    /// Writes what it was asked for, or fails.
    struct Curl(Mutex<u32>, bool);

    impl Runner for Curl {
        fn run(&self, argv: &[&str]) -> Result<String, RunError> {
            *self.0.lock().unwrap() += 1;
            assert_eq!((argv[0], argv[argv.len() - 2]), ("curl", "--url"));
            let to = argv.iter().position(|a| *a == "--output").unwrap() + 1;
            // What was there before it failed is no cover.
            std::fs::write(argv[to], argv[argv.len() - 1]).unwrap();
            if self.1 { Ok(String::new()) } else { Err(RunError { command: "curl".into(), why: "404".into() }) }
        }

        fn start(&self, _: &[&str]) -> Result<(), RunError> {
            unreachable!()
        }
    }

    #[test]
    fn a_cover_is_fetched_once_and_a_failed_one_leaves_nothing() {
        let dir = std::env::temp_dir().join(format!("hyprshell-covers-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (good, bad) = (Curl(Mutex::new(0), true), Curl(Mutex::new(0), false));
        assert_eq!(fetch(&bad, "http://x/1", &dir), None);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let one = fetch(&good, "http://x/1", &dir).unwrap();
        assert_eq!(std::fs::read_to_string(&one).unwrap(), "http://x/1");
        assert_eq!(fetch(&good, "http://x/1", &dir), Some(one.clone()));
        assert_eq!(*good.0.lock().unwrap(), 1);
        assert_ne!(fetch(&good, "http://x/2", &dir), Some(one));
        for i in 10..40 {
            fetch(&good, &format!("http://x/{i}"), &dir);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), KEEP);
        assert!(kept("http://x/39", &dir).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
