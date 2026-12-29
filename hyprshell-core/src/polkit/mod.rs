//! The polkit authentication agent as plain data: who asks for what, the
//! question PAM has, what was typed, and what a hand on the card asks for.
//! [`agent`] is the system bus, [`helper`] the conversation with PAM.
//!
//! Without an agent a program that asks for root fails without a word. With
//! one that shows nothing it hangs: an agent takes every request of the
//! session.
//!
//! polkit 128 (read in its source, tag 128):
//! - The agent registers an object path for its logind session. polkit then
//!   calls `BeginAuthentication` there and waits for the answer, for as long
//!   as it takes; `CancelAuthentication` takes a request back. Only the user
//!   `polkitd` may send on that interface (the bus's own policy), so the
//!   sender is not looked at, as in `libpolkit-agent`.
//! - The agent proves nothing itself. It hands the cookie and the name of an
//!   identity to `polkit-agent-helper-1`, which talks to PAM as root and then
//!   itself calls `AuthenticationAgentResponse2`: only root may. The agent
//!   returns from `BeginAuthentication` after the helper said `SUCCESS`, and
//!   polkit looks at what the helper told it. The error `Cancelled` means
//!   the user dismissed it, any other error that it failed.
//! - A wrong password ends the helper with `FAILURE`. The cookie stays good
//!   until the call returns, so the next try is a new helper with the same.
//!
//! `subscriptions::polkit()` hands over the [`Door`] and every [`Event`]; the
//! shell gives events to `State::polkit_take`, what a hand does to
//! `State::polkit_hand`, and the orders that come back to [`Door::obey`].
//! `ViewModel::auth` is what the shell's `permission.rs` draws: [`card`] adds
//! the motion and the shapes to what is asked here. What is typed is in no
//! view, no log and no printout.

pub mod agent;
pub mod card;
pub mod helper;

pub use agent::{AgentError, Door, Event, Events};
pub use card::{Card, AuthView};
pub use helper::Line;

use crate::little::Secret;
use crate::lock::Password;
use crate::notify::clean;
use std::collections::VecDeque;

// Longer than a card shows, short enough that no program can fill one.
const MAX_MESSAGE: usize = 300;
const MAX_ACTION: usize = 200;
const MAX_NAME: usize = 64;
const MAX_LINE: usize = 200;
/// The helper reads an answer into `PAM_MAX_RESP_SIZE`, 512 bytes, the end
/// of the line and a zero among them. A longer one would be cut in two and
/// its rest taken as the next answer.
pub const MAX_ANSWER: usize = 510;
/// So many wrong passwords and the request has failed. pam_faillock may say
/// so before.
const TRIES: u32 = 3;

/// One `BeginAuthentication`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Request {
    /// Names the request to polkit and to the helper. Never printed: who
    /// knows it could answer in the agent's place.
    pub cookie: Secret,
    /// `org.freedesktop.policykit.exec`.
    pub action: String,
    /// The action's own sentence, in the session's language.
    pub message: String,
    /// The process that wants it, by the name the kernel has for it. For
    /// `pkexec` that is the program it was started from; what would run is
    /// in the message. polkit hands an agent nothing else about it.
    pub program: Option<String>,
    /// The process that started that one.
    pub parent: Option<String>,
    /// Who may prove it. Never empty.
    pub identities: Vec<Identity>,
    /// The one to ask first: the user of this session when it is among them.
    pub first: usize,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Identity {
    pub uid: u32,
    pub name: String,
}

/// What a hand did on the card.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    /// What a key types. It goes into the field and nowhere else.
    Text(Secret),
    Backspace,
    /// Ctrl u: the field is emptied.
    Clear,
    /// Enter, or `allow`.
    Submit,
    /// Esc, or `cancel`.
    Cancel,
    /// Prove it as the next one of the identities.
    Next,
}

