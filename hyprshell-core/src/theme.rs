//! Slate design tokens, and the user's own colors on top of them. The token
//! values are generated from `tokens/tokens.json`; do not edit those by hand.
//! Lives in `hyprshell-core`: plain data, no iced, no wgpu.
//!
//! Wiring: every view takes its palette from [`Palette::of`] with
//! `config.colors`, which the open color menu changes during a drag.

use crate::color::{Hsl, Rgba};
use crate::config::{Colors, Ground, Mode};

/// Every color of one mode. Fields carry the token's name.
#[derive(Clone, PartialEq, Debug)]
pub struct Palette {
    /// The field behind everything: wallpaper, bar, panel bodies.
    pub ground: Rgba,
    /// The sheet: plates, bar cells, frames around the swirl, title notches, ghost dots on ground.
    pub plate: Rgba,
    /// A plate, row or cell under the pointer.
    pub plate_hi: Rgba,
    /// Rules between rows, unlit dots, busy workspaces.
    pub slit: Rgba,
    /// Text on ground, plate and plate-hi.
    pub ink: Rgba,
    /// Secondary text on ground, plate and plate-hi.
    pub ink_2: Rgba,
    /// Lettering you can press, dot traces, marks, focus ring.
    pub accent: Rgba,
    /// Solid accent: outline of the selected lettering, active workspace, window border.
    pub accent_fill: Rgba,
    /// Letters and numbers on accent-fill.
    pub on_accent: Rgba,
    /// Text on swirl-2.
    pub on_swirl_2: Rgba,
    /// Text on swirl-3.
    pub on_swirl_3: Rgba,
    /// Critical load or battery.
    pub red: Rgba,
    /// Text and dots on red.
    pub on_red: Rgba,
    /// A vital that is well, heavy and critical: its words and its heartbeat, on
    /// ground, plate and plate-hi.
    pub vitals: [Rgba; 3],
    /// The dark ground of code in both modes: code in ask, terminals, the crosshair's preview.
    /// With a ground of the user's it is the one of the night. No other color of theirs moves it,
    /// nor the two below.
    pub well: Rgba,
    /// Text on well.
    pub on_well: Rgba,
    /// Secondary text on well: comments, line numbers, the name of the language.
    pub on_well_2: Rgba,
    /// Dims the screen behind the game menu and the snip layer.
    pub scrim: Rgba,
    /// Dark edge around the crosshair, so it shows on any game.
    pub scrim_ink: Rgba,
    /// Boxes and frames of the snip layer.
    pub snip_line: Rgba,
    /// Red channel of the chromatic aberration on arriving marks.
    pub glitch_red: Rgba,
    /// Cyan channel of the chromatic aberration on arriving marks.
    pub glitch_cyan: Rgba,
    /// The four inks of the paint, most to least. Multiply by `swirl_dim` when drawing.
    pub swirl: [Rgba; 4],
    /// 1.0 by day, 0.8 at night.
    pub swirl_dim: f32,
}

/// Contrast custom text has on every ground, and accent and secondary text.
const TEXT_RATIO: f64 = 7.0;
const ACCENT_RATIO: f64 = 4.6;

impl Palette {
    /// The palette of the mode with the user's colors on it. Text and accent
    /// are corrected in lightness until they read; fills keep the exact color.
    pub fn of(colors: &Colors) -> Self {
        let mut p = match colors.mode {
            Mode::Day => DAY,
            Mode::Night => NIGHT,
        };
        if let Some(ground) = colors.ground {
            p.stand(ground, colors.mode);
            let mut night = NIGHT;
            night.stand(ground, Mode::Night);
            p.well = night.ground;
            p.on_well = p.on_well.readable(&[p.well], TEXT_RATIO);
            p.on_well_2 = p.on_well_2.readable(&[p.well], ACCENT_RATIO);
        }
        let grounds = [p.plate, p.ground, p.plate_hi];
        if let Some(swirl) = colors.swirl {
            p.swirl = swirl;
            p.on_swirl_2 = swirl[1].letters();
            p.on_swirl_3 = swirl[2].letters();
        }
        if let Some(text) = colors.text {
            p.ink = text.readable(&grounds, TEXT_RATIO);
            p.ink_2 = p.ink.mix(p.plate, 0.36).readable(&grounds, ACCENT_RATIO);
        }
        if let Some(accent) = colors.accent {
            p.accent = accent.readable(&grounds, ACCENT_RATIO);
            p.accent_fill = accent;
            p.on_accent = accent.letters();
        }
        p
    }

