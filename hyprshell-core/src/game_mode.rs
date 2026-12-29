//! Game mode: one switch for everything that costs frames or attention. What
//! belongs to it is in `[game.mode]`. It lies over the config and changes
//! nothing in it: what was there before is kept in memory and put back, but a
//! value the user changed meanwhile stays as they left it.
//!
//! The saver profile that takes over on a low battery works the same way, so
//! it is here too.

use crate::config::{Does, Starts, SwirlMode};
use crate::control::Power;
use crate::control::power::{PERFORMANCE, SAVER};
use crate::controls::Order;
use crate::osd::{Value, What};
use crate::state::State;
use crate::sysbus::{BusError, Follower, Stop, builder};
use crate::vitals::sysfs::Battery;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use zbus::Address;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct GameMode {
    pub on: bool,
    /// GameMode's daemon counts a game.
    playing: bool,
    /// What it holds now, and whether that is still as it left it.
    taken: BTreeMap<Does, bool>,
    quiet_before: bool,
    profile_before: Option<String>,
    /// The saver took over because the battery is low.
    saver: bool,
    saver_before: Option<String>,
}

/// Who sets the profile without being asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holder {
    Game,
    Battery,
}

impl Holder {
    pub const fn profile(self) -> &'static str {
        match self {
            Holder::Game => PERFORMANCE,
            Holder::Battery => SAVER,
        }
    }
}

/// What to do with the power profile, see [`crate::control::Power`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Turn {
    Next,
    To(String),
    /// Set the holder's, and say what was there: [`State::profile_taken`].
    Take(Holder),
    /// Back to what was there, unless somebody chose another one meanwhile.
    Back(Holder, String),
}

impl GameMode {
    /// This part is on and nobody has touched it since.
    fn holds(&self, part: Does) -> bool {
        self.taken.get(&part) == Some(&true)
    }

    /// The user chose for themselves.
    pub fn let_go(&mut self, part: Does) {
        if let Some(ours) = self.taken.get_mut(&part) {
            *ours = false;
        }
        if part == Does::Performance {
            (self.profile_before, self.saver_before) = (None, None);
        }
    }

    /// The saver took over, or is asked to.
    pub fn saves(&self) -> bool {
        self.saver
    }

    /// Whether Hyprland's effects are to be off.
    pub fn effects_off(&self) -> bool {
        self.taken.contains_key(&Does::Effects)
    }
}

/// Is there while game mode is on, beside Hyprland's sockets: the lock screen
/// is another process, and its dots stand still too. `None` without a session.
pub fn mark() -> Option<PathBuf> {
    Some(crate::hypr::instance_dir().ok()?.join(".hyprshell.game"))
}

