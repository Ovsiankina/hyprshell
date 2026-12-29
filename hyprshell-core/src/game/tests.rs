use super::panel::tests::sample;
use super::*;
use crate::system::{Act, Signal};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A shell around a menu, with a clock to turn.
struct Bench {
    game: Game,
    kept: Kept,
    audio: Option<Audio>,
    now: Duration,
}

impl Bench {
    fn new() -> Bench {
        Bench { game: Game::new("H1", (1920, 1080)), kept: Kept::default(), audio: None, now: ms(1000) }
    }

    fn with<T>(&mut self, f: impl FnOnce(&mut Game, &mut Around) -> T) -> T {
        let mut around = Around {
            tools: &Tool::ALL,
            kept: &mut self.kept,
            audio: self.audio.as_ref(),
            now: self.now,
            paint: self.now,
            pace: Pace::DESIGN,
        };
        f(&mut self.game, &mut around)
    }

    fn click(&mut self, spot: Spot) -> Option<Ask> {
        let ask = self.with(|g, a| g.press(spot, (5.0, 5.0), (105.0, 205.0), a));
        self.game.release();
        ask
    }

    fn key(&mut self, key: Key) -> Option<Ask> {
        self.with(|g, a| g.key(key, a))
    }

    fn open(mut self) -> Bench {
        self.with(|g, a| g.open(a));
        self.now += ms(5000);
        self
    }

    fn gone(&self) -> bool {
        self.game.gone(&Tool::ALL, &self.kept, self.now)
    }
}

#[test]
fn it_opens_fast_and_leaves_nothing_behind() {
    let mut b = Bench::new();
    b.with(|g, a| g.open(a));
    let at = |b: &Bench, now: u64| {
        let g = &b.game;
        (g.scrim.value(ms(now)), g.wide.value(ms(now)), g.tabs[4].value(ms(now)), g.card(Tool::System).roll.value(ms(now)))
    };
    assert_eq!(at(&b, 1000), (1.0, 1.0, 1.0, 1.0));
    // The controls are home long before the strip.
    let (_, wide, tab, roll) = at(&b, 1180);
    assert!(wide > 0.8 && tab == 0.0 && roll == 0.0);
    assert!(b.game.running(ms(1779)) && !b.game.running(ms(1781)));

    b.now = ms(1100);
    let before = at(&b, 1100);
    b.with(|g, a| g.close(a));
    assert_eq!(at(&b, 1100), before, "turned around in place");
    b.now = ms(1359);
    assert!(!b.gone() && b.game.running(b.now));
    b.now = ms(1360);
    assert!(b.gone() && !b.game.running(b.now));
}

#[test]
fn a_tab_turns_a_tool_off_and_it_stays_off() {
    let mut b = Bench::new().open();
    assert_eq!(b.click(Spot::Tab(Tool::Mixer)), None);
    assert!(!b.kept.is_on(Tool::Mixer) && !b.game.shows(Tool::Mixer));
    assert!(!b.game.card(Tool::Mixer).gone(b.now), "it fades");
    b.now += ms(90);
    assert!(b.game.card(Tool::Mixer).gone(b.now));
    b.with(|g, a| g.close(a));
    b.now += ms(1000);
    b.with(|g, a| g.open(a));
    assert!(!b.game.shows(Tool::Mixer) && b.game.shows(Tool::Recorder));
    b.click(Spot::Close(Tool::Recorder));
    assert!(!b.kept.is_on(Tool::Recorder));
    b.click(Spot::Tab(Tool::Mixer));
    assert_eq!(b.game.cards.last().unwrap().tool, Tool::Mixer, "the last one switched on is on top");
}

#[test]
fn what_is_pinned_stays_and_its_paint_stands_still() {
    let mut b = Bench::new().open();
    b.click(Spot::Pin(Tool::Recorder));
    b.with(|g, a| g.close(a));
    let closed = b.now;
    b.now += ms(10_000);
    assert!(!b.gone() && b.game.shows(Tool::Recorder) && !b.game.shows(Tool::System));
    assert!(!b.game.framed(b.now) && !b.game.running(b.now), "nothing asks for a frame");
    assert_eq!(b.game.paint(b.now), closed);
    b.with(|g, a| g.open(a));
    assert_eq!(b.game.paint(b.now), closed, "and it goes on from there");
    assert!(!b.game.card(Tool::Recorder).running(b.now), "it does not arrive twice");
    b.with(|g, a| g.close(a));
    // Its cross works without the menu.
    b.click(Spot::Close(Tool::Recorder));
    b.now += ms(1000);
    assert!(b.gone());
}

