//! The real check: PAM, through `nonstick`. One transaction per password, on
//! a thread that may block. Only `pam_authenticate` is called: the service
//! (`hyprlock` by default) has an `auth` stack and nothing else.
//!
//! No test, bench or probe may ever reach this: three failures lock the
//! account (pam_faillock). A build with the stand-in does not compile it.

use hyprshell_core::lock::auth::{Outcome, verdict};
use hyprshell_core::lock::{Authenticator, Password, Verdict, faillock::{self, Record}};
use nonstick::{AuthnFlags, ConversationAdapter, ErrorCode, Transaction, TransactionBuilder};
use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Pam {
    pub service: String,
    pub user: String,
}

/// What the lock says to PAM's modules: the password, once, to the first
/// that asks for something hidden. Anything else it cannot give: a second
/// secret, a name, a choice. That ends the transaction as a failure of the
/// check, never as a success.
struct Talk<'a> {
    password: &'a Password,
    given: Cell<bool>,
}

impl ConversationAdapter for Talk<'_> {
    fn prompt(&self, _request: impl AsRef<OsStr>) -> nonstick::Result<OsString> {
        Err(ErrorCode::ConversationError)
    }

    fn masked_prompt(&self, _request: impl AsRef<OsStr>) -> nonstick::Result<OsString> {
        match self.given.replace(true) {
            true => Err(ErrorCode::ConversationError),
            // shortcut: this copy is nonstick's and libpam's to free, and it
            // is not overwritten by them; own bindings could, if that matters.
            false => Ok(OsString::from(self.password.expose())),
        }
    }

    // What a module says (pam_faillock: how long the account stays locked;
    // pam_fprintd: where to put the finger) has no place on the screen.
    fn error_msg(&self, message: impl AsRef<OsStr>) {
        tracing::debug!("pam: {}", message.as_ref().to_string_lossy());
    }

    fn info_msg(&self, message: impl AsRef<OsStr>) {
        tracing::debug!("pam: {}", message.as_ref().to_string_lossy());
    }
}

impl Pam {
    fn ask(&self, password: &Password) -> Outcome {
        let talk = Talk { password, given: Cell::new(false) };
        let transaction = TransactionBuilder::new_with_service(&self.service).username(&self.user).build(talk.into_conversation());
        let answer = transaction.and_then(|mut t| t.authenticate(AuthnFlags::empty()));
        match answer {
            Ok(()) => Outcome::Success,
            Err(ErrorCode::AuthenticationError) => Outcome::AuthError,
            Err(ErrorCode::MaxTries) => Outcome::MaxTries,
            Err(e) => {
                tracing::error!("lock: pam could not check the password: {e}");
                Outcome::Broken
            }
        }
    }
}

impl Authenticator for Pam {
    fn check(&self, password: Password) -> Verdict {
        let outcome = self.ask(&password);
        // Overwritten here, before anything else is looked at.
        drop(password);
        // PAM answers a wrong password and a locked account alike; faillock's
        // own record tells them apart.
        let (rules, tally) = faillock::read(&self.user);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        verdict(outcome, &rules, &tally, now)
    }

    fn record(&self) -> Option<Record> {
        Some(Record::of(&self.user))
    }
}
