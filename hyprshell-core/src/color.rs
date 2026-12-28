//! RGBA color with parsing for the two formats we meet: TOML hex strings and
//! Hyprland's `AARRGGBB` hex from `getoption`.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Straight (non-premultiplied) RGBA, each channel in `0.0..=1.0`.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ColorError {
    #[error("expected #RRGGBB or #RRGGBBAA, got {0:?}")]
    BadHex(String),
    #[error("Hyprland gradient string is empty")]
    EmptyGradient,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::new(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            f32::from(a) / 255.0,
        )
    }

    /// Parse `#RRGGBB`, `#RRGGBBAA`, `RRGGBB` or `RRGGBBAA` (case-insensitive).
    pub fn parse_hex(s: &str) -> Result<Self, ColorError> {
        let hex = s.trim().trim_start_matches('#');
        let bad = || ColorError::BadHex(s.to_string());
        if !hex.is_ascii() {
            return Err(bad());
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| bad());
        match hex.len() {
            6 => Ok(Self::from_rgba8(byte(0)?, byte(2)?, byte(4)?, 255)),
            8 => Ok(Self::from_rgba8(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => Err(bad()),
        }
    }

    /// Parse the first color of a Hyprland gradient as printed by
    /// `hyprctl -j getoption general:col.active_border`, e.g. `"77919191 0deg"`
    /// or `"ff33ccff ff00ff99 45deg"`. Each color is `AARRGGBB` hex.
    pub fn parse_hyprland_gradient(s: &str) -> Result<Self, ColorError> {
        let first = s
            .split_whitespace()
            .find(|tok| !tok.ends_with("deg"))
            .ok_or(ColorError::EmptyGradient)?;
        let first = first.trim_start_matches("0x");
        let bad = || ColorError::BadHex(s.to_string());
        // Hyprland prints `{:x}` without zero padding, so an alpha below 0x10
        // yields fewer than eight digits.
        if first.is_empty() || first.len() > 8 {
            return Err(bad());
        }
        let argb = u32::from_str_radix(first, 16).map_err(|_| bad())?;
        Ok(Self::from_rgba8(
            ((argb >> 16) & 0xff) as u8,
            ((argb >> 8) & 0xff) as u8,
            (argb & 0xff) as u8,
            ((argb >> 24) & 0xff) as u8,
        ))
    }

    /// Premultiplied `[r, g, b, a]`, what a blending shader wants.
    pub fn premultiplied(self) -> [f32; 4] {
        [self.r * self.a, self.g * self.a, self.b * self.a, self.a]
    }

    /// The three channels as whole bytes over 255, the color a `#RRGGBB` names.
    fn channels(self) -> [f64; 3] {
        [self.r, self.g, self.b].map(|v| (f64::from(v.clamp(0.0, 1.0)) * 255.0).round() / 255.0)
    }

    fn from_channels(c: [f64; 3]) -> Self {
        let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self::from_rgba8(r, g, b, 255)
    }

    /// `#6F1FD0`: how the color menu shows and writes a color. No alpha.
    pub fn hex(self) -> String {
        self.to_string()[..7].to_ascii_uppercase()
    }

    pub fn hsl(self) -> Hsl {
        let [r, g, b] = self.channels();
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (d, l) = (max - min, (max + min) / 2.0);
        if d == 0.0 {
            return Hsl { h: 0.0, s: 0.0, l };
        }
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        Hsl { h: h * 60.0, s: d / (1.0 - (2.0 * l - 1.0).abs()), l }
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f64 {
        let [r, g, b] = self.channels().map(|v| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// WCAG contrast, 1 to 21.
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// `t` of the way from this color to `other`.
    pub fn mix(self, other: Self, t: f64) -> Self {
        let (a, b) = (self.channels(), other.channels());
        Self::from_channels(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t))
    }

    /// This color, moved in lightness and never in hue until it has `ratio` on
    /// every ground: lighter on dark grounds, darker on light ones.
    pub fn readable(self, grounds: &[Self], ratio: f64) -> Self {
        let step = if grounds.iter().any(|g| g.luminance() < 0.2) { 0.01 } else { -0.01 };
        let (mut hsl, mut out) = (self.hsl(), self);
        for _ in 0..100 {
            if grounds.iter().all(|g| out.contrast(*g) >= ratio) {
                break;
            }
            hsl.l = (hsl.l + step).clamp(0.0, 1.0);
            out = hsl.rgba();
        }
        out
    }

    /// Letters on a fill of this color: white where white reads, else ink.
    pub fn letters(self) -> Self {
        let white = Self::new(1.0, 1.0, 1.0, 1.0);
        if white.contrast(self) >= 4.5 { white } else { crate::theme::DAY.ink }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// Hue in degrees, strength (saturation) and lightness in `0.0..=1.0`.
/// `f64` and whole bytes at the ends, so the results are the prototype's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hsl {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}

impl Hsl {
    pub fn rgba(self) -> Rgba {
        let h = self.h.rem_euclid(360.0);
        let a = self.s * self.l.min(1.0 - self.l);
        Rgba::from_channels([0.0, 8.0, 4.0].map(|n| {
            let k = (n + h / 30.0) % 12.0;
            self.l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
        }))
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        write!(f, "#{:02x}{:02x}{:02x}{:02x}", c(self.r), c(self.g), c(self.b), c(self.a))
    }
}

impl Serialize for Rgba {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgba::parse_hex(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_toml_hex() {
        assert_eq!(Rgba::parse_hex("#ff0000"), Ok(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(Rgba::parse_hex("00FF0080").unwrap().g, 1.0);
        assert!((Rgba::parse_hex("#00ff0080").unwrap().a - 128.0 / 255.0).abs() < 1e-6);
        assert!(Rgba::parse_hex("#fff").is_err());
        assert!(Rgba::parse_hex("zzzzzz").is_err());
        assert!(Rgba::parse_hex("#ff00é0").is_err(), "multi-byte input must not panic");
        assert!(Rgba::parse_hex("#ffffffé").is_err());
    }

    #[test]
    fn parses_hyprland_gradient_first_color_as_aarrggbb() {
        // rgba(91919177) in hyprland.conf prints as "77919191 0deg".
        let c = Rgba::parse_hyprland_gradient("77919191 0deg").unwrap();
        assert_eq!(c, Rgba::from_rgba8(0x91, 0x91, 0x91, 0x77));
        let c = Rgba::parse_hyprland_gradient("ff33ccff ff00ff99 45deg").unwrap();
        assert_eq!(c, Rgba::from_rgba8(0x33, 0xcc, 0xff, 0xff));
        // Alpha 0x0a prints unpadded as seven digits.
        let c = Rgba::parse_hyprland_gradient("a112233 90deg").unwrap();
        assert_eq!(c, Rgba::from_rgba8(0x11, 0x22, 0x33, 0x0a));
        assert!(Rgba::parse_hyprland_gradient("0deg").is_err());
        assert!(Rgba::parse_hyprland_gradient("123456789 0deg").is_err());
        assert!(Rgba::parse_hyprland_gradient("").is_err());
    }

    #[test]
    fn display_roundtrips() {
        let c = Rgba::from_rgba8(0x0d, 0xb7, 0xd4, 0x55);
        assert_eq!(c.to_string(), "#0db7d455");
        assert_eq!(Rgba::parse_hex(&c.to_string()).unwrap(), c);
    }

    fn hex(s: &str) -> Rgba {
        Rgba::parse_hex(s).unwrap()
    }

    // Every expected value below was printed by the prototype's own functions
    // (`1-theme-swirl-motion.js`, color math) under node.

    #[test]
    fn hsl_matches_the_prototype_and_comes_back() {
        for (c, h, s, l) in [
            ("#6F1FD0", 267.118_644, 0.740_586, 0.468_627),
            ("#12B5CE", 187.978_723, 0.839_286, 0.439_216),
            ("#FFD91F", 49.821_429, 1.0, 0.560_784),
            ("#808080", 0.0, 0.0, 0.501_961),
        ] {
            let got = hex(c).hsl();
            assert!((got.h - h).abs() < 1e-5 && (got.s - s).abs() < 1e-5 && (got.l - l).abs() < 1e-5, "{c}: {got:?}");
            assert_eq!(got.rgba().hex(), c);
        }
        assert_eq!(Hsl { h: -30.0, s: 0.8, l: 0.4 }.rgba().hex(), "#B81466");
        assert_eq!(Hsl { h: 200.0, s: 0.5, l: 0.7 }.rgba().hex(), "#8CBFD9");
    }

    #[test]
    fn contrast_matches_the_prototype() {
        assert!((hex("#6F1FD0").contrast(hex("#ECE8CB")) - 6.098_940_1).abs() < 1e-6);
        assert!((hex("#000000").contrast(hex("#FFFFFF")) - 21.0).abs() < 1e-6);
    }

    #[test]
    fn letters_on_a_fill_are_white_or_ink() {
        for (fill, letters) in
            [("#6F1FD0", "#FFFFFF"), ("#D3203A", "#FFFFFF"), ("#12B5CE", "#15101A"), ("#FFD91F", "#15101A"), ("#808080", "#15101A")]
        {
            assert_eq!(hex(fill).letters().hex(), letters, "on {fill}");
        }
    }

    #[test]
    fn readable_moves_lightness_until_every_ground_passes() {
        let day = ["#ECE8CB", "#DFDEC0", "#F9F6E2"].map(hex);
        let night = ["#251D31", "#17121F", "#33293F"].map(hex);
        for (c, grounds, ratio, out) in [
            ("#15101A", day, 7.0, "#15101A"),
            ("#12B5CE", day, 7.0, "#074A54"),
            ("#FFD91F", day, 4.6, "#715D00"),
            ("#D3203A", night, 7.0, "#F1A5B0"),
            ("#15101A", night, 7.0, "#C2B4D1"),
            ("#12B5CE", night, 4.6, "#12B5CE"),
        ] {
            assert_eq!(hex(c).readable(&grounds, ratio).hex(), out, "{c} at {ratio}");
        }
    }
}
