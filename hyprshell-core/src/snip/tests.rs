use super::*;
use crate::config::{self, Ocr};
use crate::hypr::{Client, Layer, Monitor, WorkspaceRef};
use crate::motion::Pace;
use chrono::{NaiveDate, NaiveDateTime};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SCREEN: (i32, i32) = (1920, 1080);

fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn monitor(scale: f64) -> Monitor {
    Monitor {
        id: 1,
        name: "DP-3".into(),
        width: 1920,
        height: 1080,
        x: 1000,
        y: 200,
        scale,
        active_workspace: WorkspaceRef { id: 2, name: "2".into() },
        ..Default::default()
    }
}

fn client(class: &str, x: i32, y: i32, w: i32, h: i32) -> Client {
    let workspace = WorkspaceRef { id: 2, name: "2".into() };
    Client { class: class.into(), workspace, monitor: 1, at: (x, y), size: (w, h), ..Default::default() }
}

fn layer(namespace: &str, level: u8, x: i32, y: i32, w: i32, h: i32) -> Layer {
    Layer { monitor: "DP-3".into(), level, namespace: namespace.into(), x, y, w, h, alpha: 1.0, pid: 7 }
}

/// Two windows side by side, as in the reference.
fn screen() -> Screen {
    let clients = [client("kitty", 1016, 216, 936, 1016), client("Zen", 1968, 216, 936, 1016)];
    Screen::new(&monitor(1.0), &clients, &[], 0, &[])
}

fn with_text(mut s: Screen) -> Screen {
    s.add_content(vec![vec![r(33, 33, 576, 145), r(33, 194, 567, 53)]]);
    s
}

fn names(s: &Screen) -> Vec<&str> {
    s.targets.iter().map(|t| t.name.as_str()).collect()
}

// ── targets ──

#[test]
fn a_window_is_offered_in_the_coordinates_of_its_monitor() {
    let s = screen();
    assert_eq!((s.name.as_str(), s.size, s.pixels), ("DP-3", (1920, 1080), (1920, 1080)));
    assert_eq!(names(&s), ["kitty", "zen"]);
    assert_eq!(s.targets[0].rect, r(16, 16, 936, 1016));
}

#[test]
fn the_logical_size_follows_scale_and_rotation() {
    let s = Screen::new(&monitor(1.25), &[], &[], 0, &[]);
    assert_eq!((s.size, s.pixels), ((1536, 864), (1920, 1080)));
    let s = Screen::new(&Monitor { transform: 1, ..monitor(1.5) }, &[], &[], 0, &[]);
    assert_eq!((s.size, s.pixels), ((720, 1280), (1080, 1920)));
}

#[test]
fn a_box_is_clipped_to_the_screen() {
    let float = Client { floating: true, ..client("mpv", 900, 1200, 400, 300) };
    let s = Screen::new(&monitor(1.0), &[float], &[], 0, &[]);
    assert_eq!(s.targets[0].rect, r(0, 1000, 300, 80));
}

#[test]
fn only_what_is_on_screen_is_offered() {
    let other = Client { workspace: WorkspaceRef { id: 3, name: "3".into() }, ..client("other", 1016, 216, 500, 500) };
    let grouped = Client { hidden: true, ..client("grouped", 1016, 216, 500, 500) };
    let far = Layer { monitor: "DP-2".into(), ..layer("far", 2, 0, 0, 500, 32) };
    let faded = Layer { alpha: 0.0, ..layer("faded", 2, 1000, 200, 500, 32) };
    let dot = layer("dot", 2, 1000, 200, 1, 1);
    let cover = layer("cover", 3, 1000, 200, 1920, 1080);
    let s = Screen::new(&monitor(1.0), &[other, grouped], &[far, faded, dot, cover], 0, &[]);
    assert_eq!(names(&s), [""; 0]);
}

#[test]
fn an_open_special_workspace_lies_over_the_normal_one() {
    let special = WorkspaceRef { id: -98, name: "special:magic".into() };
    let m = Monitor { special_workspace: special.clone(), ..monitor(1.0) };
    let clients = [Client { workspace: special, ..client("notes", 1100, 300, 1000, 800) }, client("kitty", 1016, 216, 1800, 1016)];
    let s = Screen::new(&m, &clients, &[], 0, &[]);
    assert_eq!(s.stack((200, 200))[0].name, "notes");
}

#[test]
fn a_wallpaper_is_not_offered_and_panels_have_the_name_of_their_namespace() {
    let layers = [layer("quickshell:background", 1, 1000, 200, 1920, 1080), layer("quickshell:bar", 2, 1000, 1248, 1920, 32)];
    let s = Screen::new(&monitor(1.0), &[], &layers, 0, &[]);
    assert!(s.stack((500, 500)).is_empty());
    assert_eq!(s.stack((500, 1060)), [Pick { name: "bar".into(), rect: r(0, 1048, 1920, 32) }]);
}

#[test]
fn the_shell_names_its_own_panels_instead_of_its_surfaces() {
    let layers = [layer("hyprshell", 3, 1000, 200, 440, 1048)];
    let s = Screen::new(&monitor(1.0), &[], &layers, 7, &[("control".into(), r(1480, 0, 440, 1048))]);
    assert_eq!(names(&s), ["control"]);
}

#[test]
fn a_fullscreen_window_hides_the_rest_and_the_bar() {
    let full = Client { fullscreen: 2, ..client("game", 1000, 200, 1920, 1080) };
    let clients = [full, client("kitty", 1016, 216, 936, 1016), Client { floating: true, ..client("mpv", 1100, 300, 300, 300) }];
    let s = Screen::new(&monitor(1.0), &clients, &[layer("bar", 2, 1000, 1248, 1920, 32)], 0, &[]);
    assert_eq!(names(&s), ["game"]);
}

#[test]
fn a_floating_window_wins_over_the_tiled_one_below() {
    // `j/clients` lists windows from the bottom up.
    let clients = [Client { floating: true, ..client("mpv", 1100, 300, 300, 300) }, client("kitty", 1016, 216, 936, 1016)];
    let s = Screen::new(&monitor(1.0), &clients, &[], 0, &[]);
    assert_eq!(s.stack((150, 150)).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["mpv"]);
    assert_eq!(s.stack((800, 800))[0].name, "kitty");
}

#[test]
fn the_stack_goes_from_the_innermost_box_to_the_window() {
    let s = with_text(screen());
    let stack = s.stack((100, 100));
    assert_eq!(stack[0], Pick { name: "part".into(), rect: r(33, 33, 576, 145) });
    assert_eq!(stack[1].name, "kitty");
    assert_eq!(stack.len(), 2);
    assert_eq!(s.stack((800, 800)).len(), 1);
}

#[test]
fn content_that_something_covers_is_not_offered() {
    let float = Client { floating: true, ..client("mpv", 1030, 230, 600, 150) };
    let mut s = Screen::new(&monitor(1.0), &[client("kitty", 1016, 216, 936, 1016), float], &[], 0, &[]);
    s.add_content(vec![vec![r(33, 33, 576, 145), r(33, 194, 567, 53)]]);
    assert_eq!(s.targets[0].kids, [r(33, 194, 567, 53)]);
}

#[test]
fn the_next_box_is_the_nearest_one_that_way() {
    let s = with_text(screen());
    let window = r(16, 16, 936, 1016);
    assert_eq!(s.next(window, Way::Right).unwrap().name, "zen");
    assert_eq!(s.next(window, Way::Left).unwrap().rect, r(33, 194, 567, 53));
    assert_eq!(s.next(r(33, 33, 576, 145), Way::Up), None);
    assert_eq!(s.next(r(33, 33, 576, 145), Way::Down).unwrap().rect, r(33, 194, 567, 53));
    assert_eq!(s.next(r(33, 194, 567, 53), Way::Up).unwrap().rect, r(33, 33, 576, 145));
}

// ── selection ──

fn selection(kind: Kind) -> Selection {
    // The pointer stands at 300, 700 of the screen, over kitty.
    Selection::new(kind, vec![with_text(screen())], (1300, 900), ms(1400), 0, ms(0))
}

fn lit(s: &Selection) -> Option<Rect> {
    s.look("DP-3", ms(0)).lit.map(|p| p.rect)
}

const WINDOW: Rect = Rect { x: 16, y: 16, w: 936, h: 1016 };
const TEXT: Rect = Rect { x: 33, y: 33, w: 576, h: 145 };

fn shot(rect: Rect, how: How) -> Act {
    Act::Shot { output: "DP-3".into(), rect, how }
}

#[test]
fn the_first_frame_has_the_box_under_the_pointer_lit() {
    let look = selection(Kind::Picture).look("DP-3", ms(0));
    assert_eq!(look.lit, Some(Pick { name: "kitty".into(), rect: WINDOW }));
    // Not the lit one twice, and only the content of the window in hand.
    assert_eq!(look.lines, [r(968, 16, 936, 1016)]);
    assert_eq!(look.parts, [TEXT, r(33, 194, 567, 53)]);
    assert_eq!(look.own, None);
    assert_eq!(look.tag.unwrap().anchor, (300, 700));
}

