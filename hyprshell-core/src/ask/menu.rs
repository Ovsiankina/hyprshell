//! What a hand does on the ask panel ([`Hand`]), and the lists that lie over
//! it: the kept chats, the models, how long claude thinks, the tools. One at
//! a time. [`Over`] is its way in and out.

use super::chats::Group;
use super::{Approve, Ask, EFFORTS, Entry, Installed, Job, NOBODY, Picture, QUESTIONS, Settings, Tool, Verdict, Who, md};
use crate::config::Config;
use crate::motion::{FAST, OUT, Pace, Tween};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List {
    Chats,
    Models,
    /// Pages of the models' list.
    Efforts,
    More,
    Tools,
    /// While a `/` is typed: the field keeps the keyboard.
    Commands,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Menu {
    pub list: List,
    /// The row the keys are on.
    sel: usize,
    /// What is typed into `find a chat`.
    pub find: String,
}

/// A press or a key on the panel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Hand {
    Type(String),
    /// One of [`QUESTIONS`].
    Pick(usize),
    /// A question from elsewhere, or a command.
    Put(String),
    /// A part of the screen, to say what is in it.
    Picture(Picture),
    /// Enter, or the word beside the field: it says `stop` while an answer comes.
    Send,
    New,
    /// A button that opens a list, or closes its own.
    Open(List),
    /// Esc, `done`, a press beside the list.
    Close,
    Find(String),
    /// Arrow keys in a list: down is 1.
    Move(isize),
    Enter,
    /// Tab: write out the command the light is on.
    Complete,
    /// A key from 1 to 4 over the models.
    Digit(usize),
    Row(usize),
    /// Go on with a kept chat, by its file.
    Chat(String),
    Forget(String),
    /// One of the three words under what waits, by its number.
    Permit(usize, Verdict),
    /// A line of what was done, in an exchange.
    Unfold(usize, usize),
    /// `run` on a block of an answer.
    Run(usize, usize),
    Again,
    /// What was just copied, see [`Ask::text`]; `None` once that was said for
    /// long enough.
    Copied(Option<(usize, Option<usize>)>),
}