/// How a request ended, for polkit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The helper said yes, and has told polkit so.
    Done,
    /// Dismissed: by the user, or polkit took it back.
    Cancelled,
    /// No helper, or it gave up before it asked anything, or no tries are left.
    Failed,
}

/// What the state wants done. [`Door::obey`] does it.
#[derive(Clone, PartialEq, Debug)]
pub enum Order {
    /// Start a helper for this identity. What it says comes back as
    /// [`Event::Said`] with this `round`.
    Converse { round: u32, user: String, cookie: Secret },
    /// Write this to the helper, and to nothing else.
    Answer(Secret),
    /// End the helper, if one runs.
    Hang,
    /// Answer the `BeginAuthentication` with this cookie.
    Reply { cookie: Secret, how: Outcome },
}

/// The conversation about the first request.
#[derive(Clone, PartialEq, Debug, Default)]
struct Talk {
    chosen: usize,
    /// What PAM wants typed, without its colon. `None` until it asks, and it
    /// may never: a finger on a reader.
    prompt: Option<String>,
    typed: Password,
    /// Enter was pressed before PAM asked: the answer goes when it does.
    early: bool,
    /// The helper has an answer and is at work: the field takes nothing. Its
    /// `FAILURE` is a wrong password then, and not a helper that does not work.
    checking: bool,
    error: String,
    info: String,
    /// Wrong passwords for this request, whoever they were for.
    wrong: u32,
    /// Tries left before pam_faillock locks the account, when that is known.
    left: Option<u32>,
}

/// Every request that waits, and the conversation about the first.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Polkit {
    /// In the order they came.
    queue: VecDeque<Request>,
    talk: Talk,
    /// Counts the helpers: what an old one still says is not heard.
    round: u32,
}

/// What the card says. The rest of it is [`card`]'s.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PolkitView {
    /// The program that asks, or the one that started it. Empty when the
    /// kernel has no name for either: nothing is guessed.
    pub title: String,
    /// `from systemctl`: the one that asks, when the title is the other.
    pub from: String,
    /// The action's own sentence.
    pub want: String,
    /// The action's id.
    pub action: String,
    /// Whose password is asked for.
    pub user: String,
    /// Somebody else may prove it too: [`Hand::Next`] asks for that password.
    pub others: bool,
    /// In the empty field.
    pub placeholder: String,
    /// How many letters are in the field. The text is not here.
    pub typed: usize,
    /// The answer is being checked, or goes as soon as PAM asks.
    pub checking: bool,
    /// What went wrong last, or what PAM has to say. Empty mostly.
    pub warn: String,
    /// How many more requests wait behind this one.
    pub waiting: usize,
}

impl Polkit {
    pub fn take(&mut self, event: Event) -> Vec<Order> {
        match event {
            Event::Begin(request) => self.begin(request),
            Event::Withdrawn(cookie) => self.withdraw(&cookie),
            Event::Said(round, line) => self.said(round, line),
            Event::Left(round, left) => {
                if round == self.round {
                    self.talk.left = Some(left);
                }
                Vec::new()
            }
        }
    }

    /// The agent is gone, and every request with it.
    pub fn lost(&mut self) {
        *self = Self { round: self.round, ..Self::default() };
    }

    pub fn begin(&mut self, request: Request) -> Vec<Order> {
        if request.identities.is_empty() {
            return vec![Order::Reply { cookie: request.cookie.clone(), how: Outcome::Failed }];
        }
        self.queue.push_back(request);
        if self.queue.len() == 1 { self.start() } else { Vec::new() }
    }

    /// polkit took a request back.
    pub fn withdraw(&mut self, cookie: &Secret) -> Vec<Order> {
        match self.queue.iter().position(|r| r.cookie == *cookie) {
            Some(0) => self.finish(Outcome::Cancelled),
            Some(i) => {
                let gone = self.queue.remove(i).expect("a request at its own position");
                vec![Order::Reply { cookie: gone.cookie.clone(), how: Outcome::Cancelled }]
            }
            None => Vec::new(),
        }
    }

