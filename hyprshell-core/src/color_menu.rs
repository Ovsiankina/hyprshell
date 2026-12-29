//! The color menu: [`crate::wheel`] as a page of the right panel, in the place
//! of the control menu. A [`Hand`] goes in, an [`Order`] comes out.
//!
//! What the hand picks goes into `config.colors` at once, so every surface
//! recolors during a drag. The file follows when the hand lets go.

use crate::config::{Colors, Does, Mode, SwirlMode};
use crate::controls::{Field, Order, Tile};
use crate::little::LittleView;
use crate::mark::{Mark, MarkView};
use crate::side::Panel;
use crate::state::State;
use crate::view::PlateView;
use crate::wheel::{Arrow, Dot, Group, Harmony, Wheel};

/// What a hand did in the color menu.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    Pick(Group),
    /// The number of a swirl ink, from 0.
    Select(usize),
    /// The pointer on the wheel, from its middle.
    Press(f64, f64),
    Drag(f64, f64),
    Key(Arrow),
    /// A place on the lightness slider, 0 to 1.
    Light(f32),
    /// Steps of the pointer's wheel on it.
    LightStep(f32),
    /// Give the hex field the keyboard.
    Type,
    Typed(String),
    /// Take what was typed.
    Enter,
    Harmony,
    Night,
    /// The next way the paint moves.
    Moves,
    /// Open the list of the programs that follow.
    Programs,
    /// Take the colors of the picture on the wallpaper.
    Picture,
    /// The preset after the one that shows.
    NextPreset,
    /// Keep the colors as a new preset.
    SavePreset,
    Revert,
    Back,
    /// On nothing in particular.
    Rest,
    /// A button or a key went up.
    LetGo,
}

/// One step of lightness, by key or by wheel.
const STEP: f64 = 0.02;

#[derive(Clone, PartialEq, Debug)]
pub struct ColorMenu {
    wheel: Wheel,
    /// What is in the hex field while it has the keyboard.
    typed: Option<String>,
    /// The arrow keys move the lightness and not the dot.
    light: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ColorView {
    /// How far it has gone for the control menu, 0 to 1.
    pub fade: f32,
    pub plates: Vec<PlateView>,
    pub mark: Option<MarkView>,
    pub group: Group,
    pub dots: Vec<Dot>,
    pub selected: usize,
    pub harmony: Harmony,
    pub lightness: f64,
    /// The arrow keys move the lightness.
    pub light: bool,
    pub hex: String,
    /// The hex field has the keyboard.
    pub typing: bool,
    pub note: String,
    pub night: bool,
    pub moves: SwirlMode,
    /// How many programs follow.
    pub programs: String,
    /// The little menu with the programs, until it has left.
    pub little: Option<LittleView>,
    /// There is a picture whose colors it could take.
    pub picture: bool,
    /// The preset the colors are, or that they are none.
    pub preset: String,
    pub can_save: bool,
    pub can_revert: bool,
}

impl ColorMenu {
    pub(crate) fn new(colors: &Colors) -> Self {
        Self { wheel: Wheel::new(colors), typed: None, light: false }
    }

    pub fn typing(&self) -> bool {
        self.typed.is_some()
    }