#[test]
fn a_pinned_crosshair_is_only_the_crosshair() {
    let mut b = Bench::new().open();
    assert!(b.game.aims(&Tool::ALL, &b.kept));
    b.click(Spot::Pin(Tool::Crosshair));
    b.with(|g, a| g.close(a));
    b.now += ms(1000);
    assert!(b.game.aims(&Tool::ALL, &b.kept) && !b.gone());
    assert!(b.game.cards.iter().all(|c| c.gone(b.now)));
    assert!(!b.game.aims(&[Tool::System], &b.kept), "not one of the config's tools");
}

#[test]
fn a_header_drags_its_card_and_the_screen_holds_it() {
    let mut b = Bench::new().open();
    assert_eq!(b.game.place(Tool::System, &b.kept), (484.0, 104.0));
    b.with(|g, a| g.press(Spot::Header(Tool::Recorder), (10.0, 4.0), (62.0, 120.0), a));
    assert_eq!(b.game.cards.last().unwrap().tool, Tool::Recorder);
    b.with(|g, a| g.drag((162.4, 220.0), a));
    assert_eq!(b.game.place(Tool::Recorder, &b.kept), (140.0, 204.0));
    b.with(|g, a| g.drag((9000.0, 9000.0), a));
    assert_eq!(b.game.place(Tool::Recorder, &b.kept), (1540.0, 1000.0));
    b.with(|g, a| g.drag((-50.0, -50.0), a));
    assert_eq!(b.game.place(Tool::Recorder, &b.kept), (0.0, 0.0));
    b.game.release();
    b.with(|g, a| g.drag((500.0, 500.0), a));
    assert_eq!(b.game.place(Tool::Recorder, &b.kept), (0.0, 0.0), "let go");
    // A monitor too small for it: the left edge wins.
    b.game.size = (1280, 720);
    assert_eq!(b.game.place(Tool::System, &b.kept).0, 0.0);
}

fn channel(node: Node, label: &str, volume: f32) -> Channel {
    Channel { node, label: label.into(), volume, muted: false }
}

#[test]
fn a_slider_moves_in_steps_and_holds_its_value() {
    let mut b = Bench::new().open();
    let mut audio = Audio::default();
    audio.playing.push(channel(Node::Playing(vec![7]), "mpv", 0.52));
    b.audio = Some(audio);
    // The spot is the row; its dots begin `DOTS` into it and are `DASH` wide.
    let press = |b: &mut Bench, x: f32| b.with(|g, a| g.press(Spot::App(0), (DOTS + x, 5.0), (300.0 + x, 500.0), a));
    assert_eq!(press(&mut b, -100.0), None, "the name of the row is no handle");
    assert_eq!(press(&mut b, DASH + 2.0), None, "nor is what lies after the dots");
    assert_eq!(b.with(|g, a| g.drag((900.0, 0.0), a)), None, "and nothing is held");
    assert_eq!(press(&mut b, 67.0), Some(Ask::Volume(Node::Playing(vec![7]), 0.5)));
    assert_eq!(b.with(|g, a| g.drag((368.0, 0.0), a)), None, "the same step again");
    assert_eq!(b.with(|g, a| g.drag((900.0, 0.0), a)), Some(Ask::Volume(Node::Playing(vec![7]), 1.0)));
    b.game.release();
    let shown = |b: &Bench| b.game.volume(&b.audio.as_ref().unwrap().playing[0], b.now);
    assert_eq!(shown(&b), 1.0, "the reading still says 0.52");
    b.now += ms(600);
    assert_eq!(shown(&b), 0.52);
    assert_eq!(b.with(|g, a| g.scroll(Spot::App(0), -1.0, a)), Some(Ask::Volume(Node::Playing(vec![7]), 0.45)));
    assert_eq!(b.click(Spot::App(3)), None, "an app that just left");

    b.with(|g, a| g.press(Spot::Size, (DOTS + DASH - 1.0, 0.0), (400.0, 0.0), a));
    assert_eq!(b.kept.size, 1.0);
}