    /// A line of the helper of `round`.
    pub fn said(&mut self, round: u32, line: Line) -> Vec<Order> {
        if round != self.round || self.queue.is_empty() {
            return Vec::new();
        }
        match line {
            Line::Prompt { text, echo } => {
                let text = clean::text(&text, MAX_LINE).to_lowercase();
                let text = match text.trim_end_matches(':').trim_end() {
                    "" if echo => "input",
                    "" => "password",
                    named => named,
                };
                self.talk.prompt = Some(text.into());
                self.talk.checking = false;
                if self.talk.early {
                    return self.send();
                }
            }
            Line::Error(text) => self.talk.error = clean::text(&text, MAX_LINE),
            Line::Info(text) => self.talk.info = clean::text(&text, MAX_LINE),
            Line::Success => return self.finish(Outcome::Done),
            // A helper that ends before it got an answer does not work.
            Line::Failure if !self.talk.checking => return self.finish(Outcome::Failed),
            Line::Failure => {
                let talk = &mut self.talk;
                talk.wrong += 1;
                let left = TRIES.saturating_sub(talk.wrong).min(talk.left.unwrap_or(TRIES));
                if left == 0 {
                    return self.finish(Outcome::Failed);
                }
                // PAM's own words first: they say more.
                let what = match talk.error.trim_end_matches('.') {
                    "" => "wrong password",
                    own => own,
                };
                talk.error = format!("{what}, {left} {} left", if left == 1 { "try" } else { "tries" });
                return self.converse();
            }
        }
        Vec::new()
    }

    pub fn hand(&mut self, hand: Hand) -> Vec<Order> {
        let Some(request) = self.queue.front() else { return Vec::new() };
        let talk = &mut self.talk;
        let open = !talk.checking && !talk.early;
        match hand {
            Hand::Text(text) if open => {
                for letter in text.0.chars().filter(|c| !c.is_control()) {
                    // One more would be cut in two by the helper.
                    if talk.typed.expose().len() + letter.len_utf8() > MAX_ANSWER {
                        break;
                    }
                    talk.typed.push(letter.encode_utf8(&mut [0; 4]));
                    talk.error.clear();
                }
            }
            Hand::Backspace if open => talk.typed.pop(),
            Hand::Clear if open => talk.typed.wipe(),
            // `allow` over an empty field asks for the password, no more.
            Hand::Submit if open && !talk.typed.is_empty() => match talk.prompt {
                Some(_) => return self.send(),
                None => talk.early = true,
            },
            Hand::Text(_) | Hand::Backspace | Hand::Clear | Hand::Submit => {}
            Hand::Cancel => return self.finish(Outcome::Cancelled),
            Hand::Next if open && request.identities.len() > 1 => {
                talk.chosen = (talk.chosen + 1) % request.identities.len();
                talk.error.clear();
                return self.converse();
            }
            Hand::Next => {}
        }
        Vec::new()
    }

    /// `None` while nothing asks.
    pub fn view(&self) -> Option<PolkitView> {
        let request = self.queue.front()?;
        let talk = &self.talk;
        let named = |name: &Option<String>| name.as_deref().map(|n| clean::text(n, MAX_NAME).to_lowercase()).filter(|n| !n.is_empty());
        let (title, from) = match (named(&request.parent), named(&request.program)) {
            (Some(parent), Some(program)) => (parent, format!("from {program}")),
            (_, program) => (program.unwrap_or_default(), String::new()),
        };
        Some(PolkitView {
            title,
            from,
            want: clean::text(&request.message, MAX_MESSAGE).trim_end_matches('.').to_lowercase(),
            action: clean::text(&request.action, MAX_ACTION),
            user: clean::text(&request.identities[talk.chosen].name, MAX_NAME),
            others: request.identities.len() > 1,
            placeholder: talk.prompt.clone().unwrap_or_else(|| "password".into()),
            typed: talk.typed.letters(),
            checking: talk.checking || talk.early,
            warn: if talk.error.is_empty() { talk.info.clone() } else { talk.error.clone() },
            waiting: self.queue.len() - 1,
        })
    }

