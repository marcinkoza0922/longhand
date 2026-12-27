//! Scroll distances in document coordinates. Only fully visible text rows
//! contribute to the overlap, even when a picture spans several screens.

use gpui_kit::*;
use longhand_core::num::LossyFrom as _;
use std::ops::Range;

#[derive(Clone, Copy)]
pub(crate) enum Scroll {
    Top,
    Up,
    Down,
    Bottom,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Screen {
    pub top: f64,
    pub height: f64,
    pub end: f64,
    pub line: f64,
}

impl Screen {
    pub fn available(self, action: Scroll) -> bool {
        self.height > 0. && match action {
            Scroll::Top | Scroll::Up => self.top > 0.5,
            Scroll::Bottom | Scroll::Down => self.top + 0.5 < self.end,
        }
    }

    pub fn destination(self, action: Scroll, rows: impl Iterator<Item = Range<f64>>) -> f64 {
        let down = matches!(action, Scroll::Down);
        match action {
            Scroll::Top => return 0.,
            Scroll::Bottom => return self.end,
            Scroll::Down | Scroll::Up => {}
        }
        let bottom = self.top + self.height;
        let mut overlap = 0.;
        let mut visible = rows.filter(|row| row.start >= self.top - 0.01 && row.end <= bottom + 0.01).peekable();
        let has_rows = visible.peek().is_some();
        for row in visible.take(2) {
            let distance = if down { bottom - row.start } else { row.end - self.top };
            if distance >= self.height - 0.5 {
                break;
            }
            overlap = distance;
        }
        if !has_rows && self.line > 0. {
            overlap = (2. * self.line).min(self.height / 2.);
        }
        let step = self.height - overlap;
        let target = if down { self.top + step } else { self.top - step };
        target.clamp(0., self.end)
    }
}

pub(crate) fn pixels(value: Pixels) -> f64 {
    f64::from(f32::from(value))
}

pub(crate) fn offset(value: f64) -> Pixels {
    px(f32::lossy_from(value))
}

pub(crate) fn line_height(cx: &App) -> f64 {
    let (size, factor) = crate::editor::prose_size(cx);
    pixels(size * factor)
}

#[cfg(test)]
mod tests {
    use super::{Screen, Scroll};

    #[test]
    fn paging_is_reversible_and_reaches_both_edges() {
        let mut screen = Screen { top: 0., height: 300., end: 610., line: 10. };
        let rows = || (0..100).map(|i| f64::from(i * 10)..f64::from(i * 10 + 10));
        for expected in [280., 560., 610.] {
            screen.top = screen.destination(Scroll::Down, rows().rev());
            assert_eq!(screen.top, expected);
        }
        assert!(!screen.available(Scroll::Down));
        screen.top = 280.;
        assert_eq!(screen.destination(Scroll::Up, rows()), 0.);
        assert!(!Screen::default().available(Scroll::Down));
    }

    #[test]
    fn mixed_heights_and_tiny_views_advance() {
        let mut screen = Screen { top: 0., height: 100., end: 500., line: 10. };
        assert_eq!(screen.destination(Scroll::Down, [80. ..99., 51. ..78.].into_iter()), 51.);
        assert_eq!(screen.destination(Scroll::Down, [0. ..300.].into_iter()), 80.);
        screen.height = 10.;
        assert_eq!(screen.destination(Scroll::Down, [0. ..10.].into_iter()), 10.);
        assert_eq!(screen.destination(Scroll::Down, [5. ..10., 0. ..5.].into_iter()), 5.);
        screen.top = 10.;
        assert_eq!(screen.destination(Scroll::Up, [10. ..20.].into_iter()), 0.);
        screen.top = 0.;
        screen.height = 6.;
        assert_eq!(screen.destination(Scroll::Down, std::iter::empty()), 3.);
    }
}