#[test]
fn a_click_takes_the_lit_box() {
    let mut s = selection(Kind::Picture);
    s.press((300, 700), How::Copy);
    assert_eq!(s.release((300, 700)), shot(WINDOW, How::Copy));
    let mut s = selection(Kind::Picture);
    s.press((300, 700), How::Edit);
    assert_eq!(s.release((302, 702)), shot(WINDOW, How::Edit), "a hand that shakes is not a drag");
}

#[test]
fn content_that_arrives_during_a_click_does_not_change_what_it_takes() {
    let mut s = Selection::new(Kind::Picture, vec![screen()], (1100, 300), ms(1400), 0, ms(0));
    s.press((100, 100), How::Copy);
    s.add_content("DP-3", vec![vec![TEXT]]);
    assert_eq!(s.release((100, 100)), shot(WINDOW, How::Copy));
}

#[test]
fn a_drag_draws_your_own_box_in_any_direction() {
    let mut s = selection(Kind::Picture);
    s.press((1200, 640), How::Copy);
    s.moved("DP-3", (500, 300));
    let look = s.look("DP-3", ms(5000));
    assert_eq!((look.own, look.lit), (Some(r(500, 300, 700, 340)), None));
    assert!(look.lines.is_empty() && look.parts.is_empty());
    assert_eq!(look.tag.unwrap().says, Some(Says::Size("700 × 340".into())));
    assert_eq!(s.release((500, 300)), shot(r(500, 300, 700, 340), How::Copy));
}

#[test]
fn a_drag_stays_on_its_screen() {
    let mut other = screen();
    other.name = "DP-2".into();
    other.origin = (0, 0);
    let mut s = Selection::new(Kind::Picture, vec![screen(), other], (1300, 900), ms(1400), 0, ms(0));
    s.press((1200, 640), How::Copy);
    s.moved("DP-2", (10, 10));
    s.moved("DP-3", (2500, 1300));
    assert_eq!(s.look("DP-3", ms(0)).own, Some(r(1200, 640, 720, 440)));
    assert_eq!(s.look("DP-2", ms(0)).tag, None);
}

#[test]
fn a_drag_too_small_to_be_meant_takes_nothing() {
    let mut s = selection(Kind::Picture);
    s.press((300, 700), How::Copy);
    s.moved("DP-3", (400, 702));
    assert_eq!(s.release((400, 702)), Act::None);
    assert_eq!(lit(&s), Some(WINDOW));
}

#[test]
fn the_wheel_goes_from_part_to_window_and_back() {
    let mut s = selection(Kind::Picture);
    s.moved("DP-3", (100, 100));
    assert_eq!(lit(&s), Some(TEXT));
    s.scroll(true);
    assert_eq!(lit(&s), Some(WINDOW));
    s.scroll(true);
    s.scroll(false);
    assert_eq!(lit(&s), Some(TEXT), "scrolling past the end is not counted");
    s.scroll(true);
    s.moved("DP-3", (1200, 100));
    s.moved("DP-3", (100, 100));
    assert_eq!(lit(&s), Some(TEXT), "another window starts from its innermost box");
}

#[test]
fn the_keys_take_leave_and_change_what_is_made() {
    let mut s = selection(Kind::Picture);
    assert_eq!(s.key(Key::Enter, ms(0)), shot(WINDOW, How::Copy));
    assert_eq!(s.key(Key::Edit, ms(0)), shot(WINDOW, How::Edit));
    assert_eq!(s.key(Key::Space, ms(0)), shot(r(0, 0, 1920, 1080), How::Copy));
    assert_eq!(s.key(Key::Escape, ms(0)), Act::Close);
    assert_eq!(s.key(Key::Tab, ms(0)), Act::None);
    assert_eq!(s.key(Key::Enter, ms(0)), Act::Record { output: "DP-3".into(), rect: WINDOW, kind: Kind::Video });
}

#[test]
fn a_key_walks_to_the_next_box_and_the_pointer_takes_over_again() {
    let mut s = selection(Kind::Picture);
    s.key(Key::Go(Way::Right), ms(0));
    let look = s.look("DP-3", ms(0));
    assert_eq!(look.lit.unwrap().name, "zen");
    assert!(look.parts.is_empty(), "the parts of the window it left");
    assert_eq!(look.tag.unwrap().anchor, (1904, 1032));
    s.moved("DP-3", (301, 700));
    assert_eq!(lit(&s), Some(WINDOW));
}

#[test]
fn asking_again_closes_or_changes_the_kind() {
    let mut s = selection(Kind::Picture);
    assert_eq!(s.again(Kind::Video, ms(0)), Act::None);
    assert_eq!(s.kind, Kind::Video);
    assert_eq!(s.again(Kind::Video, ms(0)), Act::Close);
}

#[test]
fn the_tag_says_the_buttons_then_one_tip_then_folds() {
    let mut s = selection(Kind::Picture);
    let says = |s: &Selection, t| s.look("DP-3", ms(t)).tag.unwrap().says;
    assert_eq!(says(&s, 0), Some(Says::Words(&[("lmb", "snip"), ("rmb", "edit")])));
    assert_eq!(s.wake(ms(400)), Some(ms(1000)));
    assert_eq!(says(&s, 1400), Some(Says::Words(&[("scroll", "bigger or smaller box")])));
    assert_eq!(s.wake(ms(1400)), Some(ms(1400)));
    assert_eq!(says(&s, 2800), None);
    assert_eq!(s.wake(ms(2800)), None, "a folded tag needs no timer");
    // The other kind starts over, with the next tip.
    s.key(Key::Tab, ms(5000));
    assert_eq!(says(&s, 5000), Some(Says::Words(&[("lmb", "record")])));
    assert_eq!(says(&s, 6400), Some(Says::Words(&[("space", "whole screen")])));
    assert_eq!(s.tips(), 2);
}

#[test]
fn each_purpose_takes_a_box_its_own_way() {
    let both = |kind: Kind| {
        let taken = |how| {
            let mut s = selection(kind);
            s.press((300, 700), how);
            s.release((300, 700))
        };
        (taken(How::Copy), taken(How::Edit))
    };
    // Both buttons do the same, except for a plain picture.
    for (kind, how) in [(Kind::Text, How::Text), (Kind::Translation, How::Translate), (Kind::Ask, How::Ask), (Kind::Search, How::Search), (Kind::Editor, How::OtherEditor), (Kind::Draw, How::Draw), (Kind::Pin, How::Pin), (Kind::Scroll, How::Scroll)] {
        assert_eq!(both(kind), (shot(WINDOW, how), shot(WINDOW, how)), "{kind:?}");
        let mut s = selection(kind);
        assert_eq!(s.key(Key::Enter, ms(0)), shot(WINDOW, how));
        assert_eq!(s.again(kind, ms(0)), Act::Close);
        assert!(matches!(s.says(ms(0)), Some(Says::Words([("lmb", _)]))));
        s.key(Key::Tab, ms(0));
        let other = match kind {
            Kind::Ask => Kind::Search,
            Kind::Search => Kind::Ask,
            // The tip says "picture or video".
            _ => Kind::Picture,
        };
        assert_eq!(s.kind, other);
    }
    let video = |kind| Act::Record { output: "DP-3".into(), rect: WINDOW, kind };
    assert_eq!(both(Kind::Video), (video(Kind::Video), video(Kind::Video)));
    assert_eq!(both(Kind::Sound), (video(Kind::Sound), video(Kind::Sound)));
    let mut s = selection(Kind::Sound);
    assert_eq!(s.again(Kind::Text, ms(0)), Act::None);
    assert_eq!(s.kind, Kind::Text);
}

#[test]
fn a_tip_time_of_zero_shows_only_the_icon() {
    let s = Selection::new(Kind::Picture, vec![screen()], (1300, 900), ms(0), 0, ms(0));
    assert_eq!((s.look("DP-3", ms(0)).tag.unwrap().says, s.wake(ms(0))), (None, None));
}

// ── places ──

#[test]
fn the_name_tab_goes_above_below_or_inside() {
    assert_eq!(name_tab(r(16, 16, 936, 1016), 168, SCREEN), (r(13, 1035, 168, 32), Side::Below));
    assert_eq!(name_tab(r(100, 100, 300, 300), 168, SCREEN), (r(97, 65, 168, 32), Side::Above));
    assert_eq!(name_tab(r(0, 0, 1920, 1080), 168, SCREEN), (r(0, 0, 168, 32), Side::Inside));
    assert_eq!(name_tab(r(1900, 100, 20, 300), 168, SCREEN).0.x, 1752);
}