    /// `false` when nothing was typed.
    pub(crate) fn end_typing(&mut self) -> bool {
        self.typed.take().is_some()
    }
}

impl State {
    /// A hand in the color menu.
    pub fn colors(&mut self, hand: Hand) -> Order {
        // The arrows are not the wheel's while the list of programs lies over it.
        let covered = self.controls.menu.as_ref().is_some_and(|m| m.open && m.tile == Tile::Colors);
        if !self.color_open() || covered && matches!(hand, Hand::Key(_)) {
            return Order::Nothing;
        }
        let Some(menu) = &mut self.color else { return Order::Nothing };
        let wheel = &mut menu.wheel;
        // A hand anywhere else takes what stands in the field, as enter does.
        if !matches!(hand, Hand::Type | Hand::Typed(_) | Hand::Key(_) | Hand::LetGo)
            && let Some(typed) = menu.typed.take()
        {
            wheel.set_hex(&typed);
        }
        if matches!(hand, Hand::Light(_) | Hand::LightStep(_) | Hand::Press(..) | Hand::Select(_) | Hand::Pick(_) | Hand::Type) {
            menu.light = matches!(hand, Hand::Light(_) | Hand::LightStep(_));
        }
        let mut order = Order::Nothing;
        match hand {
            Hand::Pick(group) => wheel.pick(group),
            Hand::Select(dot) => wheel.select(dot),
            Hand::Press(x, y) => wheel.press(x, y),
            Hand::Drag(x, y) => wheel.drag(x, y),
            // They are the field's.
            Hand::Key(_) if menu.typed.is_some() => {}
            Hand::Key(arrow) if menu.light => {
                let up = matches!(arrow, Arrow::Right | Arrow::Up);
                wheel.set_lightness(wheel.lightness() + if up { STEP } else { -STEP });
            }
            Hand::Key(arrow) => wheel.nudge(arrow),
            Hand::Light(to) => wheel.set_lightness((f64::from(to) * 100.0).round() / 100.0),
            Hand::LightStep(by) => wheel.set_lightness(wheel.lightness() + STEP * f64::from(by)),
            Hand::Type => {
                menu.typed = Some(wheel.hex());
                order = Order::Type(Field::Hex);
            }
            Hand::Typed(ref text) => menu.typed = Some(text.clone()),
            Hand::Harmony => {
                let next = Harmony::ALL.iter().position(|h| *h == wheel.harmony()).map_or(0, |i| i + 1);
                wheel.set_harmony(Harmony::ALL[next % Harmony::ALL.len()]);
            }
            Hand::Night => wheel.set_mode(match self.config.colors.mode {
                Mode::Day => Mode::Night,
                Mode::Night => Mode::Day,
            }),
            Hand::NextPreset => wheel.next_preset(),
            Hand::SavePreset => wheel.save_preset(),
            Hand::Revert => wheel.revert(),
            Hand::Enter | Hand::Rest | Hand::LetGo | Hand::Back | Hand::Moves | Hand::Programs | Hand::Picture => {}
        }
        self.config.colors = wheel.colors().clone();
        match hand {
            Hand::Back => self.swap_colors(),
            Hand::Moves => {
                // On from what is to be seen; game mode has no say in it then.
                let at = SwirlMode::ALL.iter().position(|m| *m == self.swirl_mode()).map_or(0, |i| i + 1);
                self.game_mode.let_go(Does::Paint);
                self.config.swirl.mode = SwirlMode::ALL[at % SwirlMode::ALL.len()];
                order = Order::Save;
            }
            Hand::Programs => self.open_programs(),
            Hand::Picture => {
                self.colors_from_picture(true, None);
                self.sync_colors();
                order = Order::Save;
            }
            // Nothing goes up after these, and a preset is kept at once.
            Hand::LetGo | Hand::Enter | Hand::LightStep(_) | Hand::SavePreset if self.colors_changed() => order = Order::Save,
            _ => {}
        }
        order
    }

    /// The little menu that is there is the color menu's.
    pub(crate) fn programs_there(&self) -> bool {
        self.controls.menu.as_ref().is_some_and(|m| m.tile == Tile::Colors)
    }

    /// Whether the file has to follow. It says so once.
    pub fn colors_changed(&mut self) -> bool {
        self.color.as_mut().is_some_and(|m| m.wheel.release().is_some())
    }

    /// The config was read again.
    pub(crate) fn sync_colors(&mut self) {
        if self.color_open()
            && let Some(menu) = &mut self.color
        {
            menu.wheel.sync(&self.config.colors);
            self.config.colors = menu.wheel.colors().clone();
        }
    }