    fn stand(&mut self, ground: Ground, mode: Mode) {
        match (ground, ground.picked(mode)) {
            (Ground::One(picked), _) => self.stand_on(picked),
            (Ground::Each { .. }, Some(picked)) => self.stand_exactly_on(picked),
            (Ground::Each { .. }, None) => {}
        }
    }

    /// The ground the user set for this mode, never moved: the text and the
    /// accent move instead. The sheet, the light and the rules are as far from
    /// it in lightness as the design has them, on the other side where there is
    /// no room or where text reads better that way.
    fn stand_exactly_on(&mut self, picked: Rgba) {
        let from = self.ground.hsl().l;
        let [plate, plate_hi, slit] = [self.plate, self.plate_hi, self.slit].map(|c| c.hsl().l - from);
        let own = picked.hsl();
        let room = |far: f64| (0.0..=1.0).contains(&(own.l + far));
        let shade = |far: f64| Hsl { l: own.l + far, ..own }.rgba();
        let mut best = 0.0;
        for side in [1.0, -1.0] {
            let grounds = [shade(side * plate), picked, shade(side * plate_hi)];
            let reads = Rgba::farthest(&grounds).worst_on(&grounds).min(TEXT_RATIO);
            if room(side * plate_hi) && reads > best {
                best = reads;
                [self.plate, self.ground, self.plate_hi] = grounds;
                self.slit = shade(if room(side * slit) { side * slit } else { -side * slit });
            }
        }
        let grounds = [self.plate, self.ground, self.plate_hi];
        self.ink = self.ink.readable(&grounds, TEXT_RATIO);
        self.ink_2 = self.ink_2.readable(&grounds, ACCENT_RATIO);
        self.accent = self.accent.readable(&grounds, ACCENT_RATIO);
        self.vitals = self.vitals.map(|c| c.readable(&grounds, ACCENT_RATIO));
    }

    /// The user's one ground for both modes, and the sheet, the light and the rules as far from it
    /// in lightness as the design has them. It is moved in lightness only,
    /// until the mode's own text reads on all of them and none is cut off at white.
    fn stand_on(&mut self, picked: Rgba) {
        let from = self.ground.hsl().l;
        let [plate, plate_hi, slit] = [self.plate, self.plate_hi, self.slit].map(|c| c.hsl().l - from);
        let step = if self.ink.luminance() > 0.5 { -0.01 } else { 0.01 };
        let picked = picked.hsl();
        let shade = |l: f64| Hsl { l: l.clamp(0.0, 1.0), ..picked }.rgba();
        let mut l = picked.l.min(1.0 - plate_hi);
        for _ in 0..100 {
            (self.ground, self.plate, self.plate_hi, self.slit) = (shade(l), shade(l + plate), shade(l + plate_hi), shade(l + slit));
            if [self.ground, self.plate, self.plate_hi].iter().all(|g| self.ink.contrast(*g) >= TEXT_RATIO) {
                break;
            }
            l = (l + step).clamp(0.0, 1.0 - plate_hi);
        }
        let grounds = [self.plate, self.ground, self.plate_hi];
        self.ink_2 = self.ink_2.readable(&grounds, ACCENT_RATIO);
        self.accent = self.accent.readable(&grounds, ACCENT_RATIO);
        self.vitals = self.vitals.map(|c| c.readable(&grounds, ACCENT_RATIO));
    }