#[test]
fn the_tag_flips_at_the_edges_and_steps_aside_for_the_name() {
    let tag = |at, tab| tag_place(at, (174, 38), SCREEN, tab);
    assert_eq!(tag((300, 250), None), TagPlace { at: (314, 264), flip_x: false, flip_y: false });
    assert_eq!(tag((1900, 1070), None), TagPlace { at: (1712, 1018), flip_x: true, flip_y: true });
    assert_eq!(tag((20, 1010), Some(r(13, 1035, 168, 32))).at, (193, 1024));
}

#[test]
fn the_time_plate_hangs_under_the_border_or_over_it_or_nowhere() {
    assert_eq!(time_plate(r(400, 200, 900, 560), 216, SCREEN), Some((r(1095, 771, 216, 40), Side::Below)));
    assert_eq!(time_plate(r(400, 200, 900, 860), 216, SCREEN), Some((r(1095, 149, 216, 40), Side::Above)));
    assert_eq!(time_plate(r(0, 0, 1920, 1080), 216, SCREEN), None);
    assert_eq!(time_plate(r(1000, 200, 920, 560), 216, SCREEN).unwrap().0.right(), 1920);
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.intersect(b).is_some()
}

#[test]
fn every_border_lies_outside_the_box() {
    let b = r(500, 300, 700, 340);
    for border in [Border::hit(b, SCREEN), Border::own(b, SCREEN), Border::recording(b, SCREEN)] {
        for s in border.lines.iter().chain(&border.paint) {
            assert!(!overlap(*s, b), "{s:?}");
        }
    }
    // The paint of the reference: 6 wide, 2 of line on both sides.
    let own = Border::own(b, SCREEN);
    assert!(own.paint.contains(&r(492, 292, 716, 6)));
    assert!(own.lines.contains(&r(498, 298, 704, 2)));
    assert!(own.lines.contains(&r(490, 290, 720, 2)));
    assert!(Border::hit(b, SCREEN).lines.contains(&r(497, 297, 706, 3)));
}

#[test]
fn a_border_at_the_screen_edge_moves_inside_and_hides_while_recording() {
    let b = r(0, 300, 700, 340);
    let own = Border::own(b, SCREEN);
    let screen = r(0, 0, 1920, 1080);
    for s in own.lines.iter().chain(&own.paint) {
        assert_eq!(s.intersect(screen), Some(*s), "off the screen");
    }
    assert!(own.lines.iter().any(|s| s.x == 0 && s.h > 300), "the left line is gone");
    let rec = Border::recording(b, SCREEN);
    assert_eq!(rec.paint.len(), 3);
    for s in rec.lines.iter().chain(&rec.paint) {
        assert!(!overlap(*s, b), "{s:?} would be in the video");
    }
    // The strips above and below run out to the edge they have no corner at.
    assert!(rec.paint.iter().filter(|s| s.h == 6).all(|s| s.x == 0));
    assert_eq!(Border::recording(screen, SCREEN), Border::default());
}

// ── cutting ──

/// A frame in which every pixel is different from its neighbours.
fn noise(w: u32, h: u32) -> Frame {
    let rgb = (0..w * h).flat_map(|i| [(i % 251) as u8, (i % 241) as u8, (i / w % 239) as u8]).collect();
    Frame { width: w, height: h, rgb }
}

#[test]
fn a_box_becomes_the_pixels_hyprland_drew_it_on() {
    let size = |s: f64| ((1920.0 / s) as i32, (1080.0 / s) as i32);
    let at = |s: f64| cut(r(17, 33, 303, 101), size(s), (1920, 1080));
    assert_eq!(at(1.0), r(17, 33, 303, 101));
    assert_eq!(at(1.25), r(21, 41, 379, 127)); // 21.25..400, 41.25..167.5
    assert_eq!(at(1.5), r(26, 50, 454, 151)); // 25.5..480, 49.5..201
    assert_eq!(at(2.0), r(34, 66, 606, 202));
}

#[test]
fn the_whole_screen_is_the_whole_frame() {
    for s in [1.0, 1.25, 1.5, 2.0] {
        let size = ((1920.0 / s) as i32, (1080.0 / s) as i32);
        assert_eq!(cut(r(0, 0, size.0, size.1), size, (1920, 1080)), r(0, 0, 1920, 1080));
    }
}

#[test]
fn a_cut_window_equals_the_same_rectangle_of_the_full_frame() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let m = Monitor { width: 480, height: 240, ..monitor(scale) };
        let s = Screen::new(&m, &[client("kitty", 1017, 213, 101, 51)], &[], 0, &[]);
        let frame = noise(480, 240);
        // The window's pixels as Hyprland rounds them, copied one by one.
        let edge = |v: i32| (v as f64 * scale).round() as usize;
        let mut want: Vec<u8> = Vec::new();
        for y in edge(13)..edge(13 + 51) {
            for x in edge(17)..edge(17 + 101) {
                want.extend(&frame.rgb[(y * 480 + x) * 3..][..3]);
            }
        }
        let got = s.picture(&frame, s.targets[0].rect);
        assert_eq!((got.width, got.height), ((edge(118) - edge(17)) as u32, (edge(64) - edge(13)) as u32));
        assert_eq!(got.rgb, want, "scale {scale}");
        assert_eq!(s.size_text(s.targets[0].rect), format!("{} × {}", got.width, got.height));
    }
}

#[test]
fn a_ppm_of_grim_is_read_and_a_broken_one_refused() {
    // The header grim 1.5 writes: `P6\n2560 1440\n255\n`.
    let f = Frame::ppm(b"P6\n2 1\n255\n\x01\x02\x03\x0a\x05\x06").unwrap();
    assert_eq!(f, Frame { width: 2, height: 1, rgb: vec![1, 2, 3, 10, 5, 6] });
    assert_eq!(f.rgba(), [1, 2, 3, 255, 10, 5, 6, 255]);
    for bad in [&b""[..], b"P5\n2 1\n255\n123456", b"P6\n2 1\n255\n12345", b"P6\n0 1\n255\n", b"P6\n99999999 99999999\n255\n1", b"P6\n2 1\n65535\n123456"] {
        assert!(Frame::ppm(bad).is_none(), "{bad:?}");
    }
}

fn read_png(bytes: &[u8]) -> Frame {
    let mut reader = png::Decoder::new(bytes).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgb => buf,
        png::ColorType::Rgba => buf.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        other => panic!("{other:?}"),
    };
    Frame { width: info.width, height: info.height, rgb }
}

#[test]
fn a_png_holds_the_same_pixels() {
    let f = noise(37, 11);
    assert_eq!(read_png(&f.png().unwrap()), f);
}

// ── content ──

fn plain(w: u32, h: u32) -> Frame {
    Frame { width: w, height: h, rgb: [20u8, 20, 30].repeat((w * h) as usize) }
}

/// Rows of letters: strokes 2 wide with 3 between them.
fn text(f: &mut Frame, b: Rect) {
    for y in b.y..b.bottom() {
        for x in (b.x..b.right()).filter(|x| (x - b.x) % 5 < 2) {
            f.rgb[((y * f.width as i32 + x) * 3) as usize..][..3].fill(230);
        }
    }
}

fn fill(f: &mut Frame, b: Rect, v: u8) {
    for y in b.y..b.bottom() {
        for x in b.x..b.right() {
            f.rgb[((y * f.width as i32 + x) * 3) as usize..][..3].fill(v);
        }
    }
}

fn near(a: Rect, b: Rect, px: i32) -> bool {
    let d = [a.x - b.x, a.y - b.y, a.right() - b.right(), a.bottom() - b.bottom()];
    d.iter().all(|v| v.abs() <= px)
}

#[test]
fn lines_of_text_become_one_box_and_a_blank_line_parts_them() {
    let mut f = plain(800, 600);
    for y in [40, 63, 86, 140, 163] {
        text(&mut f, r(50, y, 400, 14));
    }
    let found = content(&f, r(0, 0, 800, 600), (800, 600));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(near(found[0], r(50, 40, 400, 60), 8), "{found:?}");
    assert!(near(found[1], r(50, 140, 400, 37), 8), "{found:?}");
}

#[test]
fn small_marks_and_what_fills_the_window_are_not_content() {
    let mut f = plain(800, 600);
    text(&mut f, r(50, 40, 60, 14));
    assert!(content(&f, r(0, 0, 800, 600), (800, 600)).is_empty());
    let mut f = plain(800, 600);
    fill(&mut f, r(8, 8, 784, 584), 200);
    assert!(content(&f, r(0, 0, 800, 600), (800, 600)).is_empty());
    assert!(content(&plain(800, 600), r(0, 0, 800, 600), (800, 600)).is_empty());
}

