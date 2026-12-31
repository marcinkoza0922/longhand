//! HSV coordinates and tentative choices, independent of the editor.
use super::parse_hex;
use gpui_kit::*;
use longhand_theme::Color;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Automatic,
    Mixed,
    Inherit,
    Rgb(Color),
    Slot(longhand_core::color_palette::Slot),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Axis {
    Square,
    Hue,
}

#[derive(Default)]
pub struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

impl Hsv {
    pub fn load(&mut self, c: Color) {
        let max = c.r.max(c.g).max(c.b);
        let delta = max - c.r.min(c.g).min(c.b);
        self.value = max;
        if max > 0. {
            self.saturation = delta / max;
        }
        if delta > 0. {
            let sector = if c.r >= c.g && c.r >= c.b {
                (c.g - c.b) / delta
            } else if c.g >= c.b {
                2. + (c.b - c.r) / delta
            } else {
                4. + (c.r - c.g) / delta
            };
            self.hue = sector.rem_euclid(6.) * 60.;
        }
    }
    pub fn color(&self) -> Color {
        let channel = |offset: f32| {
            let k = (offset + self.hue / 60.) % 6.;
            self.value * (1. - self.saturation * k.min(4. - k).clamp(0., 1.))
        };
        Color {
            r: channel(5.),
            g: channel(3.),
            b: channel(1.),
            a: 1.,
        }
    }
    pub fn pointer(&mut self, axis: Axis, b: Bounds<Pixels>, p: Point<Pixels>) -> bool {
        if b.size.width <= px(0.) || b.size.height <= px(0.) {
            return false;
        }
        let y = (f32::from(p.y - b.origin.y) / f32::from(b.size.height)).clamp(0., 1.);
        match axis {
            Axis::Hue => self.hue = y * 360.,
            Axis::Square => {
                self.saturation = (f32::from(p.x - b.origin.x) / f32::from(b.size.width)).clamp(0., 1.);
                self.value = 1. - y;
            }
        }
        true
    }
    pub fn step(&mut self, axis: Axis, key: &str, shift: bool) -> bool {
        let n = if shift { 10. } else { 1. };
        let (x, y) = match key {
            "up" => (0., -n),
            "down" => (0., n),
            "left" => (-n, 0.),
            "right" => (n, 0.),
            _ => return false,
        };
        match axis {
            Axis::Hue if y != 0. => self.hue = (self.hue + y).clamp(0., 360.),
            Axis::Hue => return false,
            Axis::Square => {
                self.saturation = (self.saturation + x / 100.).clamp(0., 1.);
                self.value = (self.value - y / 100.).clamp(0., 1.);
            }
        }
        true
    }
}

pub struct State {
    pub original: Choice,
    pub current: Color,
    pub candidate: Choice,
    pub last: Color,
    pub raw: String,
    pub touched: bool,
    pub error: bool,
    pub hsv: Hsv,
}
impl State {
    pub fn new(original: Choice, seed: Color) -> Self {
        let mut hsv = Hsv::default();
        hsv.load(seed);
        Self {
            original,
            current: seed,
            candidate: original,
            last: seed,
            raw: seed.to_hex().to_uppercase(),
            touched: false,
            error: false,
            hsv,
        }
    }
    pub fn input(&mut self, raw: String) {
        self.raw = raw;
        self.touched = true;
        if let Some(c) = parse_hex(&self.raw).and_then(|_| Color::parse_hex(self.raw.trim().trim_start_matches('#'))) {
            self.hsv.load(c);
            self.last = c;
            self.candidate = Choice::Rgb(c);
            self.error = false;
        }
    }
    pub fn choose(&mut self, choice: Choice, seed: Color) {
        self.hsv.load(seed);
        self.update(choice, seed);
    }
    pub fn update(&mut self, choice: Choice, color: Color) {
        self.last = color;
        self.candidate = choice;
        self.raw = color.to_hex().to_uppercase();
        self.error = false;
        self.touched = true;
    }
    pub fn submit(&mut self) -> Option<Choice> {
        self.error = parse_hex(&self.raw).is_none();
        (!self.error).then_some(self.candidate)
    }
}

#[cfg(test)]
mod tests {
    use super::{Axis, Bounds, Choice, Color, Hsv, State, point, px, size};
    #[test]
    fn round_trips_and_keeps_hidden_coordinates() {
        let mut hsv = Hsv::default();
        for hex in longhand_core::color_palette::SWATCHES
            .iter()
            .map(|(_, hex)| *hex)
            .chain(["#ff0000", "#00ff00", "#0000ff", "#808080", "#FFFFFF", "#000000"])
        {
            hsv.load(Color::parse(hex).unwrap());
            assert_eq!(hsv.color().to_hex(), hex.to_lowercase());
        }
        hsv.load(Color::parse("#0000FF").unwrap());
        hsv.load(Color::WHITE);
        assert_eq!(hsv.hue, 240.);
        hsv.load(Color::parse("#008080").unwrap());
        hsv.load(Color::BLACK);
        assert_eq!(hsv.saturation, 1.);
        assert_eq!(hsv.hue, 180.);
    }
    #[test]
    fn drag_and_keyboard() {
        let mut hsv = Hsv::default();
        let b = Bounds::new(point(px(10.), px(20.)), size(px(200.), px(100.)));
        let at = |x, y| point(px(x), px(y));
        assert!(!hsv.pointer(Axis::Square, Bounds::default(), at(0., 0.)));
        for (x, y, hex) in [
            (10., 20., "#ffffff"),
            (210., 20., "#ff0000"),
            (10., 120., "#000000"),
            (210., 120., "#000000"),
            (300., -5., "#ff0000"),
        ] {
            hsv.pointer(Axis::Square, b, at(x, y));
            assert_eq!(hsv.color().to_hex(), hex);
        }
        hsv.pointer(Axis::Hue, b, at(40., 150.));
        assert_eq!(hsv.hue, 360.);
        assert_eq!(hsv.color().to_hex(), "#ff0000");
        hsv.step(Axis::Hue, "up", true);
        hsv.step(Axis::Square, "left", false);
        hsv.step(Axis::Square, "down", true);
        assert_eq!((hsv.hue, hsv.saturation, hsv.value), (350., 0.99, 0.9));
    }
    #[test]
    fn incomplete_hex_cannot_commit_the_previous_color() {
        for choice in [Choice::Mixed, Choice::Inherit, Choice::Automatic] {
            let mut state = State::new(choice, Color::WHITE);
            assert_eq!(state.submit(), Some(choice));
            assert!(!state.touched);
            state.input("#2449".into());
            assert_eq!(state.last, Color::WHITE);
            assert_eq!(state.submit(), None);
            assert!(state.error);
            state.input("#244989".into());
            assert!(!state.error);
            assert_eq!(state.submit(), Some(Choice::Rgb(Color::parse("#244989").unwrap())));
        }
    }
}
