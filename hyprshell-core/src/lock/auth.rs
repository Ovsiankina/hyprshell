//! Who says whether the password is right. The lock never decides that
//! itself: it hands the password to an [`Authenticator`] on a thread that may
//! block, and acts on its [`Verdict`]. The shell's is PAM; every test and the
//! bench give another one.

use super::faillock::{Record, Rules, Tally};
use crate::little::Secret;

/// The typed password. It is not printed, not cloned, never grows into a new
/// buffer, and is overwritten when it goes.
#[derive(PartialEq)]
pub struct Password(Secret);

impl Password {
    /// Bytes it can hold. A letter that does not fit is not taken.
    pub const ROOM: usize = 512;

    pub fn push(&mut self, text: &str) -> bool {
        let fits = self.0.0.len() + text.len() <= Self::ROOM;
        if fits {
            self.0.0.push_str(text);
        }
        fits
    }

    /// Takes the last letter away and overwrites where it stood.
    pub fn pop(&mut self) {
        let end = self.0.0.len();
        if self.0.0.pop().is_some() {
            let start = self.0.0.len();
            // SAFETY: the bytes lie inside the buffer, behind its length.
            unsafe { zero(self.0.0.as_mut_vec().as_mut_ptr().add(start), end - start) };
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.0.is_empty()
    }

    /// How many letters.
    pub fn letters(&self) -> usize {
        self.0.0.chars().count()
    }

    /// The whole of it, for the one it is sent to. The field is empty then.
    pub fn take(&mut self) -> Secret {
        std::mem::replace(&mut self.0, room())
    }

    /// For the authenticator alone.
    pub fn expose(&self) -> &str {
        &self.0.0
    }

    pub fn wipe(&mut self) {
        self.0.wipe();
    }

    #[cfg(test)]
    pub(super) fn buffer(&self) -> *const u8 {
        self.0.0.as_ptr()
    }
}

/// Volatile, so that the compiler does not drop a write nobody reads.
unsafe fn zero(at: *mut u8, len: usize) {
    for i in 0..len {
        unsafe { std::ptr::write_volatile(at.add(i), 0) };
    }
}

impl Secret {
    /// Overwrites it: the letters do not stay behind in memory.
    pub fn wipe(&mut self) {
        // SAFETY: zeros are UTF-8, and the bytes are the string's own.
        unsafe { zero(self.0.as_mut_vec().as_mut_ptr(), self.0.len()) };
        self.0.clear();
    }
}

impl Default for Password {
    fn default() -> Self {
        Password(room())
    }
}

fn room() -> Secret {
    Secret(String::with_capacity(Password::ROOM))
}

impl Drop for Password {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Password")
    }
}

/// What came of one check.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// The only one that unlocks.
    Right,
    /// `left`: tries before the account is locked, when that is known.
    Wrong { left: Option<u32> },
    /// The account takes no password, right or wrong, for `secs`; `None` when
    /// nobody knows for how long.
    LockedOut { secs: Option<u64> },
    /// The check itself failed. Not the user's fault, and not a success.
    Failed,
}

/// Checks a password. `check` may block for as long as it likes; it is called
/// off the UI thread, one call at a time, and drops the password when done.
pub trait Authenticator: Send + Sync {
    fn check(&self, password: Password) -> Verdict;

    /// Where the failures are counted, if they are: while they block the
    /// account this file is watched, and the countdown ends with them.
    fn record(&self) -> Option<Record> {
        None
    }
}

/// What PAM answered, as far as the lock tells answers apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// `PAM_SUCCESS`.
    Success,
    /// `PAM_AUTH_ERR`, and whatever else means "not with this password".
    AuthError,
    /// `PAM_MAXTRIES`.
    MaxTries,
    /// Anything that is no answer about the password: a missing service, a
    /// module that failed, one that asked for something the lock cannot give.
    Broken,
}

/// PAM's answer and faillock's record after it, as a verdict. `now` is in
/// seconds since 1970, as the record's times are.
pub fn verdict(outcome: Outcome, rules: &Rules, tally: &Tally, now: u64) -> Verdict {
    let max = outcome == Outcome::MaxTries;
    match outcome {
        Outcome::Success => Verdict::Right,
        Outcome::Broken => Verdict::Failed,
        Outcome::AuthError | Outcome::MaxTries => {
            let locked = rules.deny > 0 && tally.failures >= rules.deny;
            let opens = tally.latest.saturating_add(rules.unlock_time);
            match locked {
                true if rules.unlock_time == 0 => Verdict::LockedOut { secs: None },
                true if opens > now => Verdict::LockedOut { secs: Some(opens - now) },
                // No record, or one whose lock-out is over: faillock starts
                // counting anew, and how far it is cannot be read yet.
                _ if max => Verdict::LockedOut { secs: None },
                true => Verdict::Wrong { left: None },
                false => Verdict::Wrong { left: (tally.failures > 0 && rules.deny > 0).then(|| rules.deny - tally.failures) },
            }
        }
    }
}