#[test]
fn a_picture_inside_a_card_is_its_own_box() {
    let mut f = plain(800, 600);
    fill(&mut f, r(100, 100, 500, 400), 90);
    fill(&mut f, r(200, 200, 200, 120), 220);
    let found = content(&f, r(0, 0, 800, 600), (800, 600));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(near(found[0], r(100, 100, 500, 400), 8) && near(found[1], r(200, 200, 200, 120), 8), "{found:?}");
}

#[test]
fn of_two_boxes_over_each_other_one_stays() {
    let big = r(0, 0, 100, 100);
    assert_eq!(without_twins(vec![r(0, 0, 100, 80), big, r(200, 0, 50, 50), r(10, 10, 20, 20)]), [big, r(200, 0, 50, 50), r(10, 10, 20, 20)]);
}

#[test]
fn content_is_found_in_logical_pixels_and_only_inside_its_box() {
    let mut f = plain(1600, 1200);
    text(&mut f, r(500, 200, 600, 100));
    text(&mut f, r(20, 200, 300, 100));
    let found = content(&f, r(200, 50, 600, 500), (800, 600));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(near(found[0], r(250, 100, 300, 50), 8), "{found:?}");
}

/// A picture of the design with the terminal of `snip-detected.txt`, and the boxes the prototype found.
#[test]
fn the_reference_desktop_gives_the_boxes_of_the_reference() {
    let png = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/design/reference/screens/control-day.png");
    let f = read_png(&std::fs::read(png).unwrap());
    let found = content(&f, WINDOW, SCREEN);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(near(found[0], TEXT, 14) && near(found[1], r(33, 194, 567, 53), 14), "{found:?}");
}

// ── capture and output ──

#[derive(Default, Debug)]
struct Fake {
    log: Mutex<Vec<String>>,
    fed: Mutex<Vec<u8>>,
    answer: Vec<u8>,
    installed: &'static [&'static str],
    refuse: bool,
}

#[derive(Debug)]
struct FakeProcess(Arc<Fake>, Mutex<bool>);

impl Fake {
    fn note(&self, what: &str, argv: &[String]) -> io::Result<()> {
        self.log.lock().unwrap().push(format!("{what} {}", argv.join(" ")));
        if self.refuse { Err(io::Error::other("no")) } else { Ok(()) }
    }
}

impl Runner for Arc<Fake> {
    fn has(&self, program: &str) -> bool {
        self.installed.contains(&program)
    }
    fn read(&self, argv: &[String]) -> io::Result<Vec<u8>> {
        self.note("read", argv).map(|()| self.answer.clone())
    }
    fn feed(&self, argv: &[String], input: &[u8]) -> io::Result<()> {
        *self.fed.lock().unwrap() = input.to_vec();
        self.note("feed", argv)
    }
    fn launch(&self, argv: &[String]) -> io::Result<()> {
        self.note("launch", argv)
    }
    fn start(&self, argv: &[String]) -> io::Result<Box<dyn Process>> {
        self.note("start", argv)?;
        Ok(Box::new(FakeProcess(self.clone(), Mutex::new(false))))
    }
}