    /// The same colors, all of them this much there: 1 is unchanged. For a
    /// card that fades as one.
    pub fn faded(&self, alpha: f32) -> Self {
        let mut p = self.clone();
        let inks = p.swirl.iter_mut().chain(&mut p.vitals);
        for c in inks.chain([
            &mut p.ground, &mut p.plate, &mut p.plate_hi, &mut p.slit, &mut p.ink, &mut p.ink_2, &mut p.accent, &mut p.accent_fill,
            &mut p.on_accent, &mut p.on_swirl_2, &mut p.on_swirl_3, &mut p.red, &mut p.on_red, &mut p.scrim, &mut p.scrim_ink,
            &mut p.snip_line, &mut p.glitch_red, &mut p.glitch_cyan, &mut p.well, &mut p.on_well, &mut p.on_well_2,
        ]) {
            c.a *= alpha;
        }
        p
    }
}

pub const DAY: Palette = Palette {
    ground: Rgba::new(0.87451, 0.870588, 0.752941, 1.0),
    plate: Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    plate_hi: Rgba::new(0.976471, 0.964706, 0.886275, 1.0),
    slit: Rgba::new(0.811765, 0.803922, 0.666667, 1.0),
    ink: Rgba::new(0.082353, 0.062745, 0.101961, 1.0),
    ink_2: Rgba::new(0.345098, 0.321569, 0.286275, 1.0),
    accent: Rgba::new(0.435294, 0.121569, 0.815686, 1.0),
    accent_fill: Rgba::new(0.435294, 0.121569, 0.815686, 1.0),
    on_accent: Rgba::new(1.0, 1.0, 1.0, 1.0),
    on_swirl_2: Rgba::new(0.082353, 0.062745, 0.101961, 1.0),
    on_swirl_3: Rgba::new(0.082353, 0.062745, 0.101961, 1.0),
    red: Rgba::new(0.827451, 0.12549, 0.227451, 1.0),
    on_red: Rgba::new(1.0, 1.0, 1.0, 1.0),
    vitals: [Rgba::new(0.121569, 0.419608, 0.180392, 1.0), Rgba::new(0.443137, 0.364706, 0.0, 1.0), Rgba::new(0.721569, 0.109804, 0.2, 1.0)],
    well: Rgba::new(0.090196, 0.070588, 0.121569, 1.0),
    on_well: Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    on_well_2: Rgba::new(0.654902, 0.607843, 0.721569, 1.0),
    scrim: Rgba::new(0.082353, 0.062745, 0.101961, 0.5),
    scrim_ink: Rgba::new(0.082353, 0.062745, 0.101961, 1.0),
    snip_line: Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    glitch_red: Rgba::new(1.0, 0.121569, 0.239216, 1.0),
    glitch_cyan: Rgba::new(0.0, 0.835294, 0.94902, 1.0),
    swirl: [
        Rgba::new(0.435294, 0.121569, 0.815686, 1.0),
        Rgba::new(0.070588, 0.709804, 0.807843, 1.0),
        Rgba::new(1.0, 0.85098, 0.121569, 1.0),
        Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    ],
    swirl_dim: 1.0,
};