/// A row of a list of models or tools.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowView {
    /// The name of a page; a press goes back.
    Head(&'static str),
    /// `key`: the digit that picks it, 0 for none.
    Pick { name: String, word: &'static str, key: usize, on: bool },
    Rule,
    /// Leads to a page.
    Go { name: &'static str, value: String },
    Switch { label: &'static str, state: &'static str, on: bool },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ChatRow {
    /// Its file, for [`Hand::Chat`].
    pub name: String,
    pub title: String,
    pub time: String,
    /// It is on screen.
    pub on: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MenuView {
    Chats { find: String, groups: Vec<(&'static str, Vec<ChatRow>)> },
    /// Over the button of `list`, growing upwards.
    Drop { list: List, rows: Vec<RowView>, sel: usize },
}

/// Where a list is on its way: 1 away, 0 there. The chats slide out from
/// behind the column as every little menu does, the others grow over their
/// button (`hs-sub` and `hs-up` in the prototype's `slate.css`).
#[derive(Clone, PartialEq, Debug)]
pub struct Over {
    pub away: Tween,
    chats: bool,
    /// As it was when it was closed, and when it is gone.
    leaving: Option<(MenuView, Duration)>,
}

impl Over {
    /// How far to the side `hs-out-x` goes: past the edge.
    const PAST: f32 = 1.3;

    /// Open, from wherever the last one is when it is of the same kind.
    pub(crate) fn turn_in(last: Option<Over>, chats: bool, now: Duration, pace: Pace) -> Self {
        let mut over = last.filter(|o| o.chats == chats && !o.gone(now)).unwrap_or(Over { away: Tween::still(1.0), chats, leaving: None });
        over.leaving = None;
        over.away.retarget(0.0, now, 0, pace.control(if chats { 130 } else { 90 }), FAST);
        over
    }

    pub(crate) fn turn_out(&mut self, view: MenuView, now: Duration, pace: Pace) {
        let (to, ms) = if self.chats { (Self::PAST, pace.control(100)) } else { (1.0, pace.control(60)) };
        self.away.retarget(to, now, 0, ms, OUT);
        self.leaving = Some((view, now + Duration::from_millis(ms)));
    }

    fn gone(&self, now: Duration) -> bool {
        self.leaving.as_ref().is_some_and(|(_, at)| now >= *at)
    }

    pub fn running(&self, now: Duration) -> bool {
        !self.gone(now) && (self.leaving.is_some() || self.away.running(now))
    }

    /// What still shows of a list that was closed.
    pub(crate) fn leaving(&self, now: Duration) -> Option<&MenuView> {
        self.leaving.as_ref().filter(|(_, at)| now < *at).map(|(view, _)| view)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Act {
    None,
    Back,
    Model(Who, String),
    Effort(&'static str),
    Go(List),
    Switch(Tool),
    Approve,
    Command(&'static str),
}

/// Commands that mean nothing more with a word behind them.
const BARE: [&str; 3] = ["/clear", "/approve", "/deny"];

struct Model {
    who: Who,
    name: String,
    word: &'static str,
}

const CLAUDES: [(&str, &str); 3] = [("opus", "for hard questions"), ("sonnet", "for most things"), ("haiku", "quick")];
/// As many models as have a digit.
const KEYS: usize = 4;

fn bare(name: &str) -> &str {
    name.strip_suffix(":latest").unwrap_or(name)
}

/// As `[ask] tools` is written.
pub(super) fn listed(tools: &[Tool]) -> String {
    let names: Vec<String> = Tool::ALL.iter().filter(|t| tools.contains(t)).map(|t| format!("{:?}", t.name())).collect();
    format!("[{}]", names.join(", "))
}

/// As it is read: claude's short names say whose they are.
fn shown(who: Who, name: &str) -> String {
    let short = who == Who::Claude && (name == "fable" || CLAUDES.iter().any(|(known, _)| *known == name));
    if short { format!("claude {name}") } else { bare(name).into() }
}

fn keep(set: Vec<(&'static str, String)>) -> Option<Job> {
    Some(Job::Keep { id: NOBODY, set, said: String::new() })
}

impl Ask {
    /// Who answers, by backend and bare name. `None`: claude's own choice,
    /// or an Ollama that has none here or whose models nobody has listed yet.
    fn answers(&self, s: &Settings) -> Option<(Who, String)> {
        let name = match s.backend {
            Who::Claude => s.claude_model.as_str(),
            Who::Ollama if s.model.is_empty() => &self.models.iter().find(|m| !m.away())?.name,
            Who::Ollama => &s.model,
        };
        (!name.is_empty()).then(|| (s.backend, bare(name).to_string()))
    }

    /// The Ollama that answers, or its model, is on another machine.
    pub(super) fn away(&self, s: &Settings) -> bool {
        let listed = self.models.iter().find(|m| m.is(&s.model)).cloned();
        !s.local() || listed.unwrap_or_else(|| s.model.as_str().into()).away()
    }

    /// For the button under the field: the model, and how long it thinks.
    pub fn model_label(&self, s: &Settings) -> (String, &'static str) {
        let effort = EFFORTS.iter().map(|(name, _)| *name).find(|name| s.backend == Who::Claude && *name == s.claude_effort);
        (self.answers(s).map_or_else(|| s.backend.name().into(), |(who, name)| shown(who, &name)), effort.unwrap_or_default())
    }

    /// For the button beside it.
    pub fn tools_label(&self, s: &Settings) -> String {
        match self.on(s).len() {
            _ if s.backend == Who::Ollama && self.away(s) => "no tools".into(),
            0 => "no tools".into(),
            1 => "1 tool".into(),
            n => format!("{n} tools"),
        }
    }

    /// The models of the first page, and those behind `more models`.
    fn shelves(&self, s: &Settings) -> (Vec<Model>, Vec<Model>) {
        let claude = |(name, word): (&str, &'static str)| Model { who: Who::Claude, name: name.into(), word };
        let place = |away: bool| if away || !s.local() { "on another machine" } else { "on this pc" };
        let ollamas = |m: &Installed| Model { who: Who::Ollama, name: m.name.clone(), word: place(m.away()) };
        // The one that answers without a choice is the first.
        let start = self.models.iter().position(|m| !m.away()).unwrap_or(0);
        let mut first: Vec<Model> = CLAUDES.into_iter().filter(|_| self.claude).map(claude).collect();
        first.extend(self.models.get(start).map(ollamas));
        let mut more: Vec<Model> = self.claude.then(|| claude(("fable", ""))).into_iter().collect();
        more.extend(self.models.iter().enumerate().filter(|(i, _)| *i != start).map(|(_, m)| ollamas(m)));
        // The one that answers is in sight.
        if let Some((who, name)) = self.answers(s).filter(|now| !first.iter().any(|m| (m.who, bare(&m.name)) == (now.0, now.1.as_str()))) {
            let known = more.iter().position(|m| (m.who, bare(&m.name)) == (who, name.as_str()));
            // One that is not listed: only where it is known to be.
            let word = if who == Who::Ollama && self.away(s) { place(true) } else { "" };
            first.insert(0, known.map_or(Model { who, name, word }, |at| more.remove(at)));
        }
        let over = first.split_off(KEYS.min(first.len()));
        more.splice(0..0, over);
        (first, more)
    }

    fn rows(&self, list: List, s: &Settings) -> Vec<(RowView, Act)> {
        let now = self.answers(s);
        let model = |key: usize, m: Model| {
            let on = now.as_ref().is_some_and(|(who, name)| (*who, name.as_str()) == (m.who, bare(&m.name)));
            (RowView::Pick { name: shown(m.who, &m.name), word: m.word, key, on }, Act::Model(m.who, m.name))
        };
        let (first, more) = self.shelves(s);
        match list {
            List::Chats => Vec::new(),
            List::Models => {
                let mut rows: Vec<_> = first.into_iter().enumerate().map(|(i, m)| model(i + 1, m)).collect();
                let effort = (s.backend == Who::Claude).then(|| (RowView::Go { name: "effort", value: s.claude_effort.clone() }, Act::Go(List::Efforts)));
                let others = (!more.is_empty()).then(|| (RowView::Go { name: "more models", value: String::new() }, Act::Go(List::More)));
                if !rows.is_empty() && (effort.is_some() || others.is_some()) {
                    rows.push((RowView::Rule, Act::None));
                }
                rows.extend(effort.into_iter().chain(others));
                rows
            }
            List::More => std::iter::once((RowView::Head("more models"), Act::Back)).chain(more.into_iter().map(|m| model(0, m))).collect(),
            List::Efforts => {
                let effort = |(name, word): (&'static str, &'static str)| (RowView::Pick { name: name.into(), word, key: 0, on: name == s.claude_effort }, Act::Effort(name));
                std::iter::once((RowView::Head("effort"), Act::Back)).chain(EFFORTS.into_iter().map(effort)).collect()
            }
            List::Commands => {
                let row = |(name, does): (&'static str, &'static str)| (RowView::Pick { name: name.into(), word: does, key: 0, on: false }, Act::Command(name));
                self.commands().into_iter().map(row).collect()
            }
            List::Tools => {
                let tools = self.on(s);
                let switch = |tool: Tool| {
                    let on = tools.contains(&tool);
                    let state = match on {
                        // The switch is kept, and nothing is behind it yet.
                        _ if !tool.built(s.backend) => "not yet",
                        true if s.approve == Approve::Ask && tool.asks(s.backend) => "asks first",
                        _ => "",
                    };
                    (RowView::Switch { label: tool.label(), state, on }, Act::Switch(tool))
                };
                let ask = RowView::Switch { label: "ask before each", state: "", on: s.approve == Approve::Ask };
                Tool::ALL.into_iter().map(switch).chain([(RowView::Rule, Act::None), (ask, Act::Approve)]).collect()
            }
        }
    }

    /// Which models there are. The light in an open list stays on its row,
    /// or goes to the one that answers when that row is gone.
    pub(super) fn catalog(&mut self, models: Vec<Installed>, claude: bool, s: &Settings) {
        let at = |ask: &Self| ask.menu.as_ref().filter(|m| m.list != List::Chats).map(|m| (m.list, ask.rows(m.list, s), m.sel));
        let before = at(self).map(|(list, mut rows, sel)| (list, (sel < rows.len()).then(|| rows.swap_remove(sel).1)));
        (self.models, self.claude) = (models, claude);
        let Some((list, act)) = before else { return };
        match self.rows(list, s).iter().position(|(_, now)| act.as_ref() == Some(now)) {
            Some(sel) => self.menu.iter_mut().for_each(|m| m.sel = sel),
            None => self.open(list, s),
        }
    }

    fn open(&mut self, list: List, s: &Settings) {
        let rows = self.rows(list, s);
        let on = rows.iter().position(|(row, _)| matches!(row, RowView::Pick { on: true, .. }));
        let sel = on.or_else(|| rows.iter().position(|(_, act)| !matches!(act, Act::None | Act::Back))).unwrap_or(0);
        self.menu = Some(Menu { list, sel, find: String::new() });
    }

    /// The kept chats that `find` leaves, in their groups.
    fn found(&self, find: &str) -> Vec<&Entry> {
        let find = find.trim().to_lowercase();
        self.entries.iter().filter(|e| find.is_empty() || e.title.to_lowercase().contains(&find) || e.text.contains(&find)).collect()
    }

    /// The list that lies over the panel.
    pub fn menu_view(&self, s: &Settings) -> Option<MenuView> {
        let menu = self.menu.as_ref()?;
        if menu.list != List::Chats {
            return Some(MenuView::Drop { list: menu.list, rows: self.rows(menu.list, s).into_iter().map(|(row, _)| row).collect(), sel: menu.sel });
        }
        let found = self.found(&menu.find);
        let group = |group: Group| {
            let rows: Vec<ChatRow> = found.iter().filter(|e| e.group == group).map(|e| ChatRow { name: e.name.clone(), title: e.title.clone(), time: e.time.clone(), on: self.name.as_ref() == Some(&e.name) }).collect();
            (!rows.is_empty()).then_some((group.name(), rows))
        };
        Some(MenuView::Chats { find: menu.find.clone(), groups: [Group::Today, Group::Yesterday, Group::Older].into_iter().filter_map(group).collect() })
    }

    fn act(&mut self, at: usize, config: &Config) -> Option<Job> {
        let s = &config.ask;
        let list = self.menu.as_ref()?.list;
        let (_, act) = self.rows(list, s).into_iter().nth(at)?;
        match act {
            Act::None => None,
            Act::Back => {
                self.open(List::Models, s);
                None
            }
            Act::Go(list) => {
                self.open(list, s);
                None
            }
            Act::Model(who, name) => {
                self.menu = None;
                let key = match who {
                    Who::Ollama => "ask.model",
                    Who::Claude => "ask.claude_model",
                };
                keep(vec![("ask.backend", who.name().into()), (key, name)])
            }
            Act::Effort(name) => {
                self.open(List::Models, s);
                keep(vec![("ask.claude_effort", name.into())])
            }
            Act::Switch(Tool::Screen) => {
                self.sees = (!self.sees()).then_some(self.wall);
                None
            }
            Act::Switch(tool) => {
                let on: Vec<Tool> = Tool::ALL.into_iter().filter(|t| *t != Tool::Screen && s.tools.contains(t) != (*t == tool)).collect();
                keep(vec![("ask.tools", listed(&on))])
            }
            // Written whole it is meant without a word behind it too.
            Act::Command(name) if BARE.contains(&name) || self.field == name => {
                self.menu = None;
                self.field.clear();
                self.put(name, &[], config)
            }
            Act::Command(name) => {
                self.write_out(name);
                None
            }
            Act::Approve => {
                let other = if s.approve == Approve::Ask { "auto" } else { "ask" };
                keep(vec![("ask.approve", other.into())])
            }
        }
    }

    fn write_out(&mut self, name: &str) {
        self.field = format!("{name} ");
        self.menu = None;
    }

    /// What a press or a key does. `notes` as for [`Ask::put`].
    pub fn hand(&mut self, hand: Hand, notes: &[(&str, &str, bool)], config: &Config) -> Option<Job> {
        let s = &config.ask;
        // The shell says `Copied(None)` by itself.
        if hand != Hand::Copied(None) {
            self.sees = self.sees().then_some(self.wall);
        }
        // A press beside a list closes it.
        if matches!(hand, Hand::Type(_) | Hand::Pick(_) | Hand::Put(_) | Hand::Picture(_) | Hand::Send | Hand::Permit(..) | Hand::Unfold(..) | Hand::Run(..) | Hand::Again) {
            self.menu = None;
        }
        match hand {
            Hand::Type(text) => {
                self.field = text;
                if !self.commands().is_empty() {
                    self.open(List::Commands, s);
                }
            }
            Hand::Complete => {
                let at = self.menu.as_ref().filter(|m| m.list == List::Commands).map_or(0, |m| m.sel);
                if let Some((name, _)) = self.commands().get(at) {
                    self.write_out(name);
                }
            }
            Hand::Pick(which) => return self.put(QUESTIONS.get(which)?, notes, config),
            Hand::Put(question) => return self.put(&question, notes, config),
            Hand::Picture(picture) => return self.look_at(picture, config),
            Hand::Send if self.stops() => self.stop(),
            Hand::Send => return self.send(notes, config),
            Hand::New => {
                self.menu = None;
                self.fresh();
            }
            Hand::Open(list) if self.menu.as_ref().is_some_and(|m| m.list == list || (list == List::Models && !matches!(m.list, List::Chats | List::Tools | List::Commands))) => self.menu = None,
            Hand::Open(list) => {
                self.open(list, s);
                return match list {
                    List::Chats => Some(Job::Entries),
                    List::Tools | List::Commands => None,
                    _ => Some(Job::Look),
                };
            }
            Hand::Close => self.menu = None,
            Hand::Find(text) => self.menu.iter_mut().for_each(|m| m.find = text.clone()),
            Hand::Move(by) => {
                let list = self.menu.as_ref()?.list;
                let rows = self.rows(list, s);
                let stops: Vec<usize> = rows.iter().enumerate().filter(|(_, (_, act))| *act != Act::None).map(|(i, _)| i).collect();
                let menu = self.menu.as_mut()?;
                let at = stops.iter().position(|i| *i >= menu.sel).unwrap_or(0) as isize;
                menu.sel = *stops.get((at + by).rem_euclid(stops.len().max(1) as isize) as usize)?;
            }
            Hand::Enter => match self.menu.as_ref()? {
                Menu { list: List::Chats, find, .. } => {
                    let first = self.found(find).first()?.name.clone();
                    return self.hand(Hand::Chat(first), notes, config);
                }
                menu => return self.act(menu.sel, config),
            },
            Hand::Digit(key) => {
                let rows = self.rows(self.menu.as_ref()?.list, s);
                let at = rows.iter().position(|(row, _)| matches!(row, RowView::Pick { key: k, .. } if *k == key && key > 0))?;
                return self.act(at, config);
            }
            Hand::Row(at) => return self.act(at, config),
            Hand::Chat(name) => {
                self.menu = None;
                // It is on screen already.
                return (self.name.as_deref() != Some(&name)).then_some(Job::Open(name));
            }
            Hand::Forget(name) => {
                if self.name.as_deref() == Some(&name) {
                    self.fresh();
                }
                self.entries.retain(|e| e.name != name);
                return Some(Job::Forget(name));
            }
            Hand::Permit(number, verdict) => return self.permit(number, verdict, config),
            Hand::Unfold(id, line) => self.unfold(id, line),
            Hand::Run(id, block) => {
                let e = self.thread.iter().find(|e| e.id == id)?;
                let md::Block::Code { lang, code } = e.blocks().get(block)?.clone() else { return None };
                if md::runs(&lang) {
                    return self.run_block(id, &lang, &code, config);
                }
            }
            Hand::Again => return self.again(notes, config),
            Hand::Copied(what) => self.copied = what,
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Event, IDLE, Reply, Status};
    use super::*;

    fn with(change: impl FnOnce(&mut Settings)) -> Config {
        let mut c = Config::default();
        change(&mut c.ask);
        c
    }

    fn catalog(ask: &mut Ask, models: &[&str], claude: bool, c: &Config) {
        let event = Event::Catalog(models.iter().map(|m| (*m).into()).collect(), claude);
        assert_eq!(ask.apply(Reply { id: NOBODY, event }, c), None);
    }

    fn rows(ask: &Ask, c: &Config) -> Vec<String> {
        let Some(MenuView::Drop { rows, sel, .. }) = ask.menu_view(&c.ask) else { panic!() };
        let line = |(i, row): (usize, &RowView)| {
            let at = if i == sel { ">" } else { " " };
            match row {
                RowView::Head(name) => format!("{at}< {name}"),
                RowView::Pick { name, word, key, on } => format!("{at}{name} ({word}) {}", if *on { "x".into() } else { key.to_string() }),
                RowView::Rule => "---".into(),
                RowView::Go { name, value } => format!("{at}{name}: {value} >"),
                RowView::Switch { label, state, on } => format!("{at}{label} [{}] {state}", if *on { "on" } else { "off" }),
            }
        };
        rows.iter().enumerate().map(line).collect()
    }

    #[test]
    fn the_models_are_those_that_are_there_and_the_one_that_answers_is_marked() {
        let mut ask = Ask::default();
        let c = with(|s| (s.backend, s.claude_model) = (Who::Claude, "opus".into()));
        assert_eq!(ask.hand(Hand::Open(List::Models), &[], &c), Some(Job::Look));
        // Nobody has looked yet: only the one the config names.
        assert_eq!(rows(&ask, &c), [">claude opus () x", "---", " effort: medium >"]);
        catalog(&mut ask, &["llama3.2:latest", "qwen3:8b"], true, &c);
        let all = [">claude opus (for hard questions) x", " claude sonnet (for most things) 2", " claude haiku (quick) 3", " llama3.2 (on this pc) 4", "---", " effort: medium >", " more models:  >"];
        assert_eq!(rows(&ask, &c), all);
        assert_eq!(ask.model_label(&c.ask), ("claude opus".into(), "medium"));
        // The keys go round and pass over the rule.
        for at in [1, 2, 3, 5, 6, 0] {
            ask.hand(Hand::Move(1), &[], &c);
            assert_eq!(ask.menu.as_ref().unwrap().sel, at);
        }
        ask.hand(Hand::Move(-1), &[], &c);
        assert_eq!(ask.hand(Hand::Enter, &[], &c), None);
        assert_eq!(rows(&ask, &c), [" < more models", ">claude fable () 0", " qwen3:8b (on this pc) 0"]);
        let job = ask.hand(Hand::Row(2), &[], &c);
        assert_eq!(job, Some(Job::Keep { id: NOBODY, set: vec![("ask.backend", "ollama".into()), ("ask.model", "qwen3:8b".into())], said: String::new() }));
        assert_eq!(ask.menu, None);
        // One that is not on the first page comes first when it answers.
        let c = with(|s| s.model = "qwen3:8b".into());
        ask.hand(Hand::Open(List::Models), &[], &c);
        assert_eq!(rows(&ask, &c), [">qwen3:8b (on this pc) x", " claude opus (for hard questions) 2", " claude sonnet (for most things) 3", " claude haiku (quick) 4", "---", " more models:  >"]);
        assert_eq!(ask.model_label(&c.ask), ("qwen3:8b".into(), ""));
        let Some(Job::Keep { set, .. }) = ask.hand(Hand::Digit(3), &[], &c) else { panic!() };
        assert_eq!(set, [("ask.backend", "claude".into()), ("ask.claude_model", "sonnet".into())]);
        // Its own button closes it, from any page.
        ask.hand(Hand::Open(List::Models), &[], &c);
        ask.hand(Hand::Row(5), &[], &c);
        assert_eq!(ask.hand(Hand::Open(List::Models), &[], &c), None);
        assert_eq!(ask.menu, None);
        assert_eq!(ask.hand(Hand::Digit(1), &[], &c), None);
    }

    #[test]
    fn the_light_stays_on_its_model_when_the_others_come() {
        let (mut ask, c) = (Ask::default(), Config::default());
        ask.hand(Hand::Open(List::Models), &[], &c);
        // Nothing was there to stand on: it goes to the one that answers.
        catalog(&mut ask, &["qwen3:8b", "gemma3"], true, &c);
        assert_eq!(rows(&ask, &c)[3], ">qwen3:8b (on this pc) x");
        // A hand moved it before they came again.
        ask.hand(Hand::Move(-1), &[], &c);
        catalog(&mut ask, &["qwen3:8b", "gemma3"], false, &c);
        assert_eq!(rows(&ask, &c)[0], ">qwen3:8b (on this pc) x");
        catalog(&mut ask, &["qwen3:8b", "gemma3"], true, &c);
        assert_eq!(rows(&ask, &c)[3], ">qwen3:8b (on this pc) x");
        ask.hand(Hand::Move(1), &[], &c);
        catalog(&mut ask, &["qwen3:8b", "gemma3"], false, &c);
        assert_eq!(rows(&ask, &c)[2], ">more models:  >");
    }

    #[test]
    fn without_claude_and_without_a_choice_the_first_of_ollama_answers() {
        let mut ask = Ask::default();
        let c = Config::default();
        assert_eq!(ask.model_label(&c.ask), ("ollama".into(), ""));
        ask.hand(Hand::Open(List::Models), &[], &c);
        assert!(rows(&ask, &c).is_empty());
        catalog(&mut ask, &["llama3.2:latest", "qwen3:8b"], false, &c);
        assert_eq!(rows(&ask, &c), [">llama3.2 (on this pc) x", "---", " more models:  >"]);
        assert_eq!(ask.model_label(&c.ask), ("llama3.2".into(), ""));
    }

    #[test]
    fn effort_is_claudes_and_is_kept() {
        let mut ask = Ask::default();
        let c = with(|s| s.backend = Who::Claude);
        assert_eq!(ask.model_label(&c.ask), ("claude".into(), "medium"));
        catalog(&mut ask, &[], true, &c);
        ask.hand(Hand::Open(List::Models), &[], &c);
        assert_eq!(ask.hand(Hand::Row(4), &[], &c), None);
        assert_eq!(rows(&ask, &c), [" < effort", " low (quick answers) 0", ">medium () x", " high (thinks longer) 0"]);
        let Some(Job::Keep { set, .. }) = ask.hand(Hand::Row(3), &[], &c) else { panic!() };
        assert_eq!(set, [("ask.claude_effort", "high".into())]);
        assert_eq!(ask.menu.as_ref().unwrap().list, List::Models);
        ask.hand(Hand::Row(4), &[], &c);
        assert_eq!(ask.hand(Hand::Row(0), &[], &c), None);
        assert_eq!(ask.menu.as_ref().unwrap().list, List::Models);
    }

    #[test]
    fn the_tools_are_switches_and_say_what_they_do() {
        let mut ask = Ask::default();
        let c = Config::default();
        assert_eq!(ask.hand(Hand::Open(List::Tools), &[], &c), None);
        let all = [
            ">search the web [on] not yet",
            " read my files [on] ",
            " see the screen [off] not yet",
            " change shell settings [on] asks first",
            " run commands [on] asks first",
            "---",
            " ask before each [on] ",
        ];
        assert_eq!(rows(&ask, &c), all);
        let Some(Job::Keep { set, .. }) = ask.hand(Hand::Row(6), &[], &c) else { panic!() };
        assert_eq!(set, [("ask.approve", "auto".into())]);
        let auto = with(|s| (s.backend, s.approve) = (Who::Claude, Approve::Auto));
        let all = [">search the web [on] ", " read my files [on] ", " see the screen [off] ", " change shell settings [on] ", " run commands [on] ", "---", " ask before each [off] "];
        assert_eq!(rows(&ask, &auto), all);
        // What claude reads leaves the machine.
        assert_eq!(rows(&ask, &with(|s| s.backend = Who::Claude))[1], " read my files [on] asks first");
        assert_eq!(ask.tools_label(&c.ask), "4 tools");
        let Some(Job::Keep { set, .. }) = ask.hand(Hand::Row(4), &[], &c) else { panic!() };
        assert_eq!(set, [("ask.tools", r#"["web", "files", "settings"]"#.into())]);
        // It stays open, and what it writes is what the config reads.
        assert!(ask.menu.is_some());
        let text = crate::config::changed("", "ask.tools", &listed(&[Tool::Run])).unwrap();
        assert_eq!(Config::parse(&text).unwrap().ask.tools, [Tool::Run]);
        assert_eq!(ask.tools_label(&with(|s| s.tools = vec![Tool::Run]).ask), "1 tool");
        assert_eq!(ask.tools_label(&with(|s| s.tools.clear()).ask), "no tools");
        assert_eq!(ask.tools_label(&with(|s| s.backend = Who::Claude).ask), "4 tools");
        assert_eq!(ask.tools_label(&with(|s| s.url = "http://10.0.0.2:11434".into()).ask), "no tools");
        ask.hand(Hand::Close, &[], &c);
        assert_eq!(ask.menu, None);
    }

    #[test]
    fn the_screen_is_seen_only_while_the_panel_is_used() {
        // A file that names it turns nothing on.
        let c = with(|s| (s.backend, s.tools) = (Who::Claude, Tool::ALL.to_vec()));
        let mut ask = Ask { wall: Duration::from_secs(100_000), ..Ask::default() };
        let seen = |ask: &Ask| ask.offered(&c.ask).contains(&Tool::Screen);
        assert!(!seen(&ask));
        assert_eq!(ask.tools_label(&c.ask), "4 tools");
        ask.hand(Hand::Open(List::Tools), &[], &c);
        assert_eq!(rows(&ask, &c)[2], " see the screen [off] ");
        assert_eq!(ask.hand(Hand::Row(2), &[], &c), None, "nothing is written");
        assert_eq!((seen(&ask), rows(&ask, &c)[2].as_str(), ask.tools_label(&c.ask).as_str()), (true, " see the screen [on] asks first", "5 tools"));
        // Another switch writes the file without it.
        let Some(Job::Keep { set, .. }) = ask.hand(Hand::Row(4), &[], &c) else { panic!() };
        assert_eq!(set, [("ask.tools", r#"["web", "files", "settings"]"#.into())]);
        // Every hand counts, what the shell does by itself does not.
        ask.wall += IDLE - Duration::from_secs(1);
        ask.hand(Hand::Type("w".into()), &[], &c);
        ask.wall += IDLE - Duration::from_secs(1);
        assert!(seen(&ask));
        ask.hand(Hand::Copied(None), &[], &c);
        ask.wall += Duration::from_secs(1);
        assert!(!seen(&ask));
        // The hand that comes too late does not bring it back.
        ask.hand(Hand::Type("why".into()), &[], &c);
        assert!(!seen(&ask));
        // Off by hand, by `/tool none`, and by a clock that was turned back.
        let on = |ask: &mut Ask| {
            ask.hand(Hand::Close, &[], &c);
            ask.hand(Hand::Open(List::Tools), &[], &c);
            ask.hand(Hand::Row(2), &[], &c);
            assert!(seen(ask));
            ask.hand(Hand::Close, &[], &c);
        };
        on(&mut ask);
        ask.hand(Hand::Open(List::Tools), &[], &c);
        ask.hand(Hand::Row(2), &[], &c);
        assert!(!seen(&ask));
        on(&mut ask);
        ask.hand(Hand::Put("/tool none".into()), &[], &c);
        assert!(!seen(&ask));
        on(&mut ask);
        ask.wall -= Duration::from_secs(60);
        assert!(!seen(&ask));
        // An Ollama looks at no picture.
        on(&mut ask);
        assert!(!ask.offered(&with(|s| s.tools = Tool::ALL.to_vec()).ask).contains(&Tool::Screen));
    }

    #[test]
    fn a_slash_opens_the_commands_and_a_row_writes_or_does_one() {
        let (mut ask, c) = (Ask::default(), Config::default());
        let typed = |ask: &mut Ask, text: &str| ask.hand(Hand::Type(text.into()), &[], &c);
        typed(&mut ask, "/");
        assert_eq!(rows(&ask, &c).len(), super::super::COMMANDS.len());
        assert_eq!(rows(&ask, &c)[0], ">/clear (start over) 0");
        typed(&mut ask, "/s");
        assert_eq!(rows(&ask, &c), [">/save (keep this conversation under a name) 0"]);
        // One that takes a word is written out, and the list goes.
        assert_eq!(ask.hand(Hand::Enter, &[], &c), None);
        assert_eq!((ask.field.as_str(), &ask.menu, ask.thread().len()), ("/save ", &None, 0));
        // Written whole it is done, without its word too.
        typed(&mut ask, "/backend");
        ask.hand(Hand::Enter, &[], &c);
        assert_eq!((ask.field.as_str(), ask.thread()[0].question.as_str()), ("", "/backend"));
        // One that takes none is done at once.
        typed(&mut ask, "/");
        ask.hand(Hand::Row(0), &[], &c);
        assert_eq!((ask.field.as_str(), &ask.menu, ask.thread().len()), ("", &None, 0));
        // Tab writes the row the arrows are on.
        typed(&mut ask, "/");
        ask.hand(Hand::Move(2), &[], &c);
        ask.hand(Hand::Complete, &[], &c);
        assert_eq!((ask.field.as_str(), &ask.menu), ("/model ", &None));
        // Esc closes it and leaves what is typed; a question has none.
        typed(&mut ask, "/m");
        ask.hand(Hand::Close, &[], &c);
        assert_eq!((ask.field.as_str(), &ask.menu), ("/m", &None));
        for text in ["why", "/x", ""] {
            typed(&mut ask, "/");
            typed(&mut ask, text);
            assert_eq!(ask.menu, None, "{text}");
        }
        typed(&mut ask, "/");
        ask.hand(Hand::Open(List::Models), &[], &c);
        assert_eq!(ask.menu.as_ref().unwrap().list, List::Models);
    }

    fn entry(name: &str, title: &str, group: Group, text: &str) -> Entry {
        Entry { name: name.into(), title: title.into(), time: "10:00".into(), group, text: text.into() }
    }

    #[test]
    fn the_chats_are_found_opened_and_thrown_away() {
        let mut ask = Ask::default();
        let c = Config::default();
        assert_eq!(ask.hand(Hand::Open(List::Chats), &[], &c), Some(Job::Entries));
        assert_eq!(ask.menu_view(&c.ask), Some(MenuView::Chats { find: String::new(), groups: vec![] }));
        let entries = vec![entry("a", "why is the fan loud", Group::Today, "the cpu"), entry("b", "sheep", Group::Older, "wool and fences"), entry("c", "goats", Group::Older, "")];
        assert_eq!(ask.apply(Reply { id: NOBODY, event: Event::Entries(entries) }, &c), None);
        let titles = |ask: &Ask| {
            let Some(MenuView::Chats { groups, .. }) = ask.menu_view(&c.ask) else { panic!() };
            groups.into_iter().map(|(group, rows)| (group, rows.into_iter().map(|r| r.title).collect::<Vec<_>>())).collect::<Vec<_>>()
        };
        assert_eq!(titles(&ask), [("today", vec!["why is the fan loud".to_string()]), ("older", vec!["sheep".into(), "goats".into()])]);
        ask.hand(Hand::Find(" Fence".into()), &[], &c);
        assert_eq!(titles(&ask), [("older", vec!["sheep".to_string()])]);
        assert_eq!(ask.hand(Hand::Enter, &[], &c), Some(Job::Open("b".into())));
        assert_eq!(ask.menu, None);

        // The one on screen is thrown away with its file.
        let id = ask.put("what?", &[], &c).unwrap().id();
        let mine = ask.chat().name.unwrap();
        assert_eq!(ask.hand(Hand::Chat(mine.clone()), &[], &c), None);
        ask.entries.push(entry(&mine, "what", Group::Today, ""));
        ask.hand(Hand::Open(List::Chats), &[], &c);
        let Some(MenuView::Chats { groups, .. }) = ask.menu_view(&c.ask) else { panic!() };
        let on: Vec<_> = groups.iter().flat_map(|(_, rows)| rows).filter(|r| r.on).map(|r| r.title.as_str()).collect();
        assert_eq!(on, ["what"], "the one on screen is lit");
        ask.entries.pop();
        assert_eq!(ask.hand(Hand::Forget("c".into()), &[], &c), Some(Job::Forget("c".into())));
        assert!(ask.pending(id) && ask.entries().len() == 2);
        assert_eq!(ask.hand(Hand::Forget(mine.clone()), &[], &c), Some(Job::Forget(mine)));
        assert!(ask.thread().is_empty() && ask.chat().name.is_none());
    }

    #[test]
    fn send_stops_what_is_on_its_way_and_new_starts_over() {
        let mut ask = Ask::default();
        let c = Config::default();
        let id = ask.hand(Hand::Pick(2), &[], &c).unwrap().id();
        assert_eq!(ask.title().as_deref(), Some("how do i float a window"));
        ask.hand(Hand::Type("more".into()), &[], &c);
        // Nothing came yet: the exchange says so.
        assert_eq!(ask.hand(Hand::Send, &[], &c), None);
        assert_eq!((ask.thread()[0].status.clone(), ask.field.as_str(), ask.busy()), (Status::Failed(super::super::AskError::Stopped), "more", false));
        assert_eq!(ask.apply(Reply { id, event: Event::Piece("late".into()) }, &c), None);
        assert!(ask.thread()[0].answer.is_empty());
        // What had come stays.
        let id = ask.hand(Hand::Send, &[], &c).unwrap().id();
        assert_eq!(ask.apply(Reply { id, event: Event::Piece("half an".into()) }, &c), None);
        ask.hand(Hand::Send, &[], &c);
        assert_eq!((ask.thread()[1].status.clone(), ask.thread()[1].answer.as_str()), (Status::Done, "half an"));
        // Once more, in its place.
        let Some(Job::Assistant(request)) = ask.hand(Hand::Again, &[], &c) else { panic!() };
        assert_eq!(ask.thread().iter().map(|e| e.question.as_str()).collect::<Vec<_>>(), [super::super::FLOAT, "more"]);
        assert_eq!(request.messages.last().unwrap().content, "more");
        assert_eq!(ask.hand(Hand::Again, &[], &c), None, "not while it answers");
        ask.hand(Hand::Open(List::Tools), &[], &c);
        ask.hand(Hand::New, &[], &c);
        assert!(ask.thread().is_empty() && ask.menu.is_none() && ask.title().is_none());
        assert!(!ask.pending(request.id));
    }

    #[test]
    fn run_is_for_a_block_a_shell_reads() {
        let mut ask = Ask::default();
        let c = Config::default();
        let id = ask.put("how?", &[], &c).unwrap().id();
        for event in [Event::Piece("```toml\na = 1\n```\n\ntext\n\n```sh\nls\n```".into()), Event::Done] {
            assert_eq!(ask.apply(Reply { id, event }, &c), None);
        }
        for block in [0, 1, 9] {
            assert_eq!(ask.hand(Hand::Run(id, block), &[], &c), None);
            assert!(ask.proposals().is_empty());
        }
        ask.hand(Hand::Run(id, 2), &[], &c);
        assert_eq!(ask.proposals()[0].what.shown(), "sh -c ls");
        let number = ask.proposals()[0].number;
        ask.now += Duration::from_secs(1);
        assert!(matches!(ask.hand(Hand::Permit(number, Verdict::Yes), &[], &c), Some(Job::Do { tell: false, .. })));
    }

    #[test]
    fn what_is_copied_is_said_for_a_while() {
        let mut ask = Ask::default();
        let c = Config::default();
        let id = ask.put("how?", &[], &c).unwrap().id();
        for event in [Event::Piece("so:\n\n```sh\nls -l\n```".into()), Event::Done] {
            assert_eq!(ask.apply(Reply { id, event }, &c), None);
        }
        assert_eq!(ask.text(id, None).as_deref(), Some("so:\n\n```sh\nls -l\n```"));
        assert_eq!(ask.text(id, Some(1)).as_deref(), Some("ls -l"));
        assert_eq!((ask.text(id, Some(0)), ask.text(id, Some(9)), ask.text(id + 1, None)), (None, None, None));
        ask.hand(Hand::Copied(Some((id, Some(1)))), &[], &c);
        assert_eq!(ask.copied, Some((id, Some(1))));
        ask.hand(Hand::Copied(None), &[], &c);
        assert_eq!(ask.copied, None);
    }

    #[test]
    fn a_press_elsewhere_closes_the_list() {
        let c = Config::default();
        for hand in [Hand::Type("a".into()), Hand::Pick(1), Hand::Again, Hand::Unfold(0, 0), Hand::Run(0, 0)] {
            let mut ask = Ask::default();
            ask.hand(Hand::Open(List::Tools), &[], &c);
            ask.hand(hand.clone(), &[], &c);
            assert_eq!(ask.menu, None, "{hand:?}");
        }
    }

    #[test]
    fn a_model_that_runs_elsewhere_is_not_on_this_pc_and_has_no_tools() {
        let mut ask = Ask::default();
        let c = Config::default();
        catalog(&mut ask, &["kimi-k3.1-pro:cloud", "qwen3:8b"], false, &c);
        ask.hand(Hand::Open(List::Models), &[], &c);
        assert_eq!(rows(&ask, &c), [">qwen3:8b (on this pc) x", "---", " more models:  >"], "it is not the default");
        ask.hand(Hand::Row(2), &[], &c);
        assert_eq!(rows(&ask, &c), [" < more models", ">kimi-k3.1-pro:cloud (on another machine) 0"]);
        assert_eq!(ask.tools_label(&c.ask), "4 tools");
        // Chosen, also before anybody has listed the models.
        let c = with(|s| s.model = "kimi-k3.1-pro:cloud".into());
        assert_eq!((ask.tools_label(&c.ask), Ask::default().tools_label(&c.ask)), ("no tools".into(), "no tools".into()));
        ask.put("/tool", &[], &c);
        assert_eq!(ask.thread()[0].answer, "tools: none, since this model is on another machine. choose with /tool functions or /tool none.");
        // An address elsewhere has no model on this pc either.
        let c = with(|s| s.url = "http://10.0.0.2:11434".into());
        ask.hand(Hand::Close, &[], &c);
        ask.hand(Hand::Open(List::Models), &[], &c);
        assert_eq!(rows(&ask, &c)[0], ">qwen3:8b (on another machine) x");
    }
}