#[test]
fn tab_walks_the_small_tools_and_comes_back_to_the_list() {
    let mut b = Bench::new().open();
    b.game.panel.apply(sample(3), b.now);
    b.game.panel.apply(sample(3), b.now);
    b.key(Key::Char('j'));
    assert_eq!(b.game.panel.system.table.selected().unwrap().pid, 2);
    b.key(Key::Tab(-1));
    assert_eq!(b.game.focus, Some(Spot::Size));
    b.key(Key::Right);
    assert_eq!(b.kept.size, 0.45);
    b.key(Key::Char('j'));
    assert_eq!(b.game.panel.system.table.selected().unwrap().pid, 2, "not a key of a slider");
    b.key(Key::Tab(-1));
    b.key(Key::Left);
    assert_eq!(b.kept.shape, Shape::Dot, "round the end");
    b.key(Key::Tab(1));
    b.key(Key::Tab(1));
    assert_eq!(b.game.focus, None);
    b.key(Key::Tab(1));
    assert_eq!(b.game.focus, Some(Spot::Capture(Kind::Picture, Extent::Area)));
    assert_eq!(b.key(Key::Enter), Some(Ask::Capture(Kind::Picture, Extent::Area)));
    assert!(!b.game.open, "snip takes over");
}

#[test]
fn terminate_asks_first_and_another_choice_takes_it_back() {
    let mut b = Bench::new().open();
    b.game.panel.apply(sample(3), b.now);
    b.game.panel.apply(sample(3), b.now);
    let sure = |b: &Bench| b.game.panel.view.detail.as_ref().unwrap().sure;
    assert_eq!(b.key(Key::Char('t')), None);
    assert_eq!(sure(&b), None, "nobody picked the first row");
    b.key(Key::Char('g'));
    assert_eq!(b.key(Key::Char('t')), None);
    assert_eq!(sure(&b), Some(End::Terminate));
    b.key(Key::Char('j'));
    assert_eq!(sure(&b), None);
    assert_eq!(b.key(Key::Char('t')), None);
    b.now += ms(2500);
    b.game.panel.refresh(b.now);
    assert_eq!(sure(&b), None, "too late");
    assert_eq!(b.click(Spot::End(End::Kill)), None);
    let Some(Ask::Order(order)) = b.key(Key::Char('K')) else { panic!("the second press acts") };
    assert_eq!((order.pid, order.act), (2, Act::Signal(Signal::Kill)));
}

#[test]
fn the_filter_takes_the_letters_until_it_is_left() {
    let mut b = Bench::new().open();
    b.game.panel.apply(sample(20), b.now);
    b.game.panel.apply(sample(20), b.now);
    assert_eq!(b.key(Key::Char('/')), Some(Ask::Filter));
    assert_eq!(b.key(Key::Char('t')), None);
    b.game.filter("p7".into(), b.now);
    assert_eq!(b.game.panel.view.count, "1 of 20");
    b.key(Key::Enter);
    assert!(!b.game.panel.typing);
    assert_eq!(b.game.panel.system.table.selected().unwrap().pid, 7);
    b.key(Key::Char('f'));
    b.key(Key::Escape);
    assert_eq!(b.game.panel.view.count, "20 of 20");
    assert!(b.game.open);
    b.key(Key::Escape);
    assert!(!b.game.open);
    assert_eq!(b.key(Key::Char('t')), None, "a leaving menu takes no key");
    assert_eq!(b.click(Spot::Filter), None);
}

#[test]
fn a_drag_stays_with_its_app_when_the_list_changes() {
    let mut b = Bench::new().open();
    let playing = |apps: &[(&[u32], &str)]| {
        let mut audio = Audio::default();
        audio.playing.extend(apps.iter().map(|(streams, name)| channel(Node::Playing(streams.to_vec()), name, 0.2)));
        Some(audio)
    };
    b.audio = playing(&[(&[1], "firefox"), (&[2], "mpv"), (&[3], "game")]);
    b.with(|g, a| g.press(Spot::App(1), (DOTS + 67.0, 5.0), (367.0, 500.0), a));
    // The one above it ends, and mpv opens a second stream.
    b.audio = playing(&[(&[2, 9], "mpv"), (&[3], "game")]);
    assert_eq!(b.with(|g, a| g.drag((434.0, 0.0), a)), Some(Ask::Volume(Node::Playing(vec![2, 9]), 1.0)));
    b.audio = playing(&[(&[1], "firefox"), (&[3], "game")]);
    assert_eq!(b.with(|g, a| g.drag((320.0, 0.0), a)), None, "it is gone");
}

#[test]
fn the_mixer_offers_the_next_device() {
    let mut b = Bench::new().open();
    assert_eq!(b.click(Spot::Device), None, "nothing known yet");
    let mut audio = Audio::default();
    audio.outputs = ["a", "b"].map(|n| channel(Node::Output(n.into()), n, 1.0)).to_vec();
    b.audio = Some(audio);
    // No default is known: the first one.
    assert_eq!(b.click(Spot::Device), Some(Ask::Choose(Node::Output("a".into()))));
    b.click(Spot::Inputs(true));
    assert_eq!(b.click(Spot::Device), None, "there is no input");
}