pub const NIGHT: Palette = Palette {
    ground: Rgba::new(0.090196, 0.070588, 0.121569, 1.0),
    plate: Rgba::new(0.145098, 0.113725, 0.192157, 1.0),
    plate_hi: Rgba::new(0.2, 0.160784, 0.247059, 1.0),
    slit: Rgba::new(0.262745, 0.215686, 0.309804, 1.0),
    ink: Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    ink_2: Rgba::new(0.670588, 0.631373, 0.690196, 1.0),
    accent: Rgba::new(0.713725, 0.54902, 1.0, 1.0),
    accent_fill: Rgba::new(0.541176, 0.247059, 0.941176, 1.0),
    on_accent: Rgba::new(1.0, 1.0, 1.0, 1.0),
    on_swirl_2: Rgba::new(0.082353, 0.062745, 0.101961, 1.0),
    on_swirl_3: Rgba::new(0.082353, 0.062745, 0.101961, 1.0),
    red: Rgba::new(0.827451, 0.12549, 0.227451, 1.0),
    on_red: Rgba::new(1.0, 1.0, 1.0, 1.0),
    vitals: [Rgba::new(0.239216, 0.862745, 0.415686, 1.0), Rgba::new(1.0, 0.85098, 0.121569, 1.0), Rgba::new(1.0, 0.380392, 0.4, 1.0)],
    well: Rgba::new(0.090196, 0.070588, 0.121569, 1.0),
    on_well: Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    on_well_2: Rgba::new(0.654902, 0.607843, 0.721569, 1.0),
    scrim: Rgba::new(0.031373, 0.019608, 0.047059, 0.62),
    scrim_ink: Rgba::new(0.082353, 0.062745, 0.101961, 1.0),
    snip_line: Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    glitch_red: Rgba::new(1.0, 0.121569, 0.239216, 1.0),
    glitch_cyan: Rgba::new(0.0, 0.835294, 0.94902, 1.0),
    swirl: [
        Rgba::new(0.435294, 0.121569, 0.815686, 1.0),
        Rgba::new(0.070588, 0.709804, 0.807843, 1.0),
        Rgba::new(1.0, 0.85098, 0.121569, 1.0),
        Rgba::new(0.92549, 0.909804, 0.796078, 1.0),
    ],
    swirl_dim: 0.8,
};

/// Sizes in logical pixels.
pub mod size {
    /// Width of a slit in a double slit; one grid unit of menu lettering.
    pub const SPACE_1: f32 = 3.0;
    /// Gap between groups in the bar.
    pub const SPACE_2: f32 = 6.0;
    /// Cream frame around a swirl window; inset of a plate.
    pub const SPACE_3: f32 = 12.0;
    /// Padding inside a plate.
    pub const SPACE_4: f32 = 20.0;
    /// The step between two merged plates; height of the top swirl strip.
    pub const SPACE_5: f32 = 44.0;
    /// Bottom bar, exclusive zone included.
    pub const BAR_HEIGHT: f32 = 32.0;
    /// Every cell in the bar.
    pub const CELL_HEIGHT: f32 = 24.0;
    /// A side panel, swirl column included.
    pub const SIDE_WIDTH: f32 = 440.0;
    /// Swirl column on the outer edge of a side panel.
    pub const COLUMN_WIDTH: f32 = 56.0;
    /// Search field and match list of run.
    pub const RUN_WIDTH: f32 = 640.0;
    /// Horizontal radius of every corner.
    pub const CORNER_X: f32 = 30.0;
    /// Vertical radius of every corner.
    pub const CORNER_Y: f32 = 19.0;
    /// Horizontal radius of rows, chips and the field.
    pub const CORNER_SM_X: f32 = 14.0;
    /// Vertical radius of rows, chips and the field.
    pub const CORNER_SM_Y: f32 = 9.0;
    /// Bar cells, readouts, workspace previews.
    pub const CELL: f32 = 4.0;
}

/// Font families and text sizes: `(size, line height)` in logical pixels.
pub mod text {
    pub const LETTERING: &str = "Slate Grid";
    pub const DOTS: &str = "Slate Dots";
    pub const TEXT: &str = "Gemunu Libre";

