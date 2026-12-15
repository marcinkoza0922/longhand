//! Colors and the math themes need: parsing, mixing, WCAG contrast, and
//! shifting lightness in OKLCH.
//!
//! Colors are sRGB with straight alpha, components in 0–1. Mixing happens in
//! OKLab, so a mix that is 50% of the way looks halfway.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

/// The relative luminance at which a color contrasts equally with black and
/// white: backgrounds darker than this are dark.
const MID_LUMINANCE: f32 = 0.179;

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const TRANSPARENT: Color = Color { r: 0., g: 0., b: 0., a: 0. };

    #[expect(clippy::as_conversions, reason = "u8 to f32 is exact, and `f32::from` can't be called in a const fn")]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: 1. }
    }

    /// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_hex(text.trim().strip_prefix('#')?)
    }

    /// Hex digits without the `#`, as Ghostty also accepts them.
    pub fn parse_hex(hex: &str) -> Option<Self> {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let digit = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok().map(|d| d * 17);
        let pair = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        let (r, g, b, a) = match hex.len() {
            3 => (digit(0)?, digit(1)?, digit(2)?, 255),
            4 => (digit(0)?, digit(1)?, digit(2)?, digit(3)?),
            6 => (pair(0)?, pair(2)?, pair(4)?, 255),
            8 => (pair(0)?, pair(2)?, pair(4)?, pair(6)?),
            _ => return None,
        };
        Some(Self::rgb(r, g, b).with_alpha(f32::from(a) / 255.))
    }

    /// `#rrggbb`, or `#rrggbbaa` when not opaque.
    pub fn to_hex(self) -> String {
        let (r, g, b, a) = (byte(self.r), byte(self.g), byte(self.b), byte(self.a));
        if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// This color painted over `background`, which is taken as opaque.
    pub fn over(self, background: Color) -> Self {
        let mix = |c: f32, b: f32| c * self.a + b * (1. - self.a);
        Self { r: mix(self.r, background.r), g: mix(self.g, background.g), b: mix(self.b, background.b), a: 1. }
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f32 {
        let [r, g, b] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// WCAG contrast ratio, 1–21. Alpha is ignored.
    pub fn contrast(self, other: Color) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Whether this is a dark background: one that light text reads better on.
    pub fn is_dark(self) -> bool {
        self.luminance() < MID_LUMINANCE
    }

    /// `t` of the way from this color to `other`, in OKLab.
    pub fn mix(self, other: Color, t: f32) -> Self {
        let (a, b) = (self.to_oklab(), other.to_oklab());
        let ([al, aa, ab], [bl, ba, bb]) = (a, b);
        let lab = [(al, bl), (aa, ba), (ab, bb)].map(|(from, to)| from + (to - from) * t);
        Self::from_oklab(lab).with_alpha(self.a + (other.a - self.a) * t)
    }

    /// OKLab: lightness 0–1 and the a and b axes.
    pub fn to_oklab(self) -> [f32; 3] {
        let [r, g, b] = self.linear();
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        [
            0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        ]
    }

    /// From OKLab, clamped into sRGB.
    pub fn from_oklab(lab: [f32; 3]) -> Self {
        let [r, g, b] = oklab_to_linear(lab);
        Self::from_linear([r, g, b])
    }

    /// OKLCH: lightness 0–1, chroma, hue in degrees.
    pub fn to_oklch(self) -> [f32; 3] {
        let [l, a, b] = self.to_oklab();
        [l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.)]
    }

    /// From OKLCH, reducing chroma (keeping lightness and hue) until the
    /// color is in sRGB.
    pub fn from_oklch([l, c, h]: [f32; 3]) -> Self {
        let lab = |c: f32| [l, c * h.to_radians().cos(), c * h.to_radians().sin()];
        let in_gamut = |c: f32| oklab_to_linear(lab(c)).iter().all(|v| (-1e-4..=1. + 1e-4).contains(v));
        if in_gamut(c) {
            return Self::from_oklab(lab(c));
        }
        let (mut lo, mut hi) = (0., c);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.;
            if in_gamut(mid) { lo = mid } else { hi = mid }
        }
        Self::from_oklab(lab(lo))
    }

    /// OKLCH chroma: 0 for grays.
    pub fn chroma(self) -> f32 {
        self.to_oklch()[1]
    }

    /// OKLCH lightness, 0–1.
    pub fn lightness(self) -> f32 {
        self.to_oklab()[0]
    }

    /// This color with its OKLCH lightness moved by `by`, hue kept.
    pub fn shift_lightness(self, by: f32) -> Self {
        let [l, c, h] = self.to_oklch();
        Self::from_oklch([(l + by).clamp(0., 1.), c, h]).with_alpha(self.a)
    }

    /// Distance in OKLab, about 0.02 for a just noticeable difference.
    pub fn distance(self, other: Color) -> f32 {
        let (a, b) = (self.to_oklab(), other.to_oklab());
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    /// This color, with its OKLCH lightness shifted away from `background`
    /// as little as needed for a contrast of at least `min`. Hue is kept, and
    /// chroma as far as sRGB allows.
    pub fn ensure_contrast(self, background: Color, min: f32) -> Self {
        let color = self.over(background);
        if color.contrast(background) >= min {
            return self;
        }
        let [l, c, h] = color.to_oklch();
        let at = |l: f32| Self::from_oklch([l, c, h]);
        let lighter = background.is_dark();
        let (mut near, mut far) = (l, if lighter { 1. } else { 0. });
        if at(far).contrast(background) < min {
            return at(far);
        }
        for _ in 0..24 {
            let mid = (near + far) / 2.;
            if at(mid).contrast(background) >= min { far = mid } else { near = mid }
        }
        at(far)
    }

    /// Of `candidates`, the one that contrasts most with this color: the
    /// text color for a button of this color.
    pub fn best_text(self, candidates: &[Color]) -> Color {
        let Some((&first, rest)) = candidates.split_first() else {
            return if self.is_dark() { Color::WHITE } else { Color::BLACK };
        };
        let mut best = first;
        for &c in rest {
            if c.contrast(self) > best.contrast(self) {
                best = c;
            }
        }
        best
    }

    fn linear(self) -> [f32; 3] {
        [self.r, self.g, self.b].map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) })
    }

    fn from_linear(rgb: [f32; 3]) -> Self {
        let [r, g, b] = rgb.map(|c| {
            let c = c.clamp(0., 1.);
            if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1. / 2.4) - 0.055 }
        });
        Self { r, g, b, a: 1. }
    }
}

