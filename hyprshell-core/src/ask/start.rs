//! Programs an answer needs: started here, heard to their end, and stopped
//! when nobody wants the answer any more.

use crate::snip::{Runner, System};
use std::io::{self, PipeReader, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};

/// Ends a job from outside: at once when it runs a program, otherwise with
/// the next piece. Clones stop the same job.
// shortcut: an Ollama that has not said anything yet goes on until its first
// piece; give the socket a shorter read timeout if that ever costs something.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<Mutex<Held>>);

#[derive(Debug, Default)]
struct Held {
    stopped: bool,
    child: Option<Child>,
}

impl Stop {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn now(&self) {
        let mut held = self.held();
        held.stopped = true;
        if let Some(child) = &mut held.child {
            kill(child);
        }
    }

    pub fn stopped(&self) -> bool {
        self.held().stopped
    }

    /// The program that runs.
    pub(super) fn pid(&self) -> Option<i32> {
        self.held().child.as_ref().map(|child| child.id() as i32)
    }

    fn hold(&self, mut child: Child) {
        let mut held = self.held();
        if held.stopped {
            kill(&mut child);
        }
        held.child = Some(child);
    }

    /// Blocks until the program has ended. `None` when none was started.
    pub(super) fn wait(&self) -> Option<io::Result<ExitStatus>> {
        let pid = rustix::process::Pid::from_child(self.held().child.as_ref()?);
        // Not reaped, so the pid stays its own, and `now` can still get in.
        let ended = rustix::process::WaitIdOptions::EXITED | rustix::process::WaitIdOptions::NOWAIT;
        let _ = rustix::io::retry_on_intr(|| rustix::process::waitid(rustix::process::WaitId::Pid(pid), ended));
        self.held().child.take().map(|mut child| child.wait())
    }
}

/// It and what it started: it leads a group of its own. Gone, not asked: a
/// half answer is worth nothing.
fn kill(child: &mut Child) {
    // One that has ended may have given its number away.
    if matches!(child.try_wait(), Ok(None)) {
        let _ = rustix::process::kill_process_group(rustix::process::Pid::from_child(child), rustix::process::Signal::KILL);
    }
}

/// Starts it in `dir`, gives it `input` and returns what it says on both its
/// outputs. The kernel ends it with the calling thread, however the shell
/// goes, so read it to the end on that thread, then [`Stop::wait`].
pub(super) fn start(argv: &[&str], dir: Option<&Path>, input: &str, stop: &Stop) -> io::Result<PipeReader> {
    let (out, into) = io::pipe()?;
    let bound: &[&str] = if System.has("setpriv") { &["setpriv", "--pdeathsig", "KILL"] } else { &[] };
    let argv: Vec<&str> = bound.iter().chain(argv).copied().collect();
    let mut command = Command::new(argv[0]);
    command.args(&argv[1..]).stdin(Stdio::piped()).stdout(into.try_clone()?).stderr(into).process_group(0);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let mut child = command.spawn()?;
    // It holds the pipe's other end, which must close with the program.
    drop(command);
    let pipe = child.stdin.take();
    stop.hold(child);
    // One that ends without reading it has its reason to say.
    if let Some(mut pipe) = pipe {
        let _ = pipe.write_all(input.as_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::time::{Duration, Instant};

    #[test]
    fn a_program_gets_its_input_and_both_outputs_are_heard() {
        let stop = Stop::default();
        let mut said = String::new();
        start(&["sh", "-c", "cat; echo oops >&2; exit 3"], None, "hello ", &stop).unwrap().read_to_string(&mut said).unwrap();
        assert_eq!(said, "hello oops\n");
        assert_eq!(stop.wait().unwrap().unwrap().code(), Some(3));
        assert!(stop.wait().is_none());
    }

    #[test]
    fn stopping_ends_the_program_and_its_children_at_once() {
        let begun = Instant::now();
        let stop = Stop::default();
        // The child of the shell holds the pipe too.
        let mut out = start(&["sh", "-c", "sleep 60 & echo up; wait"], None, "", &stop).unwrap();
        out.read_exact(&mut [0; 3]).unwrap();
        let other = stop.clone();
        std::thread::spawn(move || other.now());
        out.read_to_string(&mut String::new()).unwrap();
        assert!(!stop.wait().unwrap().unwrap().success());
        // Stopped before it had started.
        start(&["sleep", "60"], None, "", &stop).unwrap().read_to_string(&mut String::new()).unwrap();
        stop.wait();
        assert!(begun.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn a_program_ends_with_the_thread_that_started_it() {
        if !System.has("setpriv") {
            return;
        }
        let begun = Instant::now();
        let (stop, out) = std::thread::spawn(|| {
            let stop = Stop::default();
            let mut out = start(&["sh", "-c", "echo up; exec sleep 60"], None, "", &stop).unwrap();
            // setpriv has done its part.
            out.read_exact(&mut [0; 3]).unwrap();
            (stop, out)
        })
        .join()
        .unwrap();
        { out }.read_to_string(&mut String::new()).unwrap();
        assert!(!stop.wait().unwrap().unwrap().success());
        assert!(begun.elapsed() < Duration::from_secs(20));
    }
}
