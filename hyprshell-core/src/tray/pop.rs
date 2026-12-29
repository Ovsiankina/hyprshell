//! What hangs over the tray's cells: the name of the icon under the pointer,
//! the list of every program behind the arrow, or the menu of one of them.
//! One at a time, and never beside another readout of the bar.
//!
//! The menu itself is the host's ([`Tray::menu`]): a hand asks for it, and it
//! opens here when it has come. So a program that has no window to raise shows
//! its menu for a left click too.

use super::{Button, Item, Order, Status, Tray};
use crate::osd::Part;
use crate::state::{Keys, State};
use crate::view::{TrayCell, TrayRow, TraySheet, TrayView};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pop {
    /// The monitor of the bar it hangs over.
    pub output: String,
    pub at: At,
}

/// The programs are named by [`super::Item::key`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum At {
    Name(String),
    All,
    Menu(String),
}

impl Pop {
    /// It has the keyboard and stays when the pointer leaves.
    pub fn pinned(&self) -> bool {
        !matches!(self.at, At::Name(_))
    }
}

/// What a hand does to the cells and to what hangs over them.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    /// The pointer is on a program's icon.
    Enter(String),
    /// It left the whole cell.
    Leave,
    Press(String, Button),
    /// The wheel over an icon, in notches upwards.
    Scroll(String, f32),
    /// The arrow.
    All,
    /// A program gets a place in the bar, or loses it.
    Pin(String),
    /// A row of the open menu.
    Row(i32),
    /// One level up; out of the first one it closes.
    Back,
    /// A press beside everything.
    Close,
}

impl State {
    /// What comes back is for the host. A pin changes the config: the file
    /// has to follow.
    pub fn tray_hand(&mut self, output: &str, hand: Hand) -> Option<Order> {
        match hand {
            Hand::Enter(key) => {
                if self.tray_pop.as_ref().is_none_or(|p| !p.pinned()) {
                    self.close_pops(|_| true);
                    self.tray_pop = Some(Pop { output: output.into(), at: At::Name(key) });
                }
                None
            }
            Hand::Leave => {
                self.tray_pop.take_if(|p| !p.pinned());
                None
            }
            Hand::Press(key, button) => {
                // The corner of the screen where the tray is.
                // shortcut: not the icon's own place; pass that if a program
                // is found that opens something of its own there.
                let corner = self.hypr_monitors.iter().find(|m| m.name == output).map_or((0, 0), |m| (m.x, m.y));
                let size = self.monitors.get(output).map_or((0, 0), |m| m.size);
                let order = self.tray.items.iter().find(|i| i.key == key)?.press(button, corner.0 + size.0 as i32, corner.1 + size.1 as i32);
                // What hangs there stays until the menu takes its place.
                if !matches!(order, Order::Context { .. }) {
                    self.tray_pop = None;
                }
                self.tray_asked = Some((output.into(), key));
                Some(order)
            }
            Hand::Scroll(key, up) => match self.notches(Part::Right, up) {
                0 => None,
                up => Some(Order::Scroll { key, delta: -up, horizontal: false }),
            },
            Hand::All => {
                let open = Pop { output: output.into(), at: At::All };
                let close = self.tray_pop.as_ref() == Some(&open);
                self.tray_asked = None;
                self.close_pops(|_| true);
                if !close {
                    self.take_keyboard(Keys::Pop);
                    self.tray_pop = Some(open);
                }
                None
            }
            Hand::Pin(key) => {
                // One without a word cannot be named in the config.
                let item = self.tray.items.iter().find(|i| i.key == key && !i.word().is_empty())?;
                let pins = &mut self.config.bar.tray;
                match pins.iter().any(|word| item.is_called(word)) {
                    true => pins.retain(|word| !item.is_called(word)),
                    false => pins.push(item.word()),
                }
                None
            }
            Hand::Row(id) => Some(Order::Click(id)),
            Hand::Back if self.tray.menu.as_ref().is_some_and(|m| !m.path.is_empty()) => Some(Order::Back),
            Hand::Back => {
                self.tray_asked = None;
                self.close_pops(|_| true);
                None
            }
            Hand::Close => {
                self.click_away();
                None
            }
        }
    }

    /// The host has news.
    pub fn set_tray(&mut self, tray: Tray) {
        let before = std::mem::replace(&mut self.tray, tray);
        let had = before.menu.map(|m| m.item);
        let menu = self.tray.menu.as_ref().map(|m| m.item.clone());
        if let Some((output, key)) = self.tray_asked.take_if(|(_, key)| menu.as_ref() == Some(key)) {
            self.close_pops(|_| true);
            self.take_keyboard(Keys::Pop);
            self.tray_pop = Some(Pop { output, at: At::Menu(key) });
        }
        let items = &self.tray.items;
        self.tray_pop.take_if(|p| match &p.at {
            At::Name(key) => !items.iter().any(|i| i.key == *key),
            At::All => items.is_empty(),
            At::Menu(key) => had.is_some() && menu.as_ref() != Some(key),
        });
    }