/// A channel (0–1, clamped) as a byte, rounded to nearest.
#[expect(clippy::as_conversions, reason = "the value is rounded and within 0–255; there's no `From` for floats")]
fn byte(c: f32) -> u8 {
    (c.clamp(0., 1.) * 255.).round() as u8
}

fn oklab_to_linear([l, a, b]: [f32; 3]) -> [f32; 3] {
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
        -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
    ]
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Color::parse(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("“{text}” is not a color; expected #rrggbb or #rrggbbaa")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Color {
        Color::parse(s).unwrap()
    }

    #[test]
    fn parses_and_prints_hex() {
        assert_eq!(hex("#282a36").to_hex(), "#282a36");
        assert_eq!(hex("#fff").to_hex(), "#ffffff");
        assert_eq!(hex("#00000080").to_hex(), "#00000080");
        assert_eq!(hex("#f008").to_hex(), "#ff000088");
        assert_eq!(Color::parse_hex("282A36").unwrap().to_hex(), "#282a36");
        assert_eq!(Color::parse("282a36"), None, "the # is required");
        assert_eq!(Color::parse("#12345"), None);
        assert_eq!(Color::parse("#ggg"), None);
    }

    #[test]
    fn contrast_matches_wcag() {
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.).abs() < 0.01);
        assert!((hex("#777777").contrast(Color::WHITE) - 4.48).abs() < 0.01);
        assert_eq!(hex("#123456").contrast(hex("#123456")), 1.);
    }

    #[test]
    fn oklab_round_trips() {
        for c in ["#282a36", "#ff5555", "#50fa7b", "#ffffff", "#000000", "#0072b2", "#e69f00"] {
            let color = hex(c);
            assert_eq!(Color::from_oklab(color.to_oklab()).to_hex(), c);
            assert_eq!(Color::from_oklch(color.to_oklch()).to_hex(), c);
        }
        let [l, _, _] = Color::WHITE.to_oklab();
        assert!((l - 1.).abs() < 1e-3);
    }

    #[test]
    fn mixing_goes_between() {
        let (black, white) = (Color::BLACK, Color::WHITE);
        assert_eq!(black.mix(white, 0.).to_hex(), "#000000");
        assert_eq!(black.mix(white, 1.).to_hex(), "#ffffff");
        let mid = black.mix(white, 0.5);
        assert!((mid.to_oklab()[0] - 0.5).abs() < 1e-3, "half way in perceived lightness");
        assert_eq!(black.with_alpha(0.).mix(white, 0.5).a, 0.5);
    }

    #[test]
    fn ensuring_contrast_shifts_lightness_only_as_needed() {
        let dark = hex("#303030");
        let light = hex("#fafafa");
        let blue = hex("#0072b2");
        // Already enough on light: unchanged.
        assert_eq!(blue.ensure_contrast(light, 3.), blue);
        // Too dark on dark: lightened to just 3:1, same hue.
        let lifted = blue.ensure_contrast(dark, 3.);
        assert!(lifted.contrast(dark) >= 3. && lifted.contrast(dark) < 3.1, "{lifted:?}");
        assert!(lifted.to_oklch()[0] > blue.to_oklch()[0]);
        assert!((lifted.to_oklch()[2] - blue.to_oklch()[2]).abs() < 2., "hue kept");
        // Yellow on white: darkened.
        let yellow = hex("#f0e442").ensure_contrast(light, 3.);
        assert!(yellow.contrast(light) >= 3., "{yellow:?}");
        assert!(yellow.to_oklch()[0] < hex("#f0e442").to_oklch()[0]);
    }

    #[test]
    fn out_of_gamut_chroma_is_reduced() {
        let c = Color::from_oklch([0.95, 0.3, 30.]);
        assert!([c.r, c.g, c.b].iter().all(|v| (0. ..=1.).contains(v)));
        assert!((c.to_oklch()[0] - 0.95).abs() < 0.01, "lightness kept");
    }

    #[test]
    fn dark_and_light() {
        assert!(hex("#282a36").is_dark());
        assert!(!hex("#fdf6e3").is_dark());
        assert_eq!(hex("#282a36").best_text(&[Color::BLACK, Color::WHITE]), Color::WHITE);
    }

    #[test]
    fn serde_uses_hex() {
        #[derive(Serialize, Deserialize)]
        struct T {
            c: Color,
        }
        let t: T = toml::from_str("c = \"#AbCdEf\"").unwrap();
        assert_eq!(toml::to_string(&t).unwrap(), "c = \"#abcdef\"\n");
        let err = toml::from_str::<T>("c = \"blue\"").err().unwrap().to_string();
        assert!(err.contains("not a color"), "{err}");
    }
}