    /// LETTERING, weight 400. The header of a surface, in ink.
    pub const TITLE: (f32, f32) = (30.0, 40.0);
    /// LETTERING, weight 400. Every header inside a surface, in ink: sections, the month, the app a notification comes from, the window name in the bar.
    pub const HEAD: (f32, f32) = (20.0, 24.0);
    /// LETTERING, weight 400. Quit menu entries.
    pub const MENU: (f32, f32) = (30.0, 44.0);
    /// LETTERING, weight 400. Actions inside panels, app names in run.
    pub const MENU_SM: (f32, f32) = (24.0, 30.0);
    /// LETTERING, weight 400. The bar clock.
    pub const MENU_XS: (f32, f32) = (20.0, 24.0);
    /// DOTS, weight 400. Text nobody needs to act: empty fields, nothing waiting, loading.
    pub const QUIET: (f32, f32) = (30.0, 40.0);
    /// DOTS, weight 400. One short word where 30px does not fit, in ink.
    pub const QUIET_SM: (f32, f32) = (20.0, 20.0);
    /// TEXT, weight 400. Option rows: label left, value right.
    pub const OPTION: (f32, f32) = (20.0, 30.0);
    /// TEXT, weight 400. Sentences, messages, window names in the bar.
    pub const BODY: (f32, f32) = (18.0, 24.0);
    /// TEXT, weight 400. Readings, times, sources in panels.
    pub const SMALL: (f32, f32) = (16.0, 20.0);
    /// TEXT, weight 400. Uppercase instruction on a yellow tab.
    pub const CAPTION: (f32, f32) = (16.0, 22.0);
    /// TEXT, weight 400. Everything in the bar.
    pub const BAR: (f32, f32) = (15.0, 24.0);
    /// The system's monospace (iced's `Font::MONOSPACE`), weight 400. Code and commands in ask, on well. Nothing else is set in it.
    pub const CODE: (f32, f32) = (15.0, 22.0);
}

/// Durations in milliseconds. `docs/design/motion.json` has every part.
pub mod motion {
    /// A notification that is not urgent.
    pub const NOTIFICATION_LIFE: u64 = 6000;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Mode;

    fn luminance(c: Rgba) -> f32 {
        let f = |v: f32| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }

    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_in_both_modes() {
        for p in [DAY, NIGHT] {
            for ground in [p.ground, p.plate, p.plate_hi] {
                for ink in [p.ink, p.ink_2, p.accent].into_iter().chain(p.vitals) {
                    assert!(contrast(ink, ground) >= 4.5, "{ink:?} on {ground:?}");
                }
            }
            assert!(contrast(p.on_accent, p.accent_fill) >= 4.5);
            assert!(contrast(p.on_swirl_2, p.swirl[1]) >= 4.5);
            assert!(contrast(p.on_swirl_3, p.swirl[2]) >= 4.5);
            assert!(contrast(p.on_red, p.red) >= 4.5);
        }
    }

    #[test]
    fn code_stands_on_the_same_dark_well_in_both_modes() {
        for p in [DAY, NIGHT] {
            assert_eq!([p.well.hex(), p.on_well.hex(), p.on_well_2.hex()], ["#17121F", "#ECE8CB", "#A79BB8"]);
            assert_eq!(p.well, NIGHT.ground, "a terminal has the shell's background");
            assert!(contrast(p.on_well, p.well) >= 7.0 && contrast(p.on_well_2, p.well) >= 4.5);
        }
    }

    #[test]
    fn only_the_users_ground_moves_the_well() {
        let c = Some(hex("#D3203A"));
        for mode in [Mode::Day, Mode::Night] {
            let p = Palette::of(&Colors { mode, text: c, accent: c, swirl: Some([hex("#FFFFFF"); 4]), ..Colors::default() });
            assert_eq!((p.well, p.on_well, p.on_well_2), (DAY.well, DAY.on_well, DAY.on_well_2), "{mode:?}");
            for (ground, well) in [
                (Ground::One(hex("#000000")), "#000000"),
                (Ground::Each { day: c, night: Some(hex("#1A0505")) }, "#1A0505"),
                (Ground::Each { day: c, night: None }, "#17121F"),
            ] {
                let p = Palette::of(&Colors { mode, ground: Some(ground), ..Colors::default() });
                assert_eq!((p.well.hex(), p.on_well), (well.into(), DAY.on_well), "{mode:?}");
                assert!(p.on_well_2.contrast(p.well) >= 4.6);
            }
        }
    }

    #[test]
    fn a_faded_palette_fades_the_well_too() {
        let p = DAY.faded(0.5);
        assert_eq!([p.well.a, p.on_well.a, p.on_well_2.a, p.plate.a], [0.5; 4]);
    }

    #[test]
    fn colors_match_the_token_file() {
        assert_eq!(DAY.ground, Rgba::new(0.874_51, 0.870_588, 0.752_941, 1.0));
        assert!((DAY.scrim.a - 0.5).abs() < 1e-6);
        assert_eq!(DAY.swirl, NIGHT.swirl);
    }

