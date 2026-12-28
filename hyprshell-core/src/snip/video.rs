//! Recording a box: gpu-screen-recorder where it is installed, wf-recorder
//! otherwise.

use super::output::{free_path, line, ran};
use super::{Process, Rect, Runner, Screen, SnipError};
use chrono::NaiveDateTime;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Where the videos go when the config does not say.
pub const VIDEOS: &str = "~/Videos";

/// A recording. Clones are the same recording, so one can wait on its thread
/// while the other stops it.
#[derive(Clone, Debug)]
pub struct Video {
    pub path: PathBuf,
    /// The box, on the screen it was started for.
    pub rect: Rect,
    pub output: String,
    started: Duration,
    process: Arc<dyn Process>,
}

impl Video {
    /// `sound` records what the default output plays.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        runner: &dyn Runner,
        screen: &Screen,
        rect: Rect,
        sound: bool,
        dir: &Path,
        time: NaiveDateTime,
        now: Duration,
    ) -> Result<Video, SnipError> {
        let path = free_path(dir, &time.format("recording_%Y-%m-%d_%H.%M.%S").to_string(), "mp4");
        let file = path.display().to_string();
        // Both take logical pixels from the layout's origin, as slurp prints
        // them. wf-recorder's source says so; gpu-screen-recorder is not
        // installed here, so its units are not checked.
        let (x, y, Rect { w, h, .. }) = (screen.origin.0 + rect.x, screen.origin.1 + rect.y, rect);
        let argv = if runner.has("gpu-screen-recorder") {
            let region = format!("{w}x{h}+{x}+{y}");
            let mut argv = line(&["gpu-screen-recorder", "-w", "region", "-region", &region, "-f", "60", "-o", &file]);
            if sound {
                argv.extend(line(&["-a", "default_output"]));
            }
            argv
        } else if runner.has("wf-recorder") {
            let region = format!("{x},{y} {w}x{h}");
            let mut argv = line(&["wf-recorder", "--pixel-format", "yuv420p", "-g", &region, "-f", &file]);
            if sound {
                let ask = line(&["pactl", "get-default-sink"]);
                let sink = ran(&ask, runner.read(&ask))?;
                argv.push(format!("--audio={}.monitor", String::from_utf8_lossy(&sink).trim()));
            }
            argv
        } else {
            return Err(SnipError::NoRecorder);
        };
        std::fs::create_dir_all(dir).map_err(|source| SnipError::Save { path: path.clone(), source })?;
        let process = Arc::from(ran(&argv, runner.start(&argv))?);
        Ok(Video { path, rect, output: screen.name.clone(), started: now, process })
    }

    /// Asks the recorder to finish. [`Video::wait`] returns when it has.
    pub fn stop(&self) -> io::Result<()> {
        self.process.interrupt()
    }

    /// Blocks until the file is finished, or until the recorder failed.
    pub fn wait(&self) -> Result<(), SnipError> {
        let failed = |source| SnipError::Save { path: self.path.clone(), source };
        self.process.wait().map_err(failed)?;
        match std::fs::metadata(&self.path).map_err(failed)?.len() {
            0 => Err(failed(io::Error::other("the recorder left it empty"))),
            _ => Ok(()),
        }
    }

    /// `00:01`, for the plate, the bar's cell and the notification
    /// (`00:01 recorded`).
    pub fn time(&self, now: Duration) -> String {
        let s = now.saturating_sub(self.started).as_secs();
        format!("{:02}:{:02}", s / 60, s % 60)
    }

    /// How long until [`Video::time`] changes.
    pub fn wake(&self, now: Duration) -> Duration {
        Duration::from_secs(1) - Duration::from_nanos(now.saturating_sub(self.started).subsec_nanos() as u64)
    }
}