impl Process for FakeProcess {
    fn interrupt(&self) -> io::Result<()> {
        *self.1.lock().unwrap() = true;
        self.0.note("sigint", &[])
    }
    fn wait(&self) -> io::Result<()> {
        if *self.1.lock().unwrap() { Ok(()) } else { Err(io::Error::other("exit 1")) }
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new(test: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("hyprshell-snip-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn noon() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 28).unwrap().and_hms_opt(11, 40, 5).unwrap()
}

#[test]
fn a_frame_comes_from_grim() {
    let fake = Arc::new(Fake { answer: b"P6\n1 1\n255\nabc".to_vec(), ..Default::default() });
    assert_eq!(capture(&fake, "DP-3").unwrap().rgb, b"abc");
    assert_eq!(*fake.log.lock().unwrap(), ["read grim -o DP-3 -t ppm -"]);
    let fake = Arc::new(Fake { answer: b"nonsense".to_vec(), ..Default::default() });
    assert!(capture(&fake, "DP-3").is_err());
}

#[test]
fn a_window_is_captured_by_its_identifier() {
    let fake = Arc::new(Fake { answer: b"P6\n1 1\n255\nabc".to_vec(), ..Default::default() });
    assert_eq!(capture_window(&fake, "18000002").unwrap().rgb, b"abc");
    assert_eq!(*fake.log.lock().unwrap(), ["read grim -T 18000002 -t ppm -"]);
}

#[test]
fn a_picture_keeps_the_middle_that_has_the_shape_of_its_place() {
    let frame = |width, height| Frame { width, height, rgb: Vec::new() };
    let rect = |x, y, w, h| Rect { x, y, w, h };
    assert_eq!(frame(400, 200).middle(100, 100), rect(100, 0, 200, 200));
    assert_eq!(frame(200, 400).middle(100, 50), rect(0, 150, 200, 100));
    assert_eq!(frame(1920, 1080).middle(192, 108), rect(0, 0, 1920, 1080));
    // Never nothing, however thin.
    assert_eq!(frame(1, 1000).middle(1000, 1), rect(0, 499, 1, 1));
}

#[test]
fn a_shot_is_saved_and_copied() {
    let (dir, fake) = (Dir::new("copy"), Arc::new(Fake::default()));
    let shot = save_shot(&fake, &noise(9, 5), How::Copy, &dir.0, EDITOR, noon()).unwrap();
    assert_eq!(shot.path, dir.0.join("screenshot-2026-12-28_11.40.05.png"));
    assert_eq!(shot.title, "9 × 5 copied");
    let file = std::fs::read(&shot.path).unwrap();
    assert_eq!(read_png(&file), noise(9, 5));
    assert_eq!(*fake.fed.lock().unwrap(), file);
    assert_eq!(*fake.log.lock().unwrap(), ["feed wl-copy -t image/png"]);
    // A second one in the same second does not replace the first.
    let again = save_shot(&fake, &noise(9, 5), How::Copy, &dir.0, EDITOR, noon()).unwrap();
    assert_eq!(again.path, dir.0.join("screenshot-2026-12-28_11.40.05-2.png"));
}

#[test]
fn a_shot_to_edit_opens_the_file_in_the_editor() {
    let (dir, fake) = (Dir::new("edit"), Arc::new(Fake::default()));
    let shot = save_shot(&fake, &noise(9, 5), How::Edit, &dir.0, EDITOR, noon()).unwrap();
    assert_eq!(shot.title, "9 × 5 in the editor");
    assert_eq!(*fake.log.lock().unwrap(), [format!("launch swappy -f {}", shot.path.display())]);
}

#[test]
fn a_shot_that_cannot_be_copied_says_where_it_is() {
    let (dir, fake) = (Dir::new("refuse"), Arc::new(Fake { refuse: true, ..Default::default() }));
    let error = save_shot(&fake, &noise(9, 5), How::Copy, &dir.0, EDITOR, noon()).unwrap_err().to_string();
    assert!(error.contains("screenshot-2026-12-28_11.40.05.png"), "{error}");
}

#[test]
fn a_shot_that_cannot_be_saved_is_still_copied() {
    let fake = Arc::new(Fake::default());
    assert!(save_shot(&fake, &noise(9, 5), How::Copy, Path::new("/dev/null/no"), EDITOR, noon()).is_err());
    assert_eq!(*fake.log.lock().unwrap(), ["feed wl-copy -t image/png"]);
}

#[test]
fn a_leading_tilde_is_the_home_folder() {
    assert_eq!(folder("~/Pictures/Screenshots", Path::new("/home/u")), Path::new("/home/u/Pictures/Screenshots"));
    assert_eq!(folder("/data/shots", Path::new("/home/u")), Path::new("/data/shots"));
}

// ── what is read off the screen ──

/// Answers by the program's name, the last one for it first.
struct Reads(&'static [(&'static str, &'static str)], Mutex<Vec<String>>, Mutex<Vec<u8>>);

impl Reads {
    fn of(answers: &'static [(&'static str, &'static str)]) -> Reads {
        Reads(answers, Mutex::default(), Mutex::default())
    }
    /// The lines that were run, with the name of the picture's file for its path.
    fn log(&self) -> Vec<String> {
        self.1.lock().unwrap().clone()
    }
}

impl Runner for Reads {
    fn has(&self, program: &str) -> bool {
        self.0.iter().any(|(name, _)| *name == program)
    }
    fn read(&self, argv: &[String]) -> io::Result<Vec<u8>> {
        let mut line = argv.join(" ");
        if let Some(path) = argv.iter().find_map(|a| a.strip_prefix("files[]=@").or(Some(a)).filter(|a| a.ends_with(".png"))) {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(read_png(&std::fs::read(path).unwrap()), noise(9, 5));
            assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o077, 0, "nobody else reads it");
            line = line.replace(path, "PICTURE");
        }
        self.1.lock().unwrap().push(line.clone());
        let known = self.0.iter().find(|(name, _)| line.starts_with(name)).map(|(_, said)| said.as_bytes().to_vec());
        known.ok_or(io::ErrorKind::NotFound.into())
    }
    fn feed(&self, argv: &[String], input: &[u8]) -> io::Result<()> {
        self.1.lock().unwrap().push(argv.join(" "));
        *self.2.lock().unwrap() = input.to_vec();
        Ok(())
    }
    fn launch(&self, _: &[String]) -> io::Result<()> {
        unreachable!()
    }
    fn start(&self, _: &[String]) -> io::Result<Box<dyn Process>> {
        unreachable!()
    }
}

/// Runs `f` with a folder that must be empty again afterwards.
fn emptied<T>(test: &str, f: impl FnOnce(&Path) -> T) -> T {
    let dir = Dir::new(test);
    std::fs::create_dir_all(&dir.0).unwrap();
    let done = f(&dir.0);
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 0, "the picture does not stay");
    done
}

#[test]
fn text_is_read_in_every_installed_language_and_copied() {
    let run = Reads::of(&[("tesseract --list-langs", "List of available languages (3):\ndeu\neng\nosd\n"), ("tesseract", "Guten Tag\nWelt \n\u{c}")]);
    let text = emptied("ocr", |dir| copy_text(&run, &noise(9, 5), &Ocr::default(), dir)).unwrap();
    assert_eq!(text, "Guten Tag\nWelt");
    assert_eq!(run.log(), ["tesseract --list-langs", "tesseract PICTURE stdout -l deu+eng", "wl-copy -t text/plain;charset=utf-8"]);
    assert_eq!(*run.2.lock().unwrap(), b"Guten Tag\nWelt");

    let run = Reads::of(&[("tesseract", " \n\u{c}")]);
    let config = Ocr { languages: vec!["fra".into()], ..Default::default() };
    let none = emptied("ocr-none", |dir| copy_text(&run, &noise(9, 5), &config, dir));
    assert_eq!(none.unwrap_err(), "there is no text in it");
    assert_eq!(run.log(), ["tesseract PICTURE stdout -l fra"], "the clipboard keeps what it had");

    let missing = emptied("ocr-missing", |dir| copy_text(&Reads::of(&[]), &noise(9, 5), &config, dir));
    assert_eq!(missing.unwrap_err(), "tesseract is not installed");
}

#[test]
fn a_translation_is_copied_and_knows_what_it_was() {
    let run = Reads::of(&[("tesseract", "--- | Fort-\nschritt wird\n12 x\ngespeichert.\n\nEnde gut"), ("trans", " Progress is saved.\n\nAll well\n")]);
    let done = emptied("trans", |dir| translate(&run, &noise(9, 5), &Ocr::default(), dir)).unwrap();
    assert_eq!(done, Translation { from: "Fortschritt wird gespeichert.\n\nEnde gut".into(), to: "Progress is saved.\n\nAll well".into() });
    assert_eq!(run.log()[0], "tesseract PICTURE stdout -l deu");
    let long = |n| Translation { to: "x".repeat(n), ..done.clone() }.reading_time();
    assert_eq!([long(10), long(100), long(9000)], [ms(8000), ms(11_000), ms(30_000)]);
    // The space keeps `-x` from being an option and `file://` from being opened.
    assert_eq!(run.log()[1], "trans -brief -no-bidi -no-ansi de:en  Fortschritt wird gespeichert.\n\nEnde gut");
    assert_eq!(*run.2.lock().unwrap(), done.to.as_bytes());

    let run = Reads::of(&[("tesseract", "Guten Tag"), ("trans", "\n")]);
    let none = emptied("trans-none", |dir| translate(&run, &noise(9, 5), &Ocr::default(), dir));
    assert_eq!(none.unwrap_err(), "no translation came back for: Guten Tag");
    // Nothing is sent to anybody when there is nothing to read.
    let run = Reads::of(&[("tesseract", "| -- 12\n"), ("trans", "x")]);
    assert!(emptied("trans-empty", |dir| translate(&run, &noise(9, 5), &Ocr::default(), dir)).is_err());
    assert_eq!(run.log().len(), 1);
}

#[test]
fn another_reader_can_read_what_is_translated() {
    let run = Reads::of(&[("rapid --quick", "Guten Tag"), ("trans", "Good day")]);
    let config = Ocr { reader: "rapid --quick".into(), ..Default::default() };
    assert_eq!(emptied("reader", |dir| translate(&run, &noise(9, 5), &config, dir)).unwrap().to, "Good day");
    assert_eq!(run.log()[0], "rapid --quick PICTURE");
}

#[test]
fn a_large_picture_is_shrunk_in_its_shape() {
    let small = noise(400, 100).at_most(200);
    assert_eq!((small.width, small.height, small.rgb.len()), (200, 50, 200 * 50 * 3));
    assert_eq!(noise(9, 5).at_most(9), noise(9, 5));
    assert!(small.jpeg().unwrap().starts_with(&[0xff, 0xd8]));
}

#[test]
fn a_picture_is_uploaded_and_its_search_is_a_page() {
    let config = config::Snip { search_host: "https://host.example/upload".into(), ..Default::default() };
    let run = Reads::of(&[("curl", r#"{"success": true, "files": [{"url": "https://a.host.example/x y.png"}]}"#)]);
    let page = emptied("search", |dir| search(&run, &noise(9, 5), &config, dir)).unwrap();
    assert_eq!(page, "https://lens.google.com/uploadbyurl?url=https%3A%2F%2Fa.host.example%2Fx%20y.png");
    assert_eq!(run.log(), ["curl --silent --show-error --fail --max-time 60 --form files[]=@PICTURE https://host.example/upload"]);

    for said in ["<html>", r#"{"files": []}"#, r#"{"files": [{"url": "file:///etc/passwd"}]}"#] {
        let run = Reads(Box::leak(Box::new([("curl", said)])), Mutex::default(), Mutex::default());
        let none = emptied("search-odd", |dir| search(&run, &noise(9, 5), &config, dir));
        assert_eq!(none.unwrap_err(), "the host gave no address for the picture");
    }
    // Without a host nothing is run.
    let run = Reads::of(&[]);
    assert!(emptied("search-off", |dir| search(&run, &noise(9, 5), &config::Snip::default(), dir)).is_err());
    assert!(run.log().is_empty());
}

// ── video ──

fn record(fake: &Arc<Fake>, dir: &Path, sound: bool) -> Result<Video, SnipError> {
    record_as(fake, dir, if sound { Kind::Sound } else { Kind::Video })
}

fn record_as(fake: &Arc<Fake>, dir: &Path, kind: Kind) -> Result<Video, SnipError> {
    Video::start(fake, &screen(), r(400, 200, 900, 560), kind, dir, noon(), ms(1000))
}

#[test]
fn wf_recorder_gets_the_region_in_global_logical_pixels() {
    let (dir, fake) = (Dir::new("wf"), Arc::new(Fake { installed: &["wf-recorder"], ..Default::default() }));
    let video = record(&fake, &dir.0, false).unwrap();
    assert_eq!(video.path, dir.0.join("recording_2026-12-28_11.40.05.mp4"));
    let want = format!("start wf-recorder --no-damage --pixel-format yuv420p -p color_range=tv -g 1400,400 900x560 -f {}", video.path.display());
    assert_eq!(*fake.log.lock().unwrap(), [want]);
}

#[test]
fn wf_recorder_records_what_the_default_output_plays() {
    let installed = &["wf-recorder"];
    let (dir, fake) = (Dir::new("wfs"), Arc::new(Fake { installed, answer: b"alsa_output.hdmi\n".to_vec(), ..Default::default() }));
    record(&fake, &dir.0, true).unwrap();
    let log = fake.log.lock().unwrap();
    assert_eq!(log[0], "read pactl get-default-sink");
    assert!(log[1].ends_with(" --audio=alsa_output.hdmi.monitor"), "{log:?}");
}

#[test]
fn gpu_screen_recorder_is_preferred() {
    let installed = &["wf-recorder", "gpu-screen-recorder"];
    let (dir, fake) = (Dir::new("gsr"), Arc::new(Fake { installed, ..Default::default() }));
    let video = record(&fake, &dir.0, true).unwrap();
    let path = video.path.display();
    let want = format!("start gpu-screen-recorder -w region -region 900x560+1400+400 -f 60 -o {path} -a default_output");
    assert_eq!(*fake.log.lock().unwrap(), [want]);
}

#[test]
fn the_recorder_ends_with_the_shell() {
    let (dir, fake) = (Dir::new("pdeath"), Arc::new(Fake { installed: &["wf-recorder", "setpriv"], ..Default::default() }));
    record(&fake, &dir.0, false).unwrap();
    let log = fake.log.lock().unwrap();
    assert!(log[0].starts_with("start setpriv --pdeathsig INT wf-recorder "), "{log:?}");
}

#[test]
fn a_stopped_recording_keeps_its_time() {
    let (dir, fake) = (Dir::new("stopped"), Arc::new(Fake { installed: &["wf-recorder"], ..Default::default() }));
    let video = record(&fake, &dir.0, false).unwrap();
    video.clone().stop(ms(4100)).unwrap();
    assert_eq!(video.time(ms(9000)), "00:03");
}

#[test]
fn without_a_recorder_nothing_starts() {
    let (dir, fake) = (Dir::new("none"), Arc::new(Fake::default()));
    assert!(record(&fake, &dir.0, false).unwrap_err().to_string().contains("gpu-screen-recorder"));
    assert!(fake.log.lock().unwrap().is_empty());
}

#[test]
fn a_stopped_video_is_done_when_its_file_is() {
    let (dir, fake) = (Dir::new("stop"), Arc::new(Fake { installed: &["wf-recorder"], ..Default::default() }));
    let video = record(&fake, &dir.0, false).unwrap();
    assert!(video.wait().is_err(), "it ended by itself, with an error");
    video.stop(ms(5200)).unwrap();
    assert!(video.wait().is_err(), "no file was written");
    std::fs::write(&video.path, b"mp4").unwrap();
    video.wait().unwrap();
    assert_eq!(fake.log.lock().unwrap().last().unwrap(), "sigint ");
}

#[test]
fn the_time_of_a_recording_is_data() {
    let (dir, fake) = (Dir::new("time"), Arc::new(Fake { installed: &["wf-recorder"], ..Default::default() }));
    let video = record(&fake, &dir.0, false).unwrap();
    assert_eq!(video.time(ms(1000)), "00:00");
    assert_eq!(video.time(ms(2999)), "00:01");
    assert_eq!(video.time(ms(1000 + 754_000)), "12:34");
    assert_eq!(video.time(ms(1000 + 6_000_000)), "100:00");
    assert_eq!(video.wake(ms(2300)), ms(700));
    assert_eq!(video.wake(ms(3000)), ms(1000));
}

// ── from the first frame to the last ──

fn open(kind: Kind) -> Snip {
    Snip::picking(selection(kind), ms(0))
}

/// One call on the selection and what the layer makes of it.
fn act(s: &mut Snip, now: u64, f: impl FnOnce(&mut Selection) -> Act) -> Option<Job> {
    let act = f(s.selection().unwrap());
    s.follow(act, inks(&crate::theme::DAY, None), ms(now), Pace::DESIGN)
}

#[test]
fn the_tag_is_open_in_the_first_frame_and_folds_once() {
    let mut s = open(Kind::Picture);
    let fold = |s: &Snip, now| match s.sight("DP-3", ms(now)) {
        Some(Sight::Pick { fold, says, .. }) => (fold, says.is_some()),
        other => panic!("{other:?}"),
    };
    assert_eq!(fold(&s, 0), (1.0, true));
    assert_eq!(s.deadline(ms(100)), Some(ms(1400)));
    s.settle(ms(1400), Pace::DESIGN);
    assert!(!s.moving(ms(1400)), "another tip does not fold it");
    s.settle(ms(2800), Pace::DESIGN);
    assert!(s.moving(ms(2801)));
    assert_eq!(fold(&s, 2800).0, 1.0);
    assert_eq!(fold(&s, 2800 + FOLD_MS), (0.0, true));
    assert_eq!(s.deadline(ms(2900)), None, "nothing is due any more");
    assert!(!s.moving(ms(2800 + FOLD_MS)));
}

#[test]
fn a_picture_flashes_and_is_gone() {
    let mut s = open(Kind::Picture);
    let whole = r(0, 0, 1920, 1080);
    let job = act(&mut s, 1000, |s| s.key(Key::Space, ms(1000)));
    assert_eq!(job, Some(Job::Shot { screen: with_text(screen()), rect: whole, how: How::Copy, shapes: Vec::new() }));
    assert_eq!(s.sight("DP-3", ms(1000)), Some(Sight::Flash { rect: whole, alpha: FLASH_ALPHA }));
    assert!(!s.is_picking() && !s.painted() && s.moving(ms(1100)) && !s.gone(ms(1199)));
    assert!(s.gone(ms(1000 + FLASH_MS)));
    // Without motion there is no flash at all.
    let mut s = open(Kind::Picture);
    let act = s.selection().unwrap().key(Key::Space, ms(0));
    s.follow(act, inks(&crate::theme::DAY, None), ms(0), Pace { controls: 0.0, decor: 0.0 });
    assert!(s.gone(ms(0)));
}

#[test]
fn a_recording_shows_its_time_until_it_stops() {
    let mut s = open(Kind::Video);
    let job = act(&mut s, 0, |s| s.key(Key::Space, ms(0)));
    assert!(matches!(job, Some(Job::Record { .. })) && s.is_recording() && s.video().is_none() && s.painted());
    let (dir, fake) = (Dir::new("stage"), Arc::new(Fake { installed: &["wf-recorder"], ..Default::default() }));
    let video = record(&fake, &dir.0, false).unwrap();
    assert_eq!(s.started(video.clone()), None);
    assert_eq!(s.sight("DP-3", ms(3500)), Some(Sight::Record { rect: video.rect, time: "00:02".into() }));
    assert_eq!(s.sight("DP-2", ms(3500)), None);
    assert_eq!(s.deadline(ms(3500)), Some(ms(4000)));
    let mut state = crate::state::State::new(config::Config::default(), crate::clock::ClockTime::hms(10, 0, 0), NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
    state.snip = Some(s.clone());
    assert_eq!(state.restart_waits_for(), Some("a video is being recorded"));
    // One that arrives when nobody waits for it is handed back.
    assert_eq!(open(Kind::Video).started(video.clone()), Some(video));
}

// ── the real runner, on programs the test starts itself ──

fn argv(line: &[&str]) -> Vec<String> {
    line.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_real_runner_reads_feeds_and_reports_failure() {
    assert_eq!(System.read(&argv(&["printf", "ab"])).unwrap(), b"ab");
    System.feed(&argv(&["grep", "-q", "needle"]), b"a needle\n").unwrap();
    assert!(System.feed(&argv(&["false"]), b"").is_err());
    assert!(System.read(&argv(&["hyprshell-no-such-program"])).is_err());
    assert!(System.has("sh") && !System.has("hyprshell-no-such-program"));
}

#[test]
fn the_real_runner_stops_with_sigint_and_waits_for_the_end() {
    // Writes only after SIGINT, as a recorder closes its file.
    let dir = Dir::new("sigint");
    std::fs::create_dir_all(&dir.0).unwrap();
    let file = dir.0.join("done");
    let script = format!("trap 'sleep 0.1; echo end > {}; exit 0' INT; touch {}; while :; do sleep 0.02; done", file.display(), dir.0.join("up").display());
    let p: Arc<dyn Process> = System.start(&argv(&["bash", "-c", &script])).unwrap().into();
    while !dir.0.join("up").exists() {
        std::thread::sleep(ms(5));
    }
    let waiter = { let p = p.clone(); std::thread::spawn(move || p.wait()) };
    p.interrupt().unwrap();
    waiter.join().unwrap().unwrap();
    assert_eq!(std::fs::read_to_string(file).unwrap(), "end\n");
    p.interrupt().unwrap(); // it is gone: nothing is signalled
}

#[test]
fn a_stop_that_came_too_early_is_said_again() {
    // wf-recorder is deaf to a SIGINT in its first moments.
    let script = "trap 'trap \"exit 0\" INT' INT; echo; while :; do sleep 0.02; done";
    let p = System.start(&argv(&["bash", "-c", script])).unwrap();
    std::thread::sleep(ms(100));
    p.interrupt().unwrap();
    p.wait().unwrap();
}

// ── drawing ──

fn grey(width: u32, height: u32) -> Frame {
    Frame { width, height, rgb: vec![128; (width * height * 3) as usize] }
}

fn pixel(f: &Frame, x: i32, y: i32) -> [u8; 3] {
    let at = ((y as u32 * f.width + x as u32) * 3) as usize;
    [f.rgb[at], f.rgb[at + 1], f.rgb[at + 2]]
}

fn drawing() -> draw::Drawing {
    draw::Drawing::new(r(100, 50, 400, 300), (1.0, 1.0), inks(&crate::theme::DAY, None))
}

fn stroke(d: &mut draw::Drawing, tool: Tool, places: &[(i32, i32)]) {
    d.hand(Hand::Tool(tool));
    d.hand(Hand::Press(places[0]));
    places[1..].iter().for_each(|p| assert_eq!(d.hand(Hand::Moved(*p)), draw::Then::Nothing));
    d.hand(Hand::Release);
}

#[test]
fn what_is_hidden_is_not_in_the_picture() {
    let mut d = drawing();
    stroke(&mut d, Tool::Hide, &[(150, 100), (250, 160)]);
    let base = noise(600, 400);
    let out = painted(&base, d.shapes(), d.area);
    assert_eq!((out.width, out.height), (400, 300));
    let fill = pixel(&out, 60, 60);
    for (x, y) in (50..150).flat_map(|x| (50..110).map(move |y| (x, y))) {
        assert_eq!(pixel(&out, x, y), fill, "at {x} {y}");
    }
    assert_eq!(pixel(&out, 49, 60), pixel(&base, 149, 110), "beside it nothing changed");
}

#[test]
fn painting_the_stale_parts_makes_the_whole_picture() {
    let base = noise(600, 400);
    let mut d = drawing();
    let mut seen = paint(&base, &[], false, d.area);
    let mut update = |d: &mut draw::Drawing| {
        let Some(part) = d.take_stale() else { return };
        let (new, wide) = (paint(&base, d.shapes(), d.typing(), part), d.area.w as usize * 4);
        for (i, row) in new.chunks_exact(part.w as usize * 4).enumerate() {
            let at = (part.y - d.area.y) as usize * wide + i * wide + (part.x - d.area.x) as usize * 4;
            seen[at..at + row.len()].copy_from_slice(row);
        }
    };
    for (i, tool) in Tool::ALL.into_iter().filter(|t| *t != Tool::Text).enumerate() {
        let i = i as i32 * 30;
        d.hand(Hand::Width(i as usize / 30 % 3));
        d.hand(Hand::Tool(tool));
        d.hand(Hand::Press((130 + i, 90)));
        for step in 0..12 {
            d.hand(Hand::Moved((130 + i + step * 17, 90 + (step * step) % 71)));
            update(&mut d);
        }
        d.hand(Hand::Release);
        update(&mut d);
    }
    stroke(&mut d, Tool::Text, &[(200, 200)]);
    for c in ["S", "late", " Ägj"] {
        d.hand(Hand::Type(c.into()));
        update(&mut d);
    }
    d.hand(Hand::Backspace);
    d.hand(Hand::Enter);
    d.hand(Hand::Undo);
    update(&mut d);
    d.hand(Hand::Redo);
    d.hand(Hand::Undo);
    d.hand(Hand::Undo);
    update(&mut d);
    // A curve that is clipped is cut into other pieces: its soft edge differs a little.
    let whole = paint(&base, d.shapes(), false, d.area);
    let off = seen.iter().zip(&whole).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(off <= Some(12), "{off:?}");
}

#[test]
fn undo_takes_one_shape_and_a_new_one_ends_redo() {
    let mut d = drawing();
    stroke(&mut d, Tool::Pen, &[(150, 100), (160, 110)]);
    stroke(&mut d, Tool::Box, &[(200, 100), (260, 140)]);
    d.hand(Hand::Undo);
    assert_eq!((d.shapes().len(), d.can_redo()), (1, true));
    d.hand(Hand::Redo);
    assert_eq!(d.shapes().len(), 2);
    d.hand(Hand::Undo);
    stroke(&mut d, Tool::Arrow, &[(200, 100), (260, 140)]);
    assert!(!d.can_redo());
    stroke(&mut d, Tool::Arrow, &[(200, 100)]);
    assert_eq!(d.shapes().len(), 2, "a click is no arrow");
}

#[test]
fn escape_and_enter_end_the_text_first() {
    let mut d = drawing();
    stroke(&mut d, Tool::Text, &[(200, 200)]);
    d.hand(Hand::Type("p\u{8}".into()));
    assert_eq!(d.shapes()[0].words, "p");
    assert_eq!(d.hand(Hand::Escape), draw::Then::Nothing);
    assert_eq!(d.hand(Hand::Escape), draw::Then::Close);
    assert_eq!(d.hand(Hand::Enter), draw::Then::Take(How::Copy));
    // One without letters leaves nothing.
    stroke(&mut d, Tool::Text, &[(200, 200)]);
    d.hand(Hand::Take(How::Save));
    assert_eq!(d.shapes().len(), 1);
}

#[test]
fn drawing_begins_on_the_box_and_its_shapes_go_along() {
    let mut s = open(Kind::Draw);
    assert_eq!(act(&mut s, 0, |s| s.key(Key::Space, ms(0))), None);
    assert!(s.is_drawing() && s.is_picking() && s.holds("DP-3") && !s.moving(ms(0)));
    assert!(matches!(s.sight("DP-3", ms(0)), Some(Sight::Draw { .. })));
    for hand in [Hand::Press((10, 10)), Hand::Moved((40, 40)), Hand::Release] {
        assert_eq!(s.draw(hand, ms(0), Pace::DESIGN), Ok(None));
    }
    let Ok(Some(Job::Shot { shapes, how: How::Pin, .. })) = s.draw(Hand::Take(How::Pin), ms(0), Pace::DESIGN) else { panic!() };
    assert_eq!(shapes.len(), 1);
    assert!(!s.is_picking());
    let mut s = open(Kind::Draw);
    act(&mut s, 0, |s| s.key(Key::Space, ms(0)));
    assert_eq!(s.draw(Hand::Escape, ms(0), Pace::DESIGN), Err(()));
}

#[test]
fn letters_take_the_lit_box_another_way() {
    for (key, how) in [(Key::Pin, How::Pin), (Key::Edit, How::Edit), (Key::Draw, How::Draw), (Key::Scroll, How::Scroll)] {
        assert!(matches!(selection(Kind::Picture).key(key, ms(0)), Act::Shot { how: h, .. } if h == how));
    }
}

// ── pins ──

#[test]
fn a_pin_follows_the_hand_and_stays_reachable() {
    let mut p = Pins::default();
    let (a, b) = (p.add("DP-3", r(100, 100, 300, 200)), p.add("DP-3", r(150, 150, 300, 200)));
    p.moved((120, 130), SCREEN);
    assert_eq!(p.on("DP-3").next().unwrap().rect, r(100, 100, 300, 200), "nothing is held");
    p.grab(a);
    assert_eq!(p.on("DP-3").last().unwrap().id, a, "what is held lies on top");
    p.moved((220, 330), SCREEN);
    assert_eq!(p.on("DP-3").last().unwrap().rect, r(200, 300, 300, 200));
    p.moved((-900, 5000), SCREEN);
    assert_eq!(p.on("DP-3").last().unwrap().rect, r(-252, 1032, 300, 200));
    p.let_go();
    p.rehome("DP-3", "DP-2", (800, 600));
    assert_eq!((p.on("DP-3").count(), p.on("DP-2").last().unwrap().rect), (0, r(-252, 552, 300, 200)));
    p.close(a);
    p.close(b);
    assert!(p.is_empty());
}

// ── pages that scroll ──

/// A page of text lines under a bar that stands still, scrolled smoothly.
struct Paper {
    page: Frame,
    window: (u32, u32),
    bars: u32,
    at: f32,
    to: f32,
    notch: f32,
    /// Of the way there in one look.
    smooth: f32,
    time: Duration,
    turns: usize,
}

fn page(width: u32, height: u32) -> Frame {
    let mut f = Frame { width, height, rgb: vec![245; (width * height * 3) as usize] };
    let mut n = 77_u32;
    let mut random = move || {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        n >> 16
    };
    // Lines of letters, with a gap now and then.
    let mut y = 10;
    while y + 12 < height {
        let long = width / 4 + random() % (width * 3 / 4);
        for x in (8..long.max(9)).step_by(3) {
            let (up, down) = (random() % 6, 6 + random() % 6);
            for y in y + up..y + down {
                let at = ((y * width + x) * 3) as usize;
                f.rgb[at..at + 6.min(((width - x) * 3) as usize)].fill(30);
            }
        }
        y += if random() % 7 == 0 { 60 } else { 18 };
    }
    f
}

impl Paper {
    fn new(page: Frame) -> Self {
        Paper { page, window: (400, 500), bars: 0, at: 0.0, to: 0.0, notch: 53.0, smooth: 1.0, time: ms(0), turns: 0 }
    }
}

impl scroll::Page for Paper {
    fn look(&mut self) -> Result<Frame, SnipError> {
        self.at += (self.to - self.at) * self.smooth;
        if (self.to - self.at).abs() < 1.0 {
            self.at = self.to;
        }
        let (w, h) = self.window;
        let mut f = self.page.crop(r(0, self.at.round() as i32, w as i32, h as i32));
        let bar = (self.bars * w * 3) as usize;
        let end = f.rgb.len();
        f.rgb[..bar].fill(60);
        f.rgb[end - bar..].fill(90);
        Ok(f)
    }
    fn turn(&mut self, notches: i32) -> bool {
        self.turns += 1;
        self.to = (self.to + notches as f32 * self.notch).min((self.page.height - self.window.1) as f32);
        true
    }
    fn rest(&mut self, time: Duration) {
        self.time += time;
    }
    fn now(&self) -> Duration {
        self.time
    }
}

fn scrolled(paper: &mut Paper) -> (Frame, End) {
    scroll::follow(paper, &Halt::default(), |_| {}).unwrap()
}

#[test]
fn a_page_comes_out_as_it_is() {
    for smooth in [1.0, 0.5, 0.2] {
        let mut paper = Paper { smooth, ..Paper::new(page(400, 3777)) };
        let (all, end) = scrolled(&mut paper);
        assert_eq!((all.height, end), (3777, End::Done), "smooth {smooth}");
        assert!(all.rgb == paper.page.rgb, "smooth {smooth}");
    }
}

#[test]
fn bars_that_stand_still_are_in_it_once() {
    let mut paper = Paper { bars: 40, ..Paper::new(page(400, 3000)) };
    let (all, end) = scrolled(&mut paper);
    assert_eq!((all.height, end), (3000, End::Done));
    let row = 400 * 3;
    assert!(all.rgb[..40 * row].iter().all(|v| *v == 60) && all.rgb[2960 * row..].iter().all(|v| *v == 90));
    assert!(all.rgb[40 * row..2960 * row] == paper.page.rgb[40 * row..2960 * row]);
}

#[test]
fn what_does_not_scroll_is_one_picture() {
    let mut paper = Paper::new(page(400, 500));
    let (all, end) = scrolled(&mut paper);
    assert_eq!((all.height, end, paper.turns), (500, End::Still, 2));
}

#[test]
fn a_page_that_becomes_another_one_keeps_what_there_was() {
    struct Jumps(Paper);
    impl scroll::Page for Jumps {
        fn look(&mut self) -> Result<Frame, SnipError> {
            let f = self.0.look()?;
            Ok(if self.0.at > 900.0 { noise(400, 500) } else { f })
        }
        fn turn(&mut self, n: i32) -> bool {
            self.0.turn(n)
        }
        fn rest(&mut self, t: Duration) {
            self.0.rest(t);
        }
        fn now(&self) -> Duration {
            self.0.now()
        }
    }
    let mut paper = Jumps(Paper::new(page(400, 3000)));
    let (all, end) = scroll::follow(&mut paper, &Halt::default(), |_| {}).unwrap();
    assert_eq!(end, End::Lost);
    assert!(all.height > 500 && all.rgb == paper.0.page.rgb[..all.rgb.len()]);
}

#[test]
fn a_page_ends_when_it_is_told_to() {
    let halt = Halt::default();
    let mut paper = Paper::new(page(400, 9000));
    let stop = halt.clone();
    let (all, end) = scroll::follow(&mut paper, &halt, |tall| if tall > 2000 { stop.now() }).unwrap();
    assert_eq!(end, End::Done);
    assert!((2000..3000).contains(&all.height), "{}", all.height);
}

#[test]
fn a_caret_that_blinks_is_no_scroll() {
    let a = page(400, 500);
    let mut b = a.clone();
    for y in 100..118 {
        let at = (y * 400 + 200) * 3;
        b.rgb[at..at + 6].fill(200);
    }
    assert_eq!(scroll::shift(&a, &b, 0), scroll::Shift::None);
    assert_eq!(scroll::shift(&a, &grey(400, 500), 0), scroll::Shift::Unknown);
}

#[test]
fn stopping_a_scroll_ends_it_and_takes_no_video() {
    let mut state = crate::state::State::new(config::Config::default(), crate::clock::ClockTime::hms(10, 0, 0), NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
    let mut s = open(Kind::Scroll);
    let Some(Job::Scroll { halt, .. }) = act(&mut s, 0, |s| s.key(Key::Space, ms(0))) else { panic!() };
    s.grew(&Halt::default(), 5);
    assert!(matches!(s.sight("DP-3", ms(0)), Some(Sight::Record { time, .. }) if time == "scroll"));
    s.grew(&halt, 1500);
    assert!(matches!(s.sight("DP-3", ms(0)), Some(Sight::Record { time, .. }) if time == "1500 px"));
    state.snip = Some(s);
    assert!(state.restart_waits_for().is_some());
    assert_eq!(state.snip_stop(), None);
    assert!(halt.asked() && state.snip.is_none());
}

// ── gif ──

#[test]
fn a_gif_is_made_of_the_video_and_replaces_it() {
    let (dir, fake) = (Dir::new("gif"), Arc::new(Fake { installed: &["wf-recorder", "ffmpeg"], ..Default::default() }));
    let video = record_as(&fake, &dir.0, Kind::Gif).unwrap();
    std::fs::write(&video.path, b"mp4").unwrap();
    video.finish(&fake).unwrap();
    let log = fake.log.lock().unwrap();
    assert!(log[0].contains("yuv444p") && log[1].contains("palettegen") && log[2].contains("paletteuse"), "{log:?}");
    assert!(log[2].ends_with(".gif") && !video.path.exists());
}

#[test]
fn a_gif_that_fails_leaves_the_video() {
    let (dir, fake) = (Dir::new("nogif"), Arc::new(Fake { installed: &["wf-recorder", "ffmpeg"], ..Default::default() }));
    let video = record_as(&fake, &dir.0, Kind::Gif).unwrap();
    std::fs::write(&video.path, b"mp4").unwrap();
    let broken = Arc::new(Fake { refuse: true, ..Default::default() });
    assert!(video.finish(&broken).is_err());
    assert!(video.path.exists());
    let none = Arc::new(Fake { installed: &["wf-recorder"], ..Default::default() });
    assert!(matches!(record_as(&none, &dir.0, Kind::Gif), Err(SnipError::NoGif)));
}

// ── a color from the wheel ──

#[test]
fn the_wheel_gives_any_color_and_the_next_stroke_has_it() {
    let mut d = drawing();
    d.hand(Hand::Ink(OWN));
    assert!(d.mixing);
    // Hue 90, half strength.
    d.hand(Hand::Mix(0.0, crate::wheel::RADIUS / 2.0));
    d.hand(Hand::Light(0.5));
    assert_eq!(d.inks[OWN].hex(), "#80BF40");
    // Without light it is black, and has its hue again after.
    d.hand(Hand::Light(0.0));
    assert_eq!(d.inks[OWN].hex(), "#000000");
    d.hand(Hand::LightStep(25.0));
    assert_eq!(d.inks[OWN].hex(), "#80BF40");
    stroke(&mut d, Tool::Pen, &[(150, 100), (160, 110)]);
    assert_eq!((d.shapes()[0].color.hex(), d.mixing), ("#80BF40".into(), false), "drawing closes the wheel");
    // Far outside is full strength, not more.
    d.hand(Hand::Mix(9000.0, 0.0));
    assert_eq!(d.inks[OWN].hex(), "#FF0000");
    assert_eq!(d.shapes()[0].color.hex(), "#80BF40", "what is drawn stays");
}

#[test]
fn the_wheel_closes_before_the_drawing_and_colors_a_text() {
    let mut d = drawing();
    stroke(&mut d, Tool::Text, &[(200, 200)]);
    d.hand(Hand::Type("a".into()));
    d.hand(Hand::Ink(OWN));
    d.hand(Hand::Mix(crate::wheel::RADIUS, 0.0));
    assert_eq!(d.shapes()[0].color, d.inks[OWN]);
    assert_eq!(d.hand(Hand::Escape), draw::Then::Nothing);
    assert!(!d.mixing && d.typing());
    d.hand(Hand::Ink(OWN));
    d.hand(Hand::Ink(OWN));
    assert!(!d.mixing, "a second click closes it");
    d.hand(Hand::Ink(OWN));
    d.hand(Hand::Ink(0));
    assert!(!d.mixing);
}

#[test]
fn a_mixed_color_is_there_for_the_next_drawing() {
    let mut state = crate::state::State::new(config::Config::default(), crate::clock::ClockTime::hms(10, 0, 0), NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
    for want in ["#6F1FD0", "#FF0000"] {
        state.snip = Some(open(Kind::Draw));
        state.snip_do(|s, now| s.key(Key::Space, now));
        assert_eq!(state.snip.as_mut().unwrap().drawing().unwrap().2.inks[OWN].hex(), want);
        state.snip_draw(Hand::Mix(crate::wheel::RADIUS, 0.0));
        state.snip_draw(Hand::Light(0.5));
    }
}

#[test]
fn the_wheel_has_room_beside_the_tools() {
    let tools = r(400, 900, 1200, 40);
    assert_eq!(wheel_plate(tools, 900, (146, 180), SCREEN), r(827, 710, 146, 180));
    assert_eq!(wheel_plate(r(3, 100, 1200, 40), 20, (146, 180), SCREEN), r(3, 150, 146, 180));
}