    /// A menu is open that nothing shows any more: the host is to close it.
    pub fn stray_menu(&mut self) -> bool {
        let shown = matches!(&self.tray_pop, Some(Pop { at: At::Menu(_), .. }));
        self.tray.menu.take_if(|_| !shown).is_some()
    }

    /// Whatever hangs over the bars of these monitors goes.
    pub fn close_pops(&mut self, on: impl Fn(&str) -> bool) {
        self.readout.take_if(|r| on(&r.output));
        self.tray_pop.take_if(|p| on(&p.output));
        self.clock_pop.take_if(|p| on(&p.output));
    }

    pub(crate) fn tray_view(&self, output: &str) -> Option<TrayView> {
        let pins = &self.config.bar.tray;
        // In the order of the config: programs register in another order at every start.
        let mut cells: Vec<_> = self.tray.items.iter().filter_map(|i| {
            let wants = i.status == Status::NeedsAttention;
            let pin = pins.iter().position(|word| i.is_called(word)).unwrap_or(pins.len());
            let there = wants || pin < pins.len();
            there.then(|| (pin, TrayCell { key: i.key.clone(), ink: i.ink.clone(), letter: i.letter(), wants }))
        }).collect();
        cells.sort_by_key(|(pin, _)| *pin);
        let all = self.tray_pop.as_ref().is_some_and(|p| p.output == output && p.at == At::All);
        (!self.tray.items.is_empty()).then(|| TrayView { cells: cells.into_iter().map(|(_, cell)| cell).collect(), all })
    }

    /// What hangs over the tray, and over which of the cells.
    pub(crate) fn tray_sheet(&self) -> Option<(&str, Option<usize>, TraySheet)> {
        let Pop { output, at } = self.tray_pop.as_ref()?;
        let items = &self.tray.items;
        let pins = &self.config.bar.tray;
        let (At::Name(key) | At::Menu(key)) = at else {
            let row = |i: &Item| TrayRow {
                key: i.key.clone(),
                name: i.label(),
                says: i.says().into(),
                ink: i.ink.clone(),
                letter: i.letter(),
                pinned: pins.iter().any(|word| i.is_called(word)),
            };
            return Some((output, None, TraySheet::All(items.iter().map(row).collect())));
        };
        let turn = items.iter().position(|i| i.key == *key)?;
        let (name, says) = (items[turn].label(), items[turn].says().to_string());
        let sheet = match at {
            At::Menu(_) => {
                let menu = self.tray.menu.as_ref()?;
                let back = menu.path.last().and_then(|id| Some(menu.find(*id)?.0.label.clone()));
                TraySheet::Menu { name, says, turn, back, rows: menu.shown().to_vec() }
            }
            _ => TraySheet::Name { name, says },
        };
        let cell = self.tray_view(output)?.cells.iter().position(|c| c.key == *key);
        Some((output, cell, sheet))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Menu, Row};
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::view::ViewModel;

    fn item(id: &str) -> Item {
        Item { key: id.into(), id: id.into(), has_menu: true, ..Item::default() }
    }

    fn state() -> State {
        let mut s = State::new(Config::with_bar(), ClockTime::default(), chrono::NaiveDate::default());
        s.monitor_added("DP-2", (2560, 1440));
        s.monitor_added("DP-3", (3440, 1440));
        s.set_tray(Tray { items: vec![item("chat"), item("mail"), Item { has_menu: false, ..item("disk") }], menu: None });
        s
    }

    fn menu(s: &mut State, of: &str) {
        let row = |id, label: &str| Row { id, label: label.into(), enabled: true, ..Row::default() };
        let rows = vec![row(1, "Open"), Row { rows: vec![row(3, "Deeper")], ..row(2, "More") }];
        let items = s.tray.items.clone();
        s.set_tray(Tray { items, menu: Some(Menu { item: of.into(), rows, path: vec![] }) });
    }

    fn no_menu(s: &mut State) {
        let items = s.tray.items.clone();
        s.set_tray(Tray { items, menu: None });
    }

    fn at(s: &State) -> Option<&At> {
        s.tray_pop.as_ref().map(|p| &p.at)
    }

    fn cells(vm: &ViewModel) -> Vec<(String, bool)> {
        vm.bars["DP-2"].tray.as_ref().map(|t| t.cells.iter().map(|c| (c.key.clone(), c.wants)).collect()).unwrap_or_default()
    }