/// Blocking.
pub fn set_mark(on: bool, path: &Path) -> std::io::Result<()> {
    match on {
        true => std::fs::write(path, ""),
        false => std::fs::remove_file(path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
}

impl State {
    /// How the paint moves now.
    pub fn swirl_mode(&self) -> SwirlMode {
        if self.game_mode.holds(Does::Paint) { SwirlMode::Still } else { self.config.swirl.mode }
    }

    /// Whether the bars hide by themselves now.
    pub fn bar_hides(&self) -> bool {
        self.config.bar.autohide || self.game_mode.holds(Does::Bar)
    }

    /// How many games GameMode's daemon knows. Only a change counts: one can
    /// turn game mode off by hand and play on.
    pub fn games(&mut self, count: i32) {
        let playing = count > 0;
        if std::mem::replace(&mut self.game_mode.playing, playing) != playing && self.config.game.mode.starts == Starts::WithAGame {
            self.game_mode.on = playing;
            self.say_here(What::GameMode, Value::On(playing));
        }
    }

    /// The shell is about to turn the profile. What it does without being
    /// asked is not said when it comes back.
    pub fn profile_turns(&mut self, turn: &Turn) {
        match turn {
            Turn::Take(holder) => self.profile_hushed = Some(holder.profile().into()),
            Turn::Back(_, before) => self.profile_hushed = Some(before.clone()),
            Turn::Next | Turn::To(_) => self.profile_hushed = None,
        }
    }

    /// The profile is this now, whoever changed it.
    pub fn power_came(&mut self, power: Option<Power>) {
        let (was, is) = (self.controls.power.here().map(|p| p.profile.clone()), power.as_ref().map(|p| p.profile.clone()));
        self.controls.power = power.into();
        let (Some(was), Some(is)) = (was, is) else { return };
        if was != is && self.profile_hushed.as_ref() != Some(&is) {
            self.profile_hushed = None;
            self.say_here(What::Power, Value::Words(Power::word(&is)));
        }
    }

    /// Hyprland already is without its effects when the shell starts.
    pub fn adopt_game_mode(&mut self) {
        self.game_mode.on |= self.config.game.mode.does.contains(&Does::Effects);
    }

    /// Take what belongs to game mode and give back what does not any more.
    /// Called after every change of the switch or of the config.
    pub fn follow_game_mode(&mut self) -> Vec<Order> {
        let mut orders = Vec::new();
        for part in Does::ALL {
            let wanted = self.game_mode.on && self.config.game.mode.does.contains(&part);
            let has = self.game_mode.taken.get(&part).copied();
            match (wanted, has) {
                (true, None) => {
                    self.game_mode.taken.insert(part, true);
                    match part {
                        Does::Effects => orders.push(Order::Effects),
                        Does::Quiet => {
                            self.game_mode.quiet_before = self.notes.quiet();
                            self.notes.set_quiet(true);
                        }
                        Does::Performance => orders.push(Order::Profile(Turn::Take(Holder::Game))),
                        Does::Paint | Does::Bar => {}
                    }
                }
                (false, Some(ours)) => {
                    self.game_mode.taken.remove(&part);
                    match part {
                        Does::Effects => orders.push(Order::Effects),
                        Does::Quiet if ours => self.notes.set_quiet(self.game_mode.quiet_before),
                        Does::Performance => {
                            let before = self.game_mode.profile_before.take();
                            // The saver took over during the game: it gives
                            // back what was there before the game.
                            if self.game_mode.saver_before.as_deref() == Some(PERFORMANCE) && before.is_some() {
                                self.game_mode.saver_before = before;
                            } else if let Some(before) = before {
                                orders.push(Order::Profile(Turn::Back(Holder::Game, before)));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        orders.extend(self.follow_battery());
        orders
    }

    /// The profile is the holder's now, and was `before`.
    pub fn profile_taken(&mut self, holder: Holder, before: String) -> Order {
        let g = &mut self.game_mode;
        let (still, kept) = match holder {
            Holder::Game => (g.holds(Does::Performance), &mut g.profile_before),
            Holder::Battery => (g.saver, &mut g.saver_before),
        };
        match still {
            // It went off before the answer came.
            false => Order::Profile(Turn::Back(holder, before)),
            true => {
                *kept = (before != holder.profile()).then_some(before);
                Order::Nothing
            }
        }
    }

    /// The battery says how it is. What it draws belongs to the profile that
    /// is on.
    pub fn set_battery(&mut self, battery: Battery) -> Vec<Order> {
        if let (Some(watts), Some("discharging")) = (battery.watts, battery.status.as_deref()) {
            // Without a daemon there is one profile, and it has no name.
            let profile = self.controls.power.here().map_or(String::new(), |p| p.profile.clone());
            self.controls.drain.learn(&profile, watts);
        }
        self.controls.battery = Some(battery);
        self.follow_battery().into_iter().collect()
    }

    fn follow_battery(&mut self) -> Option<Order> {
        let battery = self.controls.battery.as_ref()?;
        let limit = self.config.battery.saver_below as f32;
        let empties = battery.status.as_deref() == Some("discharging");
        let g = &mut self.game_mode;
        if !g.saver && limit > 0.0 && empties && battery.percent <= limit {
            g.saver = true;
            return Some(Order::Profile(Turn::Take(Holder::Battery)));
        }
        // Two points above it: a reading that wobbles does not switch.
        if g.saver && (limit == 0.0 || !empties || battery.percent >= limit + 2.0) {
            g.saver = false;
            return Some(Order::Profile(Turn::Back(Holder::Battery, g.saver_before.take()?)));
        }
        None
    }
}

impl Power {
    /// Do that, and say what holds then and what did before. Blocking.
    pub fn turned(turn: &Turn) -> Result<(String, Power), String> {
        let was = Power::read().ok_or("power-profiles-daemon does not run")?;
        let to = match turn {
            Turn::Next => None,
            Turn::To(name) => Some(name.as_str()),
            Turn::Take(holder) => Some(holder.profile()),
            Turn::Back(holder, _) if was.profile != holder.profile() => return Ok((was.profile.clone(), was)),
            Turn::Back(_, name) => Some(name.as_str()),
        };
        Ok((was.profile, Power::turn(to)?))
    }
}

const SERVICE: &str = "com.feralinteractive.GameMode";
const PATH: &str = "/com/feralinteractive/GameMode";

/// How many games GameMode's daemon knows: first now, then after every
/// change. It is never started from here; while it does not run there is none.
pub struct GameReader(Follower, bool);

impl GameReader {
    /// `None` in a dry run on the user's own session bus.
    pub fn connect() -> Result<Self, BusError> {
        let (builder, socket) = builder(Address::session()?)?;
        let conn = builder.method_timeout(Duration::from_secs(5)).max_queued(64).build()?;
        Ok(Self(Follower::one(conn, socket, SERVICE, PATH)?, true))
    }

    pub fn allowed() -> bool {
        crate::control::dry::session_allowed()
    }

    pub fn stop(&self) -> Stop {
        self.0.stop()
    }
}

impl Iterator for GameReader {
    type Item = Result<i32, BusError>;

    fn next(&mut self) -> Option<Self::Item> {
        if !std::mem::take(&mut self.1) && let Err(e) = self.0.step()? {
            return Some(Err(e));
        }
        Some(Ok(self.0.objects.get(PATH, SERVICE, "ClientCount").unwrap_or(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::control::power::tests::power;
    use crate::controls::{Known, Tile};

    fn state(does: &[Does]) -> State {
        let mut c = Config::with_bar();
        c.game.mode.does = does.to_vec();
        State::new(c, ClockTime::hms(10, 9, 30), chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap())
    }

    fn press(s: &mut State) -> Vec<Order> {
        assert_eq!(s.press_tile(Tile::GameMode), Order::GameMode);
        s.follow_game_mode()
    }

    const TAKE: Order = Order::Profile(Turn::Take(Holder::Game));

    fn back(to: &str) -> Order {
        Order::Profile(Turn::Back(Holder::Game, to.into()))
    }

    #[test]
    fn it_takes_everything_and_puts_it_back() {
        let mut s = state(&Does::ALL);
        let config = s.config.clone();
        assert_eq!(press(&mut s), [Order::Effects, TAKE]);
        assert!(s.game_mode.effects_off() && s.notes.quiet() && s.bar_hides());
        assert_eq!((s.swirl_mode(), &s.config), (SwirlMode::Still, &config), "nothing is written over the user's own");
        assert_eq!(s.profile_taken(Holder::Game, "balanced".into()), Order::Nothing);
        assert_eq!(s.follow_game_mode(), [], "once is enough");
        assert_eq!(press(&mut s), [Order::Effects, back("balanced")]);
        assert!(!s.game_mode.effects_off() && !s.notes.quiet() && !s.bar_hides());
        assert_eq!(s.swirl_mode(), SwirlMode::Panel);
    }

    #[test]
    fn what_was_on_before_stays_on() {
        let mut s = state(&Does::ALL);
        s.notes.set_quiet(true);
        s.config.bar.autohide = true;
        s.config.swirl.mode = SwirlMode::Still;
        press(&mut s);
        assert_eq!(s.profile_taken(Holder::Game, "performance".into()), Order::Nothing);
        assert_eq!(press(&mut s), [Order::Effects], "it was fast before");
        assert!(s.notes.quiet() && s.bar_hides() && s.swirl_mode() == SwirlMode::Still);
    }

    #[test]
    fn what_the_user_changed_meanwhile_stays() {
        let mut s = state(&Does::ALL);
        press(&mut s);
        s.profile_taken(Holder::Game, "balanced".into());
        s.press_tile(Tile::Quiet);
        assert!(!s.notes.quiet());
        s.press_tile(Tile::Quiet);
        s.press_tile(Tile::Bar);
        assert!(!s.bar_hides(), "it goes away from what is on screen");
        s.controls.power = Known::Here(power("performance"));
        assert_eq!(s.press_tile(Tile::PowerProfile), Order::Profile(Turn::Next));
        let mut c = s.config.clone();
        c.swirl.mode = SwirlMode::Screen;
        s.set_config(Ok(c));
        assert_eq!(s.swirl_mode(), SwirlMode::Screen);
        assert_eq!(s.follow_game_mode(), [], "nothing is taken twice");
        assert_eq!(press(&mut s), [Order::Effects]);
        assert!(s.notes.quiet() && !s.bar_hides() && s.swirl_mode() == SwirlMode::Screen);
    }

    #[test]
    fn a_part_can_come_and_go_while_it_is_on() {
        let mut s = state(&[Does::Quiet]);
        assert_eq!(press(&mut s), []);
        s.config.game.mode.does = vec![Does::Performance];
        assert_eq!(s.follow_game_mode(), [TAKE]);
        assert!(!s.notes.quiet());
        // Off again before the daemon has answered.
        assert_eq!(press(&mut s), []);
        assert_eq!(s.profile_taken(Holder::Game, "balanced".into()), back("balanced"));
    }

    #[test]
    fn it_starts_and_ends_with_a_game() {
        let mut s = state(&[]);
        s.games(0);
        assert!(!s.game_mode.on);
        s.games(1);
        assert!(s.game_mode.on);
        press(&mut s);
        s.games(2);
        assert!(!s.game_mode.on, "turned off by hand, with the game still there");
        s.games(0);
        press(&mut s);
        s.games(0);
        assert!(s.game_mode.on, "turned on by hand, without one");
        s.games(1);
        s.games(0);
        assert!(!s.game_mode.on);
        s.config.game.mode.starts = Starts::ByHand;
        s.games(1);
        assert!(!s.game_mode.on);
    }

    fn battery(percent: f32, status: &str) -> Battery {
        Battery { percent, charging: status == "charging", name: None, status: Some(status.into()), watts: Some(10.0), hours: Some(1.0), health: None }
    }

    #[test]
    fn the_saver_takes_over_on_a_low_battery() {
        let take = Order::Profile(Turn::Take(Holder::Battery));
        let back = |to: &str| Order::Profile(Turn::Back(Holder::Battery, to.into()));
        let mut s = state(&[Does::Performance]);
        assert_eq!(s.set_battery(battery(21.0, "discharging")), []);
        assert_eq!(s.set_battery(battery(20.0, "discharging")), [take]);
        s.profile_taken(Holder::Battery, "balanced".into());
        assert_eq!(s.set_battery(battery(21.0, "discharging")), [], "a reading that wobbles");
        assert_eq!(s.set_battery(battery(21.0, "charging")), [back("balanced")]);
        // The game ends while the saver is on.
        press(&mut s);
        s.profile_taken(Holder::Game, "balanced".into());
        s.set_battery(battery(20.0, "discharging"));
        s.profile_taken(Holder::Battery, "performance".into());
        assert_eq!(press(&mut s), []);
        s.config.battery.saver_below = 0;
        assert_eq!(s.follow_game_mode(), [back("balanced")], "the switch gives it back too");
        assert_eq!(s.set_battery(battery(3.0, "discharging")), []);
    }

    /// GameMode's daemon on a bus of the test's own.
    #[test]
    fn the_daemon_says_when_a_game_runs() {
        use crate::sysbus::testing::Bus;
        use zbus::blocking::connection::Builder;
        struct Daemon(i32);
        #[zbus::interface(name = "com.feralinteractive.GameMode")]
        impl Daemon {
            #[zbus(property)]
            fn client_count(&self) -> i32 {
                self.0
            }
        }
        let bus = Bus::start();
        let connect = || Builder::address(bus.address.as_str()).unwrap().build().unwrap();
        let mut games = GameReader(Follower::one(connect(), None, SERVICE, PATH).unwrap(), true);
        let mut next = || games.next().unwrap().unwrap();
        assert_eq!(next(), 0, "nobody serves it");
        let daemon = connect();
        daemon.object_server().at(PATH, Daemon(1)).unwrap();
        daemon.request_name(SERVICE).unwrap();
        assert_eq!(next(), 1);
        let served = daemon.object_server().interface::<_, Daemon>(PATH).unwrap();
        served.get_mut().0 = 3;
        zbus::block_on(served.get().client_count_changed(served.signal_emitter())).unwrap();
        assert_eq!(next(), 3);
        daemon.release_name(SERVICE).unwrap();
        assert_eq!(next(), 0, "it left with its games");
    }
}
