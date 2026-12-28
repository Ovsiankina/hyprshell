//! The polkit authentication agent as plain data: who asks for what, the
//! question PAM has, what was typed, and what a hand on the card asks for.
//! [`agent`] is the system bus, [`helper`] the conversation with PAM.
//!
//! Without an agent a program that asks for root fails without a word. With
//! one that shows nothing it hangs: an agent takes every request of the
//! session. So the shell is none until a card draws [`PolkitView`]:
//! `view::answers_polkit` says whether it registers, and says no.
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
//! To wire the card: `subscriptions::polkit()` hands over the [`Door`] and
//! every [`Event`]; the shell gives events to [`Polkit::take`] and the orders
//! that come back to [`Door::obey`]. A widget draws `ViewModel::auth`, takes
//! the text of its field from [`Polkit::typed`] (it is in no view), and sends
//! a [`Hand`] as `Message::PolkitHand`.

pub mod agent;
pub mod helper;

pub use agent::{AgentError, Door, Event, Events};
pub use helper::Line;

use crate::little::Secret;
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
    /// The action's icon name; empty when it has none.
    pub icon: String,
    /// The process that wants it, by the name the kernel has for it. For
    /// `pkexec` that is the program it was started from; what would run is
    /// in the message. polkit hands an agent nothing else about it.
    pub program: Option<String>,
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

/// What PAM wants typed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Prompt {
    /// Without its colon. `password` or `input` when PAM named nothing.
    pub text: String,
    /// The answer may be shown while it is typed.
    pub echo: bool,
}

/// What a hand did on the card.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    /// The whole text of the field, after every key.
    Type(Secret),
    /// Enter, or the button.
    Submit,
    /// Esc, or the button.
    Cancel,
    /// Prove it as this one of the identities.
    Choose(usize),
}

/// How a request ended, for polkit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The helper said yes, and has told polkit so.
    Done,
    /// Dismissed: by the user, or polkit took it back.
    Cancelled,
    /// No helper, or it gave up before it asked anything.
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
    prompt: Option<Prompt>,
    typed: Secret,
    edit: u32,
    error: String,
    info: String,
    busy: bool,
    /// The helper of this round got an answer: its `FAILURE` is a wrong
    /// password and not a helper that does not work.
    answered: bool,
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

/// The card. `None` in `ViewModel::auth` while nothing asks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PolkitView {
    pub message: String,
    pub action: String,
    pub icon: String,
    pub program: Option<String>,
    /// The names to choose from, one or more.
    pub identities: Vec<String>,
    pub chosen: usize,
    /// `None` until PAM asks, and it may never: a finger on a reader.
    pub prompt: Option<Prompt>,
    /// How many characters are in the field. The text is not here.
    pub typed: usize,
    /// Another number after every change of the field.
    pub edit: u32,
    /// What went wrong last; empty when nothing did.
    pub error: String,
    /// What PAM has to say; empty mostly.
    pub info: String,
    /// The helper is at work: the field takes nothing.
    pub busy: bool,
    /// How many more requests wait behind this one.
    pub waiting: usize,
}

impl Polkit {
    pub fn take(&mut self, event: Event) -> Vec<Order> {
        match event {
            Event::Begin(request) => self.begin(request),
            Event::Withdrawn(cookie) => self.withdraw(&cookie),
            Event::Said(round, line) => self.said(round, line),
        }
    }