    pub(crate) fn color_view(&self, panel: &Panel) -> Option<ColorView> {
        let (page, menu) = (&panel.color.as_ref()?.page, self.color.as_ref()?);
        let (fade, wheel) = (page.fade.value(self.now), &menu.wheel);
        (fade < 1.0).then(|| ColorView {
            fade,
            plates: PlateView::all(page, self.now),
            mark: page.mark.as_ref().and_then(Mark::view),
            group: wheel.group(),
            dots: wheel.dots(),
            selected: wheel.selected(),
            harmony: wheel.harmony(),
            lightness: wheel.lightness(),
            light: menu.light,
            hex: menu.typed.clone().unwrap_or_else(|| wheel.hex()),
            typing: menu.typed.is_some(),
            note: wheel.note(),
            night: self.config.colors.mode == Mode::Night,
            moves: self.swirl_mode(),
            programs: self.config.apps.says(),
            little: self.controls.little_view(&panel.output, self.now, &self.config).filter(|_| self.programs_there()),
            picture: self.picture_shows(),
            preset: wheel.preset().to_string(),
            can_save: wheel.can_save(),
            can_revert: wheel.can_revert(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::controls::Tile;
    use crate::side::Side;
    use std::time::Duration;

    fn open() -> State {
        let time = ClockTime { hour: 9, minute: 0, second: 0, nanos: 0 };
        let mut s = State::new(Config::with_bar(), time, Default::default());
        s.monitor_added("H1", (1920, 1080));
        s.open_side(Side::Right, "H1");
        s.advance(Duration::from_secs(2));
        assert_eq!(s.press_tile(Tile::Colors), Order::Nothing);
        s.advance(Duration::from_secs(4));
        s
    }

    fn view(s: &State) -> ColorView {
        s.view_model().sides[&("H1".to_string(), Side::Right)].color.clone().unwrap()
    }

    #[test]
    fn it_takes_the_control_menu_s_place_and_gives_it_back() {
        let mut s = open();
        let vm = s.view_model();
        let side = &vm.sides[&("H1".to_string(), Side::Right)];
        assert!(side.control.is_none() && side.color.is_some() && side.open);
        assert!(vm.colors && !vm.control, "the readers of the control menu rest");
        assert_eq!(side.color.as_ref().unwrap().mark.as_ref().map(|m| m.which), Some(crate::mark::Which::Brain));
        assert!(!vm.motion);
        s.colors(Hand::Back);
        s.advance(Duration::from_secs(6));
        let vm = s.view_model();
        let side = &vm.sides[&("H1".to_string(), Side::Right)];
        assert!(side.control.is_some() && side.color.is_none());
        assert!(vm.control && !vm.colors);
        assert_eq!(s.colors(Hand::Revert), Order::Nothing, "it takes no input any more");
    }

    #[test]
    fn a_drag_recolors_everything_and_the_file_follows_on_release() {
        let mut s = open();
        s.colors(Hand::Pick(Group::Accent));
        assert_eq!(s.colors(Hand::LetGo), Order::Nothing, "nothing changed");
        assert_eq!(s.colors(Hand::Press(58.0, 0.0)), Order::Nothing);
        assert_eq!(s.colors(Hand::Drag(0.0, 58.0)), Order::Nothing);
        let accent = s.config.colors.accent.expect("custom now");
        let vm = s.view_model();
        assert_eq!(vm.bars["H1"].palette.accent_fill, accent);
        assert_eq!(vm.walls["H1"].palette.accent_fill, accent);
        assert_eq!(s.colors(Hand::LetGo), Order::Save);
        assert_eq!(s.colors(Hand::LetGo), Order::Nothing, "once");
        s.colors(Hand::Revert);
        assert_eq!(s.config.colors, Colors::default());
        assert_eq!(s.colors(Hand::LetGo), Order::Save);
    }

    #[test]
    fn the_paint_moves_another_way_at_once_and_game_mode_lets_go_of_it() {
        let mut s = open();
        assert_eq!((view(&s).moves, s.colors(Hand::Moves)), (SwirlMode::Panel, Order::Save));
        assert_eq!((view(&s).moves, s.config.swirl.mode), (SwirlMode::Screen, SwirlMode::Screen));
        (s.config.game.mode.does, s.game_mode.on) = (vec![Does::Paint], true);
        s.follow_game_mode();
        assert_eq!(view(&s).moves, SwirlMode::Still, "what is to be seen");
        s.colors(Hand::Moves);
        assert_eq!((view(&s).moves, s.config.swirl.mode), (SwirlMode::Panel, SwirlMode::Panel));
    }

    #[test]
    fn the_list_of_programs_lies_over_the_menu_and_esc_takes_it_away_first() {
        use crate::little::{Choice, Hand as Little};
        use crate::programs::Program;
        let mut s = open();
        assert_eq!((view(&s).programs.as_str(), view(&s).little.is_some()), ("all 4", false));
        assert_eq!(s.colors(Hand::Programs), Order::Nothing);
        s.advance(Duration::from_secs(5));
        let little = view(&s).little.unwrap();
        assert_eq!((little.title, little.slide, little.dim), ("programs", 0.0, 0.0));
        let rows: Vec<_> = little.options.iter().map(|o| (o.name.as_str(), o.value, o.apart)).collect();
        assert_eq!(rows[0], ("gtk", Choice::Says { on: true, word: "when a program opens" }, false));
        assert_eq!(rows[3], ("vs code", Choice::Says { on: true, word: "at once" }, false));
        assert_eq!(rows[4], ("editors stay dark", Choice::Switch { on: true, narrow: false }, true));
        assert_eq!(little.small, Some("kitty and vs code keep their dark ground by day."));
        assert_eq!(s.little(Little::Follow(Program::Qt)), Order::Save);
        assert_eq!(s.little(Little::EditorsDark), Order::Save);
        assert_eq!((view(&s).programs.as_str(), s.config.apps.editors_dark), ("3 of 4", false));
        let before = s.config.colors.clone();
        s.colors(Hand::Key(Arrow::Right));
        assert_eq!(s.config.colors, before, "the wheel is covered");
        assert!(s.back());
        assert!(s.color_open() && s.view_model().motion);
        s.advance(Duration::from_secs(6));
        assert!(view(&s).little.is_none() && !s.view_model().motion);
        assert!(!s.back(), "then the panel");
        // It leaves with the panel, and does not come back in the control menu.
        s.colors(Hand::Programs);
        s.close_side(Side::Right);
        assert!(!s.controls.menu.as_ref().unwrap().open);
        assert_eq!(s.colors(Hand::Programs), Order::Nothing);
    }

    #[test]
    fn a_reload_during_a_drag_leaves_the_dot_in_the_hand() {
        let mut s = open();
        s.colors(Hand::Press(58.0, 0.0));
        s.colors(Hand::LetGo);
        let written = s.config.clone();
        s.colors(Hand::Drag(0.0, 58.0));
        let held = s.config.colors.clone();
        s.set_config(Ok(written));
        assert_eq!(s.config.colors, held);
        s.set_config(Ok(Config::default()));
        assert_eq!(s.config.colors, Colors::default(), "an edit by hand wins");
        assert!(!view(&s).can_revert);
    }

    #[test]
    fn a_preset_is_written_once_and_shown_at_once() {
        let mut s = open();
        assert_eq!((view(&s).preset.as_str(), view(&s).can_save), ("default", false));
        assert_eq!(s.colors(Hand::SavePreset), Order::Nothing, "there is nothing to keep");
        s.colors(Hand::Pick(Group::Accent));
        s.colors(Hand::Type);
        s.colors(Hand::Typed("123456".into()));
        assert_eq!(s.colors(Hand::SavePreset), Order::Save, "what stands in the field counts");
        assert_eq!(s.colors(Hand::LetGo), Order::Nothing, "the button's way up has no second write");
        assert_eq!((view(&s).preset.as_str(), view(&s).can_save), ("preset 1", false));
        assert_eq!(s.colors(Hand::NextPreset), Order::Nothing);
        assert_eq!((view(&s).preset.as_str(), s.config.colors.accent), ("default", None), "it shows before it is written");
        assert_eq!(s.colors(Hand::LetGo), Order::Save);
        assert_eq!(s.colors(Hand::LetGo), Order::Nothing);
        s.colors(Hand::NextPreset);
        assert_eq!(s.view_model().bars["H1"].palette.accent_fill.hex(), "#123456");
        // Renamed in the file while the menu is open.
        s.colors(Hand::LetGo);
        let mut config = s.config.clone();
        config.colors.preset[0].name = "sea".into();
        s.set_config(Ok(config));
        assert_eq!(view(&s).preset, "sea");
    }

    #[test]
    fn the_hex_field_is_taken_by_enter_or_a_hand_elsewhere_and_not_by_esc() {
        let mut s = open();
        assert_eq!(s.colors(Hand::Type), Order::Type(Field::Hex));
        assert!(s.view_model().sides[&("H1".to_string(), Side::Right)].typing);
        s.colors(Hand::Typed("#fa0".into()));
        assert_eq!((view(&s).hex.as_str(), view(&s).typing), ("#fa0", true));
        s.colors(Hand::Key(Arrow::Left));
        assert_eq!(s.config.colors, Colors::default(), "the arrows are the field's");
        assert_eq!(s.colors(Hand::Enter), Order::Save);
        assert_eq!((view(&s).hex.as_str(), view(&s).typing), ("#FFAA00", false));

        s.colors(Hand::Type);
        s.colors(Hand::Typed("123456".into()));
        s.colors(Hand::Rest);
        assert_eq!(view(&s).hex, "#123456");
        s.colors(Hand::Type);
        s.colors(Hand::Typed("nonsense".into()));
        assert!(s.back(), "esc leaves the field");
        assert_eq!(view(&s).hex, "#123456");
        assert!(!s.back());
    }

    #[test]
    fn arrows_go_to_what_the_hand_was_on_last() {
        let mut s = open();
        let hex = view(&s).hex;
        s.colors(Hand::Key(Arrow::Right));
        assert_eq!(view(&s).hex, "#7B1FD0");
        s.colors(Hand::Key(Arrow::Left));
        assert_eq!(view(&s).hex, hex);
        s.colors(Hand::Light(0.301));
        assert_eq!(view(&s).lightness, 0.3);
        s.colors(Hand::Key(Arrow::Up));
        assert!((view(&s).lightness - 0.32).abs() < 1e-9);
        assert_eq!(s.colors(Hand::LightStep(-1.0)), Order::Save);
        assert!((view(&s).lightness - 0.3).abs() < 1e-9);
    }
}