    #[test]
    fn the_config_decides_who_has_a_place_and_who_wants_something_has_one() {
        let mut s = state();
        assert_eq!(cells(&s.view_model()), [], "the arrow alone");
        assert!(s.view_model().bars["DP-3"].tray.is_some());
        s.config.bar.tray = vec!["Mail".into(), "none".into()];
        assert_eq!(cells(&s.view_model()), [("mail".into(), false)]);
        s.tray.items[2].status = Status::NeedsAttention;
        assert_eq!(cells(&s.view_model()), [("mail".into(), false), ("disk".into(), true)], "in the order they came");
        s.tray.items.clear();
        assert_eq!(s.view_model().bars["DP-2"].tray, None, "no program, no cell");
    }

    #[test]
    fn the_icons_stand_in_the_order_of_the_config() {
        let mut s = state();
        s.config.bar.tray = vec!["mail".into(), "chat".into()];
        s.tray.items[2].status = Status::NeedsAttention;
        let cells = s.tray_view("DP-2").unwrap().cells;
        assert_eq!(cells.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["mail", "chat", "disk"]);
    }

    #[test]
    fn a_pin_is_a_line_of_the_config() {
        let mut s = state();
        s.config.bar.tray = vec!["CHAT".into()];
        assert_eq!(s.tray_hand("DP-2", Hand::Pin("mail".into())), None);
        assert_eq!(s.config.bar.tray, ["CHAT", "mail"]);
        s.tray_hand("DP-2", Hand::Pin("chat".into()));
        assert_eq!(s.config.bar.tray, ["mail"]);
        // One that says nothing about itself has no word for the config.
        s.set_tray(Tray { items: vec![Item { key: "dumb".into(), ..Item::default() }], menu: None });
        s.tray_hand("DP-2", Hand::Pin("dumb".into()));
        assert_eq!(s.config.bar.tray, ["mail"]);
    }

    #[test]
    fn the_pointer_shows_the_name_and_takes_it_away() {
        let mut s = state();
        s.tray_hand("DP-3", Hand::Enter("chat".into()));
        let vm = s.view_model();
        let pop = vm.tray_pop.unwrap();
        assert_eq!((pop.output.as_str(), vm.away.len()), ("DP-3", 0));
        assert!(matches!(pop.sheet, TraySheet::Name { ref name, .. } if name == "chat"));
        s.tray_hand("DP-3", Hand::Enter("mail".into()));
        assert_eq!(at(&s), Some(&At::Name("mail".into())));
        s.set_tray(Tray { items: vec![item("chat")], menu: None });
        assert_eq!(at(&s), None, "it goes with its program");
        s.tray_hand("DP-3", Hand::Enter("chat".into()));
        s.tray_hand("DP-3", Hand::Leave);
        assert_eq!(at(&s), None);
    }

    #[test]
    fn a_right_click_opens_the_menu_once_it_has_come() {
        let mut s = state();
        s.tray_hand("DP-2", Hand::Enter("chat".into()));
        let order = s.tray_hand("DP-2", Hand::Press("chat".into(), Button::Right));
        assert!(matches!(order, Some(Order::Context { ref key, .. }) if key == "chat"));
        assert_eq!(at(&s), Some(&At::Name("chat".into())), "the name stays until then");
        menu(&mut s, "chat");
        let vm = s.view_model();
        assert_eq!(vm.away.len(), 2, "a click anywhere else closes it");
        assert!(matches!(vm.tray_pop.unwrap().sheet, TraySheet::Menu { ref rows, turn: 0, ref back, .. } if rows.len() == 2 && back.is_none()));
        // The pointer on another icon does not take it away.
        s.tray_hand("DP-2", Hand::Enter("mail".into()));
        s.tray_hand("DP-2", Hand::Leave);
        assert_eq!(at(&s), Some(&At::Menu("chat".into())));

        assert_eq!(s.tray_hand("DP-2", Hand::Row(2)), Some(Order::Click(2)));
        s.tray.menu.as_mut().unwrap().path = vec![2];
        assert!(matches!(s.view_model().tray_pop.unwrap().sheet, TraySheet::Menu { ref rows, ref back, .. } if rows.len() == 1 && back.as_deref() == Some("More")));
        assert_eq!(s.tray_hand("DP-2", Hand::Back), Some(Order::Back));
        assert!(s.tray_pop.is_some());
        s.tray.menu.as_mut().unwrap().path.clear();
        assert_eq!(s.tray_hand("DP-2", Hand::Back), None);
        assert_eq!(at(&s), None);
        assert!(s.stray_menu(), "the host has to hear it");
        assert!(!s.stray_menu(), "once");
    }

    #[test]
    fn the_menu_goes_when_the_host_closes_it() {
        let mut s = state();
        s.tray_hand("DP-2", Hand::Press("chat".into(), Button::Right));
        menu(&mut s, "chat");
        no_menu(&mut s);
        assert_eq!(at(&s), None);
        assert!(!s.stray_menu());
    }