    fn hex(s: &str) -> Rgba {
        Rgba::parse_hex(s).unwrap()
    }

    #[test]
    fn no_custom_color_is_the_stock_palette() {
        assert_eq!(Palette::of(&Colors::default()), DAY);
        assert_eq!(Palette::of(&Colors { mode: Mode::Night, ..Colors::default() }), NIGHT);
    }

    #[test]
    fn custom_inks_paint_the_swirl_and_switch_their_letters() {
        let swirl = ["#FFFFFF", "#104060", "#D3203A", "#000000"].map(hex);
        for (mode, stock) in [(Mode::Day, DAY), (Mode::Night, NIGHT)] {
            let p = Palette::of(&Colors { mode, swirl: Some(swirl), ..Colors::default() });
            let white = hex("#FFFFFF");
            assert_eq!(p, Palette { swirl, on_swirl_2: white, on_swirl_3: white, ..stock });
        }
    }

    // Expected values from the prototype's `readable` and `mix` under node,
    // with plate-hi added to its two grounds.
    #[test]
    fn custom_text_keeps_its_hue_and_reads_in_both_modes() {
        for (mode, text, ink, ink_2) in [
            (Mode::Day, "#12B5CE", "#074A54", "#446562"),
            (Mode::Day, "#104060", "#104060", "#4C636C"),
            (Mode::Night, "#12B5CE", "#14CEEA", "#1EA5C1"),
            (Mode::Night, "#104060", "#84C2EB", "#7999B5"),
        ] {
            let p = Palette::of(&Colors { mode, text: Some(hex(text)), ..Colors::default() });
            assert_eq!((p.ink.hex(), p.ink_2.hex()), (ink.into(), ink_2.into()), "{text} in {mode:?}");
            let stock = if mode == Mode::Day { DAY } else { NIGHT };
            assert_eq!(p, Palette { ink: p.ink, ink_2: p.ink_2, ..stock });
        }
    }

    #[test]
    fn a_custom_accent_is_corrected_as_text_and_exact_as_a_fill() {
        for (mode, accent, out, letters) in [
            (Mode::Day, "#FFD91F", "#715D00", "#15101A"),
            (Mode::Day, "#D3203A", "#B81C33", "#FFFFFF"),
            (Mode::Night, "#FFD91F", "#FFD91F", "#15101A"),
            (Mode::Night, "#104060", "#3A9DDE", "#FFFFFF"),
        ] {
            let p = Palette::of(&Colors { mode, accent: Some(hex(accent)), ..Colors::default() });
            assert_eq!(
                (p.accent.hex(), p.accent_fill.hex(), p.on_accent.hex()),
                (out.into(), accent.into(), letters.into()),
                "{accent} in {mode:?}"
            );
        }
    }

    #[test]
    fn a_custom_ground_is_exact_where_text_reads_and_brings_its_sheet() {
        let on = |mode, ground: &str| Palette::of(&Colors { mode, ground: Some(Ground::One(hex(ground))), ..Colors::default() });
        let p = on(Mode::Night, "#101820");
        assert_eq!(p.ground.hex(), "#101820");
        assert!(p.plate.luminance() > p.ground.luminance() && p.plate_hi.luminance() > p.plate.luminance());
        assert_eq!((p.ink, p.well, p.swirl), (NIGHT.ink, p.ground, NIGHT.swirl));
        assert_eq!(on(Mode::Day, "#C8D8E8").ground.hex(), "#C8D8E8");
        assert_ne!(on(Mode::Day, "#101820").ground.hex(), "#101820", "dark text does not read on it");
    }

