//! Keep awake: an `idle` inhibitor lock of logind.
//!
//! hypridle honours it. Its source (0.1.8, `Hypridle.cpp`) follows logind's
//! `BlockInhibited` and runs no `on-timeout` while `idle` is in it, unless
//! `ignore_systemd_inhibit` or a listener's `ignore_inhibit` is set; David's
//! `hypridle.conf` sets neither. It needs no surface, unlike the Wayland
//! inhibitor, which failed him on an empty one. Sleep asked for by hand still
//! works. The file descriptor is the lock: the kernel lets go of it when the
//! shell ends, however it ends.

use std::path::PathBuf;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedFd;

/// The machine does not go idle while this lives.
#[derive(Debug)]
pub struct Awake(#[allow(dead_code)] OwnedFd);

/// What the button said last in this session of Hyprland. The file goes with
/// the session: the next one starts as the config says.
fn note() -> Option<PathBuf> {
    Some(crate::hypr::instance_dir().ok()?.join(".hyprshell.awake"))
}

/// `None` when the button was not touched yet.
pub fn last() -> Option<bool> {
    std::fs::read_to_string(note()?).ok()?.trim().parse().ok()
}

/// Blocking.
pub fn remember(on: bool) {
    let Some(path) = note() else { return };
    if let Err(e) = std::fs::write(&path, on.to_string()) {
        tracing::warn!("{}: {e}", path.display());
    }
}

impl Awake {
    /// Blocking.
    pub fn hold() -> Result<Self, zbus::Error> {
        Self::over(&crate::sysbus::builder(zbus::Address::system()?)?.0.build()?)
    }

    fn over(conn: &Connection) -> Result<Self, zbus::Error> {
        let reply = conn.call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "Inhibit",
            &("idle", "hyprshell", "keep awake", "block"),
        )?;
        Ok(Self(reply.body().deserialize()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    use zbus::blocking::{MessageIterator, connection::Builder};

    /// A stand-in for logind at the other end of a socket pair.
    #[test]
    fn asks_logind_for_an_idle_lock_and_lets_go_when_dropped() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let logind = std::thread::spawn(move || {
            let guid = zbus::Guid::generate();
            let conn = Builder::async_io_unix_stream(theirs).server(guid).unwrap().p2p().build().unwrap();
            let call = MessageIterator::from(&conn).next().unwrap().unwrap();
            let asked: (String, String, String, String) = call.body().deserialize().unwrap();
            assert_eq!(call.header().member().unwrap().as_str(), "Inhibit");
            let (lock, held) = UnixStream::pair().unwrap();
            conn.reply(&call.header(), &OwnedFd::from(std::os::fd::OwnedFd::from(held))).unwrap();
            (asked, lock)
        });
        let conn = Builder::async_io_unix_stream(ours).p2p().build().unwrap();
        let awake = Awake::over(&conn).unwrap();
        let (asked, mut lock) = logind.join().unwrap();
        assert_eq!((asked.0.as_str(), asked.3.as_str()), ("idle", "block"));

        lock.set_nonblocking(true).unwrap();
        assert_eq!(lock.read(&mut [0]).unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        drop(awake);
        // A child of another test holds a copy between its fork and its exec.
        lock.set_nonblocking(false).unwrap();
        lock.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        assert_eq!(lock.read(&mut [0]).unwrap(), 0);
    }
}
