//! What song is playing: listen to the sound for a while, and let `songrec`
//! ask Shazam. Quickshell's recipe, on its times. It is never asked unless
//! the user says so (`hyprshellctl song`).
//!
//! [`listen`] blocks for up to `timeout_s`; run it off the loop. It ends when
//! the sender of `stop` is dropped, at the latest after the answer under way.

use crate::apps::exec;
use crate::config::{Song, SongSource};
use crate::snip::Runner;
use serde::Deserialize;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Track {
    pub title: String,
    pub artist: String,
    /// Its page at Shazam.
    pub page: Option<String>,
}

impl Track {
    /// Where to look for it on YouTube.
    pub fn video(&self) -> String {
        let what = crate::apps::percent_encode(&format!("{} - {}", self.title, self.artist));
        format!("https://www.youtube.com/results?search_query={what}")
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Heard {
    Track(Track),
    /// The time is over and nobody knew it.
    Unknown,
    Stopped,
    /// Nothing could be heard or asked, and why.
    Failed(String),
}

/// As much as a fingerprint needs: `songrec` makes this of anything.
const RATE: u32 = 16_000;

/// The recording is on disk only for as long as this takes, in a folder of
/// its own in `dir`.
pub fn listen(runner: &dyn Runner, config: &Song, dir: &Path, stop: &Receiver<()>) -> Heard {
    let dir = dir.join(format!("hyprshell-song-{}", std::process::id()));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return Heard::Failed(e.to_string());
    }
    let heard = record(runner, config, &dir, stop).unwrap_or_else(Heard::Failed);
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        tracing::warn!("song: {}: {e}", dir.display());
    }
    heard
}

fn record(runner: &dyn Runner, config: &Song, dir: &Path, stop: &Receiver<()>) -> Result<Heard, String> {
    let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let ask = exec::argv(&config.recognize).map_err(|e| e.to_string())?;
    if let Some(missing) = ["pactl", "parec", &ask[0]].into_iter().find(|p| !runner.has(p)) {
        return Err(format!("{missing} is not installed"));
    }
    let (which, suffix) = match config.source {
        SongSource::Monitor => ("get-default-sink", ".monitor"),
        SongSource::Input => ("get-default-source", ""),
    };
    let device = runner.read(&words(&["pactl", which])).map_err(|e| format!("pactl: {e}"))?;
    let device = format!("--device={}{suffix}", String::from_utf8_lossy(&device).trim());

    let (raw, wav) = (dir.join("sound.raw"), dir.join("sound.wav"));
    let mut argv = words(&["parec", &device, "--format=s16le", &format!("--rate={RATE}"), "--channels=1", &raw.to_string_lossy()]);
    // As the video recorder: it must not listen on when the shell is gone.
    if runner.has("setpriv") {
        argv.splice(0..0, words(&["setpriv", "--pdeathsig", "INT"]));
    }
    let recorder = runner.start(&argv).map_err(|e| format!("parec: {e}"))?;
    let mut line = ask;
    line.push(wav.to_string_lossy().into_owned());
    let again = || -> Result<Heard, String> {
        let every = Duration::from_secs(config.every_s.into());
        for _ in 0..config.timeout_s / config.every_s {
            if stop.recv_timeout(every) != Err(RecvTimeoutError::Timeout) {
                return Ok(Heard::Stopped);
            }
            let sound = std::fs::read(&raw).unwrap_or_default();
            if sound.is_empty() {
                return Err("nothing can be recorded".into());
            }
            std::fs::write(&wav, wave(&sound)).map_err(|e| e.to_string())?;
            // It fails too when nobody knows the song: go on listening.
            match runner.read(&line) {
                Ok(said) => {
                    if let Some(track) = parse(&said) {
                        return Ok(Heard::Track(track));
                    }
                }
                Err(e) => tracing::debug!("song: {}: {e}", line[0]),
            }
        }
        Ok(Heard::Unknown)
    };
    let heard = again();
    if let Err(e) = recorder.interrupt() {
        tracing::warn!("song: parec: {e}");
    }
    heard
}