    #[test]
    fn a_left_click_on_a_program_without_a_window_shows_its_menu() {
        let mut s = state();
        s.tray_hand("DP-3", Hand::Enter("chat".into()));
        assert!(matches!(s.tray_hand("DP-3", Hand::Press("chat".into(), Button::Left)), Some(Order::Activate { .. })));
        assert_eq!(at(&s), None);
        menu(&mut s, "chat");
        assert_eq!(s.tray_pop, Some(Pop { output: "DP-3".into(), at: At::Menu("chat".into()) }));
    }

    #[test]
    fn a_menu_nobody_waits_for_does_not_open() {
        let mut s = state();
        s.tray_hand("DP-2", Hand::Press("chat".into(), Button::Right));
        s.tray_hand("DP-2", Hand::Close);
        menu(&mut s, "chat");
        assert_eq!(at(&s), None);
        assert!(s.stray_menu());
    }

    #[test]
    fn the_arrow_lists_every_program_with_its_state() {
        let mut s = state();
        s.config.bar.tray = vec!["mail".into()];
        s.tray_hand("DP-2", Hand::All);
        let vm = s.view_model();
        assert!(vm.bars["DP-2"].tray.as_ref().unwrap().all && !vm.bars["DP-3"].tray.as_ref().unwrap().all);
        let TraySheet::All(rows) = vm.tray_pop.unwrap().sheet else { panic!() };
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.pinned)).collect::<Vec<_>>(), [("chat", false), ("mail", true), ("disk", false)]);
        s.tray_hand("DP-2", Hand::Pin("chat".into()));
        assert_eq!(at(&s), Some(&At::All), "a pin leaves it open");
        s.tray_hand("DP-2", Hand::All);
        assert_eq!(at(&s), None);
        // From the list to a program's menu, and from there back to the list.
        s.tray_hand("DP-2", Hand::All);
        s.tray_hand("DP-2", Hand::Press("mail".into(), Button::Right));
        menu(&mut s, "mail");
        assert_eq!(at(&s), Some(&At::Menu("mail".into())));
        s.tray_hand("DP-2", Hand::All);
        assert_eq!(at(&s), Some(&At::All));
        assert!(s.stray_menu());
        s.set_tray(Tray::default());
        assert_eq!(at(&s), None, "an empty list is none");
    }

    #[test]
    fn it_takes_the_keyboard_and_gives_way() {
        let mut s = state();
        s.open_quit("DP-2");
        s.tray_hand("DP-2", Hand::All);
        assert!(!s.quit_open() && s.tray_pop.is_some());
        s.open_quit("DP-2");
        assert_eq!(at(&s), None);
        let closers: [fn(&mut State); 4] =
            [|s| s.open_side(crate::side::Side::Right, "DP-3"), |s| s.set_fullscreen_monitors(&["DP-2".into()]), |s| s.monitor_removed("DP-2"), State::toggle];
        for close in closers {
            let mut s = state();
            s.tray_hand("DP-2", Hand::All);
            close(&mut s);
            assert_eq!(at(&s), None);
        }
        // A name is no reason to close anything.
        let mut s = state();
        s.open_quit("DP-2");
        s.tray_hand("DP-2", Hand::Enter("chat".into()));
        assert!(s.quit_open());
    }

    #[test]
    fn the_strip_is_painted_and_a_name_is_not() {
        let mut s = state();
        s.config.bar.swirl = false;
        s.choose(crate::wall::Show::File("/x.png".into()), None);
        s.scenes.clear();
        s.tray_hand("DP-2", Hand::Enter("chat".into()));
        assert_eq!(s.view_model().paint, None);
        s.tray_hand("DP-2", Hand::All);
        assert!(s.view_model().paint.is_some());
    }

    #[test]
    fn the_wheel_goes_to_the_program_in_whole_notches() {
        let mut s = state();
        let mut turn = |up| s.tray_hand("DP-2", Hand::Scroll("chat".into(), up));
        assert_eq!(turn(0.5), None);
        assert!(matches!(turn(0.5), Some(Order::Scroll { delta: -1, horizontal: false, .. })));
        assert!(matches!(turn(-2.0), Some(Order::Scroll { delta: 2, .. })));
    }

    #[test]
    fn the_shell_hosts_the_tray_while_it_is_there() {
        let mut s = state();
        assert!(s.view_model().tray);
        s.toggle();
        s.now += std::time::Duration::from_secs(1);
        assert!(!s.view_model().tray);
        // A bar that hides by itself keeps the programs' icons.
        let mut s = state();
        s.config.bar.autohide = true;
        for _ in 0..3 {
            s.settle_bars();
            s.now += std::time::Duration::from_secs(1);
        }
        let vm = s.view_model();
        assert!(vm.bars.is_empty() && vm.tray);
    }
}
