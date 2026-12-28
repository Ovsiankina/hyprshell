//! What the buttons under the process list do to the selected process. An
//! [`Order`] is plain data; [`Order::carry_out`] is the only code of the
//! panel that changes anything.

use super::process::parse_stat;
use rustix::process::{Pid, PidfdFlags, Signal as Raw, pidfd_open, pidfd_send_signal, setpriority_process};
use std::{fs, io};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signal {
    Term,
    Kill,
    Hup,
    Int,
    Stop,
    Cont,
    Usr1,
    Usr2,
}

impl Signal {
    /// The values of the panel's `signal` option, in order. Terminate and
    /// kill have buttons of their own.
    pub const OPTIONS: [Signal; 6] = [Signal::Hup, Signal::Int, Signal::Stop, Signal::Cont, Signal::Usr1, Signal::Usr2];

    pub fn name(self) -> &'static str {
        self.parts().0
    }

    fn parts(self) -> (&'static str, Raw) {
        match self {
            Signal::Term => ("sigterm", Raw::TERM),
            Signal::Kill => ("sigkill", Raw::KILL),
            Signal::Hup => ("sighup", Raw::HUP),
            Signal::Int => ("sigint", Raw::INT),
            Signal::Stop => ("sigstop", Raw::STOP),
            Signal::Cont => ("sigcont", Raw::CONT),
            Signal::Usr1 => ("sigusr1", Raw::USR1),
            Signal::Usr2 => ("sigusr2", Raw::USR2),
        }
    }
}

/// The values of the panel's `nice` option, in order. Going down needs a
/// right most users do not have; the kernel then refuses.
pub const NICE_OPTIONS: [i32; 6] = [0, 5, 10, 19, -5, -10];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Signal(Signal),
    Nice(i32),
}

/// One act on one process. `start` makes sure it is still that process: a
/// pid is used again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[must_use = "nothing happens until it is carried out"]
pub struct Order {
    pub pid: i32,
    pub start: u64,
    pub act: Act,
}

/// The shell itself, the first process, and the compositor the shell runs in:
/// the panel that stops one of them cannot start it again.
fn stands_on(pid: i32, compositor: Option<i32>) -> bool {
    pid == 1 || pid as u32 == std::process::id() || Some(pid) == compositor
}

impl Order {
    /// Blocks for a few system calls. `NotFound` when the process is gone,
    /// `PermissionDenied` when it belongs to someone else, and a refusal
    /// when the session stands on it.
    pub fn carry_out(self) -> io::Result<()> {
        if stands_on(self.pid, crate::hypr::compositor_pid()) {
            return Err(io::Error::other("the session stands on it"));
        }
        let gone = || io::Error::from(io::ErrorKind::NotFound);
        let pid = Some(self.pid).filter(|p| *p > 0).and_then(Pid::from_raw).ok_or_else(gone)?;
        // Hold the process first, then look at who it is: a signal through
        // the descriptor cannot reach a later process with the same pid.
        let held = pidfd_open(pid, PidfdFlags::empty()).map_err(|e| if e == rustix::io::Errno::SRCH { gone() } else { e.into() })?;
        let line = String::from_utf8_lossy(&fs::read(format!("/proc/{}/stat", self.pid)).map_err(|_| gone())?).into_owned();
        if parse_stat(&line).is_none_or(|stat| stat.start != self.start) {
            return Err(gone());
        }
        match self.act {
            Act::Signal(signal) => pidfd_send_signal(&held, signal.parts().1)?,
            // Linux keeps a nice value per thread, and `setpriority` changes one.
            Act::Nice(nice) => {
                for task in fs::read_dir(format!("/proc/{}/task", self.pid))? {
                    if let Some(tid) = task?.file_name().to_str().and_then(|n| n.parse().ok()).and_then(Pid::from_raw) {
                        match setpriority_process(Some(tid), nice) {
                            Err(e) if e == rustix::io::Errno::SRCH => {} // a thread that just ended
                            result => result?,
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Child, Command};

    /// A process of our own to act on. Killed when dropped.
    struct Sleep(Child);

    impl Sleep {
        fn new() -> Sleep {
            Sleep(Command::new("sleep").arg("60").spawn().unwrap())
        }

        fn stat(&self, field: impl Fn(&crate::system::process::Stat) -> i64) -> i64 {
            let line = std::fs::read_to_string(format!("/proc/{}/stat", self.0.id())).unwrap();
            field(&parse_stat(&line).unwrap())
        }

        fn order(&self, act: Act) -> Order {
            Order { pid: self.0.id() as i32, start: self.stat(|s| s.start as i64) as u64, act }
        }
    }

    impl Drop for Sleep {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn terminate_and_kill_end_our_own_child() {
        for (signal, number) in [(Signal::Term, 15), (Signal::Kill, 9)] {
            let mut child = Sleep::new();
            child.order(Act::Signal(signal)).carry_out().unwrap();
            assert_eq!(child.0.wait().unwrap().signal(), Some(number));
        }
    }

    #[test]
    fn an_order_for_a_process_that_is_gone_does_nothing() {
        let mut child = Sleep::new();
        // The same pid, another process: the start does not match.
        let stale = Order { start: 1, ..child.order(Act::Signal(Signal::Kill)) };
        assert_eq!(stale.carry_out().unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(child.0.try_wait().unwrap(), None);
        // Zero and negative pids mean process groups to `kill`.
        for pid in [0, -1] {
            assert_eq!(Order { pid, ..stale }.carry_out().unwrap_err().kind(), io::ErrorKind::NotFound);
        }
    }

    #[test]
    fn nice_reaches_the_process() {
        let child = Sleep::new();
        let before = child.stat(|s| s.nice.into());
        let nice = (before as i32 + 3).min(19);
        child.order(Act::Nice(nice)).carry_out().unwrap();
        assert_eq!(child.stat(|s| s.nice.into()), i64::from(nice));
    }

    #[test]
    fn what_the_session_stands_on_takes_no_orders() {
        // To go on does nothing to a process that runs.
        let own = Order { pid: std::process::id() as i32, start: 0, act: Act::Signal(Signal::Cont) };
        for order in [own, Order { pid: 1, ..own }] {
            assert_eq!(order.carry_out().unwrap_err().to_string(), "the session stands on it");
        }
        assert!(stands_on(77, Some(77)) && !stands_on(77, Some(78)) && !stands_on(77, None));
    }
}