/// A wav file of one channel of 16 bit samples.
fn wave(sound: &[u8]) -> Vec<u8> {
    let long = sound.len() as u32;
    let mut out = Vec::with_capacity(44 + sound.len());
    out.extend(b"RIFF");
    out.extend((36 + long).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    out.extend([1, 0, 1, 0]);
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    // Two bytes a sample, 16 bits.
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(long.to_le_bytes());
    out.extend(sound);
    out
}

/// What `songrec recognize --json` prints: Shazam's own answer.
fn parse(said: &[u8]) -> Option<Track> {
    #[derive(Deserialize)]
    struct Answer {
        track: Found,
    }
    #[derive(Deserialize)]
    struct Found {
        title: String,
        #[serde(default)]
        subtitle: String,
        url: Option<String>,
    }
    let found = serde_json::from_slice::<Answer>(said).ok()?.track;
    // It goes to the browser.
    let page = found.url.filter(|url| url.starts_with("https://"));
    Some(Track { title: found.title, artist: found.subtitle, page })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snip::Process;
    use std::io;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};

    const FOUND: &str = r#"{"matches": [{"id": "1", "offset": 3.2}], "tagid": "x",
        "track": {"key": "1", "title": "Song & Dance", "subtitle": "The Band", "url": "https://www.shazam.com/track/1", "images": {}}}"#;

    #[derive(Debug, Default)]
    struct Fake {
        said: Mutex<Vec<String>>,
        missing: &'static str,
        /// What songrec answers, from the last to the first.
        answers: Mutex<Vec<&'static str>>,
        silent: bool,
        ended: Arc<Mutex<u32>>,
    }

    #[derive(Debug)]
    struct Recorder(Arc<Mutex<u32>>);

    impl Process for Recorder {
        fn interrupt(&self) -> io::Result<()> {
            *self.0.lock().unwrap() += 1;
            Ok(())
        }
        fn wait(&self) -> io::Result<()> {
            unreachable!()
        }
    }

    impl Runner for Fake {
        fn has(&self, program: &str) -> bool {
            program != self.missing
        }
        fn read(&self, argv: &[String]) -> io::Result<Vec<u8>> {
            self.said.lock().unwrap().push(argv[..argv.len().min(3)].join(" "));
            match argv[0].as_str() {
                "pactl" => Ok(b"speakers\n".into()),
                "songrec" => {
                    let wav = std::fs::read(&argv[3]).unwrap();
                    assert_eq!((&wav[..4], &wav[40..]), (&b"RIFF"[..], &[4, 0, 0, 0, 1, 2, 3, 4][..]));
                    self.answers.lock().unwrap().pop().map(|a| a.into()).ok_or(io::ErrorKind::Other.into())
                }
                _ => unreachable!("{argv:?}"),
            }
        }
        fn feed(&self, _: &[String], _: &[u8]) -> io::Result<()> {
            unreachable!()
        }
        fn launch(&self, _: &[String]) -> io::Result<()> {
            unreachable!()
        }
        fn start(&self, argv: &[String]) -> io::Result<Box<dyn Process>> {
            self.said.lock().unwrap().push(argv[..5].join(" "));
            if !self.silent {
                std::fs::write(argv.last().unwrap(), [1, 2, 3, 4]).unwrap();
            }
            Ok(Box::new(Recorder(self.ended.clone())))
        }
    }

    fn hear(fake: &Fake, config: Song) -> Heard {
        let dir = std::env::temp_dir().join(format!("song-test-{:?}", std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (_go_on, stop) = channel();
        let heard = listen(fake, &config, &dir, &stop);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing of the recording stays");
        std::fs::remove_dir_all(&dir).unwrap();
        heard
    }

    fn quick() -> Song {
        Song { every_s: 1, timeout_s: 2, ..Default::default() }
    }

    #[test]
    fn it_asks_again_until_somebody_knows_the_song() {
        let fake = Fake { answers: Mutex::new(vec![FOUND, r#"{"matches": []}"#]), ..Default::default() };
        let track = Track { title: "Song & Dance".into(), artist: "The Band".into(), page: Some("https://www.shazam.com/track/1".into()) };
        assert_eq!(track.video(), "https://www.youtube.com/results?search_query=Song%20%26%20Dance%20-%20The%20Band");
        assert_eq!(hear(&fake, quick()), Heard::Track(track));
        assert_eq!(*fake.said.lock().unwrap(), [
            "pactl get-default-sink",
            "setpriv --pdeathsig INT parec --device=speakers.monitor",
            "songrec recognize --json",
            "songrec recognize --json"
        ]);
        assert_eq!(*fake.ended.lock().unwrap(), 1, "it listens no longer");
    }

    #[test]
    fn it_gives_up_when_the_time_is_over_and_says_what_is_missing() {
        let fake = Fake::default();
        assert_eq!(hear(&fake, Song { source: SongSource::Input, ..quick() }), Heard::Unknown);
        assert_eq!(fake.said.lock().unwrap()[1], "setpriv --pdeathsig INT parec --device=speakers");
        assert_eq!(hear(&Fake { missing: "songrec", ..Default::default() }, quick()), Heard::Failed("songrec is not installed".into()));
        let deaf = Fake { silent: true, ..Default::default() };
        assert_eq!(hear(&deaf, quick()), Heard::Failed("nothing can be recorded".into()));
        assert_eq!(*deaf.ended.lock().unwrap(), 1);
    }

    #[test]
    fn letting_go_of_the_sender_stops_it() {
        let fake = Fake::default();
        let (go_on, stop) = channel::<()>();
        drop(go_on);
        assert_eq!(listen(&fake, &Song::default(), &std::env::temp_dir(), &stop), Heard::Stopped);
        assert_eq!(*fake.ended.lock().unwrap(), 1);
    }

    #[test]
    fn only_a_web_page_goes_to_the_browser() {
        let page = |url: &str| parse(format!(r#"{{"track": {{"title": "a", "url": "{url}"}}}}"#).as_bytes()).unwrap().page;
        assert_eq!(page("https://a.b/"), Some("https://a.b/".into()));
        assert_eq!(page("file:///etc/passwd"), None);
        assert_eq!(parse(b"{}"), None);
    }
}