    /// The text of the field. For the field alone: it may be a password.
    pub fn typed(&self) -> &str {
        &self.talk.typed.0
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
                let text = clean::text(&text, MAX_LINE);
                let text = match text.trim_end_matches(':').trim_end() {
                    "" if echo => "input",
                    "" => "password",
                    named => named,
                };
                self.talk.prompt = Some(Prompt { text: text.into(), echo });
                self.talk.busy = false;
                self.field(Secret::default());
            }
            Line::Error(text) => self.talk.error = clean::text(&text, MAX_LINE),
            Line::Info(text) => self.talk.info = clean::text(&text, MAX_LINE),
            Line::Success => return self.finish(Outcome::Done),
            // As polkit's own agents do: the same question again, for as long
            // as the user likes. Counting tries is PAM's part (faillock).
            Line::Failure if self.talk.answered => {
                if self.talk.error.is_empty() {
                    self.talk.error = "authentication failed".into();
                }
                return self.converse();
            }
            Line::Failure => return self.finish(Outcome::Failed),
        }
        Vec::new()
    }

    pub fn hand(&mut self, hand: Hand) -> Vec<Order> {
        let Some(request) = self.queue.front() else { return Vec::new() };
        let open = self.talk.prompt.is_some() && !self.talk.busy;
        match hand {
            Hand::Type(mut text) if open => {
                text.0.retain(|c| !matches!(c, '\n' | '\r' | '\0'));
                if text.0.len() <= MAX_ANSWER {
                    self.field(text);
                }
            }
            Hand::Submit if open => {
                let talk = &mut self.talk;
                (talk.busy, talk.answered) = (true, true);
                talk.error.clear();
                talk.info.clear();
                let answer = std::mem::take(&mut talk.typed);
                talk.edit = talk.edit.wrapping_add(1);
                return vec![Order::Answer(answer)];
            }
            Hand::Type(_) | Hand::Submit => {}
            Hand::Cancel => return self.finish(Outcome::Cancelled),
            Hand::Choose(i) => {
                if i != self.talk.chosen && i < request.identities.len() {
                    self.talk.chosen = i;
                    self.talk.error.clear();
                    return self.converse();
                }
            }
        }
        Vec::new()
    }

    pub fn view(&self) -> Option<PolkitView> {
        let request = self.queue.front()?;
        let talk = &self.talk;
        Some(PolkitView {
            message: clean::text(&request.message, MAX_MESSAGE).trim_end_matches('.').into(),
            action: clean::text(&request.action, MAX_ACTION),
            icon: clean::text(&request.icon, MAX_NAME),
            program: request.program.as_ref().map(|p| clean::text(p, MAX_NAME)),
            identities: request.identities.iter().map(|i| clean::text(&i.name, MAX_NAME)).collect(),
            chosen: talk.chosen,
            prompt: talk.prompt.clone(),
            typed: talk.typed.0.chars().count(),
            edit: talk.edit,
            error: talk.error.clone(),
            info: talk.info.clone(),
            busy: talk.busy,
            waiting: self.queue.len() - 1,
        })
    }

    /// Put this into the field.
    fn field(&mut self, text: Secret) {
        self.talk.typed = text;
        self.talk.edit = self.talk.edit.wrapping_add(1);
    }

    /// The first request is over. The next one starts.
    fn finish(&mut self, how: Outcome) -> Vec<Order> {
        let Some(done) = self.queue.pop_front() else { return Vec::new() };
        let mut orders = vec![Order::Hang, Order::Reply { cookie: done.cookie.clone(), how }];
        self.talk.error.clear();
        orders.extend(self.start());
        orders
    }

    /// The first request, from the identity it names.
    fn start(&mut self) -> Vec<Order> {
        let Some(request) = self.queue.front() else {
            self.talk = Talk { edit: self.talk.edit.wrapping_add(1), ..Talk::default() };
            return Vec::new();
        };
        self.talk.chosen = request.first.min(request.identities.len() - 1);
        self.converse()
    }

    /// A new helper for the chosen identity. The field starts empty; the
    /// error stays, it is about the last try.
    fn converse(&mut self) -> Vec<Order> {
        let Some(request) = self.queue.front() else { return Vec::new() };
        let user = request.identities[self.talk.chosen].name.clone();
        self.round = self.round.wrapping_add(1);
        self.talk = Talk {
            chosen: self.talk.chosen,
            error: std::mem::take(&mut self.talk.error),
            edit: self.talk.edit.wrapping_add(1),
            busy: true,
            ..Talk::default()
        };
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

    #[test]
    fn a_request_starts_a_helper_for_the_user_of_the_session_and_shows_a_card() {
        let mut p = Polkit::default();
        assert_eq!(p.view(), None);
        assert_eq!(p.begin(request("c1")), [converse(1, "ada", "c1")]);
        let v = p.view().unwrap();
        assert_eq!(v.message, "Authentication is needed to run `/usr/bin/true' as the super user");
        assert_eq!((v.action.as_str(), v.identities.join(" "), v.chosen), ("org.freedesktop.policykit.exec", "root ada".into(), 1));
        // Nothing to type into before PAM asks.
        assert_eq!((v.prompt, v.busy, v.waiting), (None, true, 0));
    }

    #[test]
    fn a_prompt_opens_the_field_and_says_whether_it_echoes() {
        let p = asked();
        let v = p.view().unwrap();
        assert_eq!(v.prompt, Some(Prompt { text: "Password".into(), echo: false }));
        assert!(!v.busy);
        let mut p = asked();
        p.said(1, Line::Prompt { text: "One-time code:".into(), echo: true });
        assert_eq!(p.view().unwrap().prompt, Some(Prompt { text: "One-time code".into(), echo: true }));
        // PAM may name nothing.
        p.said(1, Line::Prompt { text: " ".into(), echo: true });
        assert_eq!(p.view().unwrap().prompt.unwrap().text, "input");
        p.said(1, Line::Prompt { text: String::new(), echo: false });
        assert_eq!(p.view().unwrap().prompt.unwrap().text, "password");
    }

    #[test]
    fn the_typed_text_is_in_no_view_and_in_no_printout() {
        let mut p = asked();
        assert_eq!(p.hand(Hand::Type(secret("hunter2"))), []);
        assert_eq!(p.typed(), "hunter2");
        let v = p.view().unwrap();
        assert_eq!((v.typed, v.edit), (7, 3));
        let printed = format!("{p:?} {v:?} {:?} {:?}", Hand::Type(secret("hunter2")), p.clone().hand(Hand::Submit));
        assert!(!printed.contains("hunter2"), "{printed}");
        assert!(!printed.contains("c1"), "{printed}");
        // The same length, another text: the field is drawn again.
        p.hand(Hand::Type(secret("hunter3")));
        assert_eq!((p.view().unwrap().typed, p.view().unwrap().edit), (7, 4));
    }

    #[test]
    fn submit_writes_the_answer_once_and_empties_the_field() {
        let mut p = asked();
        p.hand(Hand::Type(secret("hunter2")));
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret("hunter2"))]);
        let v = p.view().unwrap();
        assert_eq!((p.typed(), v.typed, v.busy), ("", 0, true));
        // The helper is at work: no second answer, and no typing.
        assert_eq!(p.hand(Hand::Submit), []);
        assert_eq!(p.hand(Hand::Type(secret("x"))), []);
        assert_eq!(p.typed(), "");
    }

    #[test]
    fn nothing_is_typed_or_sent_before_pam_asks() {
        let mut p = Polkit::default();
        p.begin(request("c1"));
        assert_eq!(p.hand(Hand::Type(secret("early"))), []);
        assert_eq!(p.hand(Hand::Submit), []);
        assert_eq!(p.typed(), "");
    }

    #[test]
    fn an_answer_is_one_line_that_fits_pam() {
        let mut p = asked();
        p.hand(Hand::Type(secret("a\nb\r\0c")));
        assert_eq!(p.typed(), "abc");
        p.hand(Hand::Type(secret(&"x".repeat(MAX_ANSWER))));
        assert_eq!(p.typed().len(), MAX_ANSWER);
        // One more would be cut in two by the helper: the key is not taken.
        p.hand(Hand::Type(secret(&"y".repeat(MAX_ANSWER + 1))));
        assert_eq!(p.typed(), "x".repeat(MAX_ANSWER));
    }

    #[test]
    fn success_answers_polkit_and_the_card_goes() {
        let mut p = asked();
        p.hand(Hand::Submit);
        assert_eq!(p.said(1, Line::Success), [Order::Hang, reply("c1", Outcome::Done)]);
        assert_eq!(p.view(), None);
    }

    #[test]
    fn a_wrong_password_says_so_and_asks_again_with_a_new_helper() {
        let mut p = asked();
        p.hand(Hand::Type(secret("wrong")));
        p.hand(Hand::Submit);
        assert_eq!(p.said(1, Line::Failure), [converse(2, "ada", "c1")]);
        let v = p.view().unwrap();
        assert_eq!((v.error.as_str(), v.prompt.clone(), v.busy), ("authentication failed", None, true));
        // What the old helper still says is not heard.
        assert_eq!(p.said(1, Line::Success), []);
        p.said(2, password());
        p.hand(Hand::Type(secret("right")));
        // The error stays until the next try is sent.
        assert_eq!(p.view().unwrap().error, "authentication failed");
        assert_eq!(p.hand(Hand::Submit), [Order::Answer(secret("right"))]);
        assert_eq!(p.view().unwrap().error, "");
        assert_eq!(p.said(2, Line::Success), [Order::Hang, reply("c1", Outcome::Done)]);
    }

    #[test]
    fn what_pam_says_is_shown_and_its_own_error_wins_over_ours() {
        let mut p = asked();
        p.said(1, Line::Info("Place your finger on the reader".into()));
        assert_eq!(p.view().unwrap().info, "Place your finger on the reader");
        p.hand(Hand::Submit);
        assert_eq!(p.view().unwrap().info, "");
        p.said(1, Line::Error("The account is locked due to 3 failed logins.\n(10 minutes left to unlock)".into()));
        p.said(1, Line::Failure);
        assert_eq!(p.view().unwrap().error, "The account is locked due to 3 failed logins. (10 minutes left to unlock)");
    }

    #[test]
    fn a_helper_that_ends_before_it_asked_anything_is_not_tried_again() {
        let mut p = Polkit::default();
        p.begin(request("c1"));
        assert_eq!(p.said(1, Line::Failure), [Order::Hang, reply("c1", Outcome::Failed)]);
        assert_eq!(p.view(), None);
        // Nor one that asked and got no answer: it died.
        let mut p = asked();
        assert_eq!(p.said(1, Line::Failure), [Order::Hang, reply("c1", Outcome::Failed)]);
    }

    #[test]
    fn cancel_dismisses_the_request() {
        let mut p = asked();
        p.hand(Hand::Type(secret("half")));
        assert_eq!(p.hand(Hand::Cancel), [Order::Hang, reply("c1", Outcome::Cancelled)]);
        assert_eq!((p.view(), p.typed()), (None, ""));
        assert_eq!(p.hand(Hand::Cancel), []);
    }

    #[test]
    fn requests_wait_in_line_and_each_gets_its_own_conversation() {
        let mut p = asked();
        p.hand(Hand::Type(secret("for the first")));
        assert_eq!(p.begin(request("c2")), []);
        assert_eq!(p.begin(Request { first: 0, ..request("c3") }), []);
        assert_eq!((p.view().unwrap().waiting, p.typed()), (2, "for the first"));
        // The next one starts clean, with its own identity.
        assert_eq!(p.hand(Hand::Cancel), [Order::Hang, reply("c1", Outcome::Cancelled), converse(2, "ada", "c2")]);
        let v = p.view().unwrap();
        assert_eq!((v.waiting, v.typed, v.busy, v.prompt), (1, 0, true, None));
        p.said(2, password());
        p.hand(Hand::Submit);
        assert_eq!(p.said(2, Line::Success), [Order::Hang, reply("c2", Outcome::Done), converse(3, "root", "c3")]);
        assert_eq!(p.view().unwrap().chosen, 0);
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
    fn another_identity_is_another_helper() {
        let mut p = asked();
        p.hand(Hand::Type(secret("mine")));
        assert_eq!(p.hand(Hand::Choose(0)), [converse(2, "root", "c1")]);
        let v = p.view().unwrap();
        assert_eq!((v.chosen, v.typed, v.prompt, v.busy), (0, 0, None, true));
        // The one that is chosen already, and one that is not there.
        assert_eq!(p.hand(Hand::Choose(0)), []);
        assert_eq!(p.hand(Hand::Choose(2)), []);
        // A wrong password asks the same identity again.
        p.said(2, password());
        p.hand(Hand::Submit);
        assert_eq!(p.said(2, Line::Failure), [converse(3, "root", "c1")]);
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