    #[test]
    fn everything_reads_on_any_custom_ground() {
        for (mode, stock) in [(Mode::Day, DAY), (Mode::Night, NIGHT)] {
            for i in 0..216u8 {
                let c = Rgba::from_rgba8(i / 36 * 51, i / 6 % 6 * 51, i % 6 * 51, 255);
                let own = Some(hex("#12B5CE"));
                for (text, accent) in [(None, None), (own, own)] {
                    let p = Palette::of(&Colors { mode, ground: Some(Ground::One(c)), text, accent, ..Colors::default() });
                    for ground in [p.ground, p.plate, p.plate_hi] {
                        assert!(p.ink.contrast(ground) >= 7.0, "{c} in {mode:?}");
                        assert!(p.ink_2.contrast(ground) >= 4.6, "{c} in {mode:?}");
                        assert!(p.accent.contrast(ground) >= 4.6, "{c} in {mode:?}");
                        assert!(p.vitals.iter().all(|v| v.contrast(ground) >= 4.6), "{c} in {mode:?}");
                    }
                    let shades = [p.ground, p.plate, p.plate_hi, p.slit];
                    assert!((0..4).all(|a| (0..a).all(|b| shades[a] != shades[b])), "{c} in {mode:?}: {shades:?}");
                    assert_eq!(p.red, stock.red);
                }
            }
        }
    }

    #[test]
    fn a_ground_set_by_hand_is_exact_and_everything_else_moves() {
        let grid = (0..216u8).map(|i| [i / 36 * 51, i / 6 % 6 * 51, i % 6 * 51]);
        let own = Some(hex("#12B5CE"));
        for [r, g, b] in grid.chain((0..=255).map(|v| [v; 3])) {
            let c = Rgba::from_rgba8(r, g, b, 255);
            for (mode, day, night) in [(Mode::Day, Some(c), None), (Mode::Night, None, Some(c))] {
                for (text, accent) in [(None, None), (own, own)] {
                    let p = Palette::of(&Colors { mode, ground: Some(Ground::Each { day, night }), text, accent, ..Colors::default() });
                    assert_eq!(p.ground, c, "{mode:?}");
                    let grounds = [p.ground, p.plate, p.plate_hi];
                    let most = Rgba::farthest(&grounds).worst_on(&grounds);
                    assert!(p.ink.worst_on(&grounds) >= most.min(7.0), "{c} in {mode:?}");
                    assert!(p.ink_2.worst_on(&grounds) >= most.min(4.6), "{c} in {mode:?}");
                    assert!(p.accent.worst_on(&grounds) >= most.min(4.6), "{c} in {mode:?}");
                    assert!(most >= 3.5, "{c} in {mode:?}: {most}");
                    let shades = [p.ground, p.plate, p.plate_hi, p.slit];
                    assert!((0..4).all(|a| (0..a).all(|b| shades[a] != shades[b])), "{c} in {mode:?}: {shades:?}");
                    let most = Rgba::farthest(&[p.well]).contrast(p.well);
                    assert!(p.on_well.contrast(p.well) >= most.min(7.0) && p.on_well_2.contrast(p.well) >= most.min(4.6), "{c} in {mode:?}");
                    assert_eq!(p.well, night.unwrap_or(NIGHT.ground));
                }
            }
        }
        // The other mode is the design's.
        let p = Palette::of(&Colors { ground: Some(Ground::Each { day: None, night: own }), ..Colors::default() });
        assert_eq!((p.ground, p.plate, p.ink), (DAY.ground, DAY.plate, DAY.ink));
    }

    #[test]
    fn any_custom_color_passes_on_every_ground() {
        for mode in [Mode::Day, Mode::Night] {
            for i in 0..216u8 {
                let c = Rgba::from_rgba8(i / 36 * 51, i / 6 % 6 * 51, i % 6 * 51, 255);
                let p = Palette::of(&Colors { mode, text: Some(c), accent: Some(c), ..Colors::default() });
                for ground in [p.ground, p.plate, p.plate_hi] {
                    assert!(p.ink.contrast(ground) >= 7.0, "{c} in {mode:?}");
                    assert!(p.ink_2.contrast(ground) >= 4.6, "{c} in {mode:?}");
                    assert!(p.accent.contrast(ground) >= 4.6, "{c} in {mode:?}");
                }
            }
        }
    }
}