    /// PAM asked, and nobody has answered yet.
    #[cfg(test)]
    fn asks(&self) -> bool {
        self.talk.prompt.is_some() && !self.talk.checking
    }

    /// The answer goes to the helper, and the field is empty.
    fn send(&mut self) -> Vec<Order> {
        let talk = &mut self.talk;
        (talk.checking, talk.early) = (true, false);
        talk.error.clear();
        talk.info.clear();
        vec![Order::Answer(talk.typed.take())]
    }

    /// The first request is over. The next one starts.
    fn finish(&mut self, how: Outcome) -> Vec<Order> {
        let Some(done) = self.queue.pop_front() else { return Vec::new() };
        let mut orders = vec![Order::Hang, Order::Reply { cookie: done.cookie.clone(), how }];
        self.talk = Talk::default();
        orders.extend(self.start());
        orders
    }

    /// The first request, from the identity it names.
    fn start(&mut self) -> Vec<Order> {
        let Some(request) = self.queue.front() else { return Vec::new() };
        self.talk = Talk { chosen: request.first.min(request.identities.len() - 1), ..Talk::default() };
        self.converse()
    }

    /// A new helper for the chosen identity. The field starts empty; the
    /// error stays, it is about the last try.
    fn converse(&mut self) -> Vec<Order> {
        let Some(request) = self.queue.front() else { return Vec::new() };
        let user = request.identities[self.talk.chosen].name.clone();
        self.round = self.round.wrapping_add(1);
        let old = std::mem::take(&mut self.talk);
        self.talk = Talk { chosen: old.chosen, error: old.error, wrong: old.wrong, ..Talk::default() };
        vec![Order::Converse { round: self.round, user, cookie: request.cookie.clone() }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(text: &str) -> Secret {
        Secret(text.into())
    }

    fn request(cookie: &str) -> Request {
        Request {
            cookie: secret(cookie),
            action: "org.freedesktop.policykit.exec".into(),
            message: "Authentication is needed to run `/usr/bin/true' as the super user.".into(),
            identities: vec![Identity { uid: 0, name: "root".into() }, Identity { uid: 1000, name: "ada".into() }],
            first: 1,
            ..Request::default()
        }
    }

    fn converse(round: u32, user: &str, cookie: &str) -> Order {
        Order::Converse { round, user: user.into(), cookie: secret(cookie) }
    }

    fn reply(cookie: &str, how: Outcome) -> Order {
        Order::Reply { cookie: secret(cookie), how }
    }

    fn password() -> Line {
        Line::Prompt { text: "Password: ".into(), echo: false }
    }

    /// One request, asked for its password.
    fn asked() -> Polkit {
        let mut p = Polkit::default();
        assert_eq!(p.begin(request("c1")), [converse(1, "ada", "c1")]);
        assert_eq!(p.said(1, password()), []);
        p
    }

    fn text(text: &str) -> Hand {
        Hand::Text(secret(text))
    }

    /// Type and send, as fast as a hand can.
    fn send(p: &mut Polkit, text: &str) {
        p.hand(Hand::Text(secret(text)));
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret(text))]);
    }

    #[test]
    fn a_request_starts_a_helper_for_the_user_of_the_session_and_says_who_wants_what() {
        let mut p = Polkit::default();
        assert_eq!(p.view(), None);
        assert_eq!(p.begin(Request { program: Some("systemctl".into()), parent: Some("Kitty".into()), ..request("c1") }), [converse(1, "ada", "c1")]);
        let v = p.view().unwrap();
        assert_eq!((v.title.as_str(), v.from.as_str()), ("kitty", "from systemctl"));
        assert_eq!(v.want, "authentication is needed to run `/usr/bin/true' as the super user");
        assert_eq!((v.action.as_str(), v.user.as_str(), v.others), ("org.freedesktop.policykit.exec", "ada", true));
        assert_eq!((v.placeholder.as_str(), v.typed, v.checking, v.waiting, v.warn.as_str()), ("password", 0, false, 0, ""));
    }

    #[test]
    fn a_name_the_kernel_does_not_have_is_left_out_and_never_guessed() {
        let names = |program: Option<&str>, parent: Option<&str>| {
            let mut p = Polkit::default();
            p.begin(Request { program: program.map(String::from), parent: parent.map(String::from), ..request("c1") });
            p.view().map(|v| (v.title, v.from)).unwrap()
        };
        assert_eq!(names(Some("pkexec"), None), ("pkexec".into(), String::new()));
        assert_eq!(names(Some("pkexec"), Some(" ")), ("pkexec".into(), String::new()));
        assert_eq!(names(None, None), (String::new(), String::new()));
    }

    #[test]
    fn the_field_says_what_pam_asks_for() {
        let asks = |text: &str, echo| {
            let mut p = asked();
            p.said(1, Line::Prompt { text: text.into(), echo });
            p.view().unwrap().placeholder
        };
        assert_eq!(asks("Password: ", false), "password");
        assert_eq!(asks("One-time code:", true), "one-time code");
        // PAM may name nothing.
        assert_eq!((asks(" ", true), asks("", false)), ("input".into(), "password".into()));
    }

    #[test]
    fn the_typed_text_is_in_no_view_and_in_no_printout() {
        let mut p = asked();
        assert_eq!(p.hand(text("hunter")), []);
        assert_eq!(p.hand(text("2")), []);
        let v = p.view().unwrap();
        assert_eq!((v.typed, v.checking), (7, false));
        let sent = p.clone();
        let orders = p.hand(Hand::Submit);
        assert_eq!(orders, [Order::Answer(secret("hunter2"))]);
        let printed = format!("{sent:?} {p:?} {v:?} {:?} {orders:?} {:?}", text("hunter2"), Event::Begin(request("c1")));
        for hidden in ["hunter", "c1"] {
            assert!(!printed.contains(hidden), "{printed}");
        }
        // Nor is it in a copy of the state.
        assert_eq!(sent.view().unwrap().typed, 0);
    }

    #[test]
    fn backspace_takes_a_letter_and_clear_all_of_them() {
        let mut p = asked();
        p.hand(text("aé"));
        p.hand(Hand::Backspace);
        assert_eq!(p.view().unwrap().typed, 1);
        p.hand(text("b"));
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret("ab"))]);
        let mut p = asked();
        p.hand(Hand::Backspace);
        p.hand(text("abc"));
        p.hand(Hand::Clear);
        assert_eq!(p.view().unwrap().typed, 0);
    }

    #[test]
    fn an_answer_goes_once_and_nothing_is_typed_while_it_is_checked() {
        let mut p = asked();
        // Nothing to send: `allow` and enter do nothing.
        assert_eq!(p.hand(Hand::Submit), []);
        assert!(!p.view().unwrap().checking);
        send(&mut p, "hunter2");
        assert_eq!((p.view().unwrap().typed, p.view().unwrap().checking), (0, true));
        assert_eq!((p.hand(text("x")), p.hand(Hand::Submit)), (vec![], vec![]));
        assert_eq!(p.view().unwrap().typed, 0);
    }

    #[test]
    fn what_is_typed_before_pam_asks_is_kept_and_enter_waits_for_the_question() {
        let mut p = Polkit::default();
        p.begin(request("c1"));
        p.hand(text("ear"));
        assert_eq!(p.said(1, password()), []);
        p.hand(text("ly"));
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret("early"))]);

        let mut p = Polkit::default();
        p.begin(request("c1"));
        p.hand(text("early"));
        assert_eq!(p.hand(Hand::Submit), []);
        assert!(p.view().unwrap().checking);
        p.hand(text("x"));
        assert_eq!(p.said(1, password()), [Order::Answer(secret("early"))]);
        assert_eq!(p.said(1, Line::Success), [Order::Hang, reply("c1", Outcome::Done)]);
    }

    #[test]
    fn an_answer_is_one_line_that_fits_pam() {
        let mut p = asked();
        p.hand(text("a\nb\r\0c"));
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret("abc"))]);
        let mut p = asked();
        p.hand(text(&"x".repeat(MAX_ANSWER + 1)));
        p.hand(text("é"));
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret(&"x".repeat(MAX_ANSWER)))]);
    }

    #[test]
    fn success_answers_polkit_and_the_card_goes() {
        let mut p = asked();
        send(&mut p, "right");
        assert_eq!(p.said(1, Line::Success), [Order::Hang, reply("c1", Outcome::Done)]);
        assert_eq!(p.view(), None);
    }

    #[test]
    fn a_wrong_password_counts_the_tries_and_asks_again_with_a_new_helper() {
        let mut p = asked();
        send(&mut p, "wrong");
        assert_eq!(p.said(1, Line::Failure), [converse(2, "ada", "c1")]);
        let v = p.view().unwrap();
        assert_eq!((v.warn.as_str(), v.checking), ("wrong password, 2 tries left", false));
        // What the old helper still says is not heard.
        assert_eq!(p.said(1, Line::Success), []);
        p.said(2, password());
        assert_eq!(p.view().unwrap().warn, "wrong password, 2 tries left");
        // The first letter of the next try takes it away.
        p.hand(text("w"));
        assert_eq!(p.view().unwrap().warn, "");
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret("w"))]);
        p.said(2, Line::Failure);
        assert_eq!(p.view().unwrap().warn, "wrong password, 1 try left");
        // After the last one the card goes and the program hears no.
        p.said(3, password());
        send(&mut p, "wrong");
        assert_eq!(p.said(3, Line::Failure), [Order::Hang, reply("c1", Outcome::Failed)]);
        assert_eq!(p.view(), None);
        // The next request has its own three.
        assert_eq!(p.begin(request("c2")), [converse(4, "ada", "c2")]);
        p.said(4, password());
        send(&mut p, "wrong");
        p.said(4, Line::Failure);
        assert_eq!(p.view().unwrap().warn, "wrong password, 2 tries left");
    }

    #[test]
    fn faillock_knows_of_tries_that_were_not_made_here() {
        let mut p = asked();
        send(&mut p, "wrong");
        p.take(Event::Left(7, 0));
        p.take(Event::Left(1, 1));
        p.said(1, Line::Failure);
        assert_eq!(p.view().unwrap().warn, "wrong password, 1 try left");
        p.said(2, password());
        send(&mut p, "wrong");
        p.take(Event::Left(2, 0));
        assert_eq!(p.said(2, Line::Failure), [Order::Hang, reply("c1", Outcome::Failed)]);
    }

    #[test]
    fn what_pam_says_is_shown_and_its_own_error_wins_over_ours() {
        let mut p = asked();
        p.said(1, Line::Info("Place your finger on the reader".into()));
        assert_eq!(p.view().unwrap().warn, "Place your finger on the reader");
        send(&mut p, "x");
        assert_eq!(p.view().unwrap().warn, "");
        p.said(1, Line::Error("The password has expired.".into()));
        p.said(1, Line::Failure);
        assert_eq!(p.view().unwrap().warn, "The password has expired, 2 tries left");
    }

    #[test]
    fn a_helper_that_ends_before_it_got_an_answer_is_not_tried_again() {
        let mut p = Polkit::default();
        p.begin(request("c1"));
        assert_eq!(p.said(1, Line::Failure), [Order::Hang, reply("c1", Outcome::Failed)]);
        assert_eq!(p.view(), None);
        let mut p = asked();
        assert_eq!(p.said(1, Line::Failure), [Order::Hang, reply("c1", Outcome::Failed)]);
    }

    #[test]
    fn cancel_dismisses_the_request() {
        let mut p = asked();
        p.hand(text("half"));
        assert_eq!(p.hand(Hand::Cancel), [Order::Hang, reply("c1", Outcome::Cancelled)]);
        assert_eq!(p.view(), None);
        assert_eq!(p.hand(Hand::Cancel), []);
    }

    #[test]
    fn requests_wait_in_line_and_each_gets_its_own_conversation() {
        let mut p = asked();
        p.hand(text("first"));
        assert_eq!(p.begin(request("c2")), []);
        assert_eq!(p.begin(Request { first: 0, ..request("c3") }), []);
        assert_eq!((p.view().unwrap().waiting, p.view().unwrap().typed), (2, 5));
        // The next one starts clean, with its own identity.
        assert_eq!(p.hand(Hand::Cancel), [Order::Hang, reply("c1", Outcome::Cancelled), converse(2, "ada", "c2")]);
        let v = p.view().unwrap();
        assert_eq!((v.waiting, v.typed, v.checking), (1, 0, false));
        p.said(2, password());
        send(&mut p, "right");
        assert_eq!(p.said(2, Line::Success), [Order::Hang, reply("c2", Outcome::Done), converse(3, "root", "c3")]);
        assert_eq!(p.view().unwrap().user, "root");
    }

    #[test]
    fn polkit_takes_back_the_one_on_screen_or_one_that_waits() {
        let mut p = asked();
        p.begin(request("c2"));
        p.begin(request("c3"));
        // One that waits: the helper of the first goes on.
        assert_eq!(p.withdraw(&secret("c2")), [reply("c2", Outcome::Cancelled)]);
        assert_eq!(p.view().unwrap().waiting, 1);
        assert_eq!(p.withdraw(&secret("c1")), [Order::Hang, reply("c1", Outcome::Cancelled), converse(2, "ada", "c3")]);
        assert_eq!(p.withdraw(&secret("nobody")), []);
        assert_eq!(p.take(Event::Withdrawn(secret("c3"))), [Order::Hang, reply("c3", Outcome::Cancelled)]);
        assert_eq!(p.view(), None);
    }

    #[test]
    fn another_identity_is_another_helper_and_an_empty_field() {
        let mut p = asked();
        p.hand(text("mine"));
        assert_eq!(p.hand(Hand::Next), [converse(2, "root", "c1")]);
        let v = p.view().unwrap();
        assert_eq!((v.user.as_str(), v.typed), ("root", 0));
        // A wrong password asks the same identity again.
        p.said(2, password());
        send(&mut p, "wrong");
        assert_eq!(p.said(2, Line::Failure), [converse(3, "root", "c1")]);
        // Round at the end, and the tries go on counting.
        assert_eq!(p.hand(Hand::Next), [converse(4, "ada", "c1")]);
        p.said(4, password());
        send(&mut p, "wrong");
        p.said(4, Line::Failure);
        assert_eq!(p.view().unwrap().warn, "wrong password, 1 try left");
        // With one identity there is no other.
        let mut p = Polkit::default();
        p.begin(Request { identities: vec![Identity { uid: 0, name: "root".into() }], ..request("c1") });
        assert_eq!(p.hand(Hand::Next), []);
        assert!(!p.view().unwrap().others);
    }

    #[test]
    fn nobody_else_is_asked_while_a_password_is_checked() {
        let mut p = asked();
        send(&mut p, "right");
        assert_eq!(p.hand(Hand::Next), []);
        assert_eq!(p.said(1, Line::Success), [Order::Hang, reply("c1", Outcome::Done)]);
    }

    #[test]
    fn a_lost_agent_takes_every_request_and_old_helpers_stay_unheard() {
        let mut p = asked();
        p.begin(request("c2"));
        p.lost();
        assert_eq!(p.view(), None);
        assert_eq!(p.begin(request("c3")), [converse(2, "ada", "c3")]);
        assert_eq!(p.said(1, Line::Success), []);
    }
}
