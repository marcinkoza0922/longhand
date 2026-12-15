//! Zoom: how large prose is drawn, over its size in `[prose]`
//! (`docs/design/ui/page-and-panels.md#zoom`). It is about this screen, not
//! the writing: nothing in `config.toml`, the project or an export changes.
//! The workspace's commands change it (`workspace/zoom.rs`); the editor's
//! `prose_size` applies it.

use gpui_kit::{App, Global};

/// The zoom levels, in percent.
const STEPS: &[u16] = &[50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];

/// The prose's size on screen, in percent of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zoom(u16);

impl Global for Zoom {}

impl Default for Zoom {
    fn default() -> Self {
        Self(100)
    }
}

impl Zoom {
    /// A zoom kept in UI state, within the levels there are.
    pub fn from_percent(percent: u16) -> Self {
        let (min, max) = (STEPS.first().copied().unwrap_or(100), STEPS.last().copied().unwrap_or(100));
        Self(percent.clamp(min, max))
    }

    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    pub fn percent(self) -> u16 {
        self.0
    }

    /// What to multiply a size by.
    pub fn factor(self) -> f32 {
        f32::from(self.0) / 100.
    }

    /// The next level up, or this one at the top.
    pub fn larger(self) -> Self {
        Self(STEPS.iter().copied().find(|step| *step > self.0).unwrap_or(self.0))
    }

    /// The next level down, or this one at the bottom.
    pub fn smaller(self) -> Self {
        Self(STEPS.iter().rev().copied().find(|step| *step < self.0).unwrap_or(self.0))
    }
}

#[cfg(test)]
mod tests {
    use super::Zoom;

    #[test]
    fn steps_up_and_down_and_stops_at_the_ends() {
        let zoom = Zoom::default();
        assert_eq!(zoom.larger().percent(), 110);
        assert_eq!(zoom.larger().smaller(), zoom);
        assert_eq!((0..50).fold(zoom, |z, _| z.larger()).percent(), 300);
        assert_eq!((0..50).fold(zoom, |z, _| z.smaller()).percent(), 50);
    }

    #[test]
    fn a_zoom_from_elsewhere_is_kept_within_the_levels() {
        assert_eq!(Zoom::from_percent(120).percent(), 120);
        assert_eq!(Zoom::from_percent(120).larger().percent(), 125, "then goes on to a level");
        assert_eq!(Zoom::from_percent(0).percent(), 50);
        assert_eq!(Zoom::from_percent(9000).percent(), 300);
    }
}
