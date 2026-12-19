//! Remembered window geometry (`~/.local/state/longhand/window.toml`): size,
//! position and maximized state across runs. Fullscreen (used by focus mode)
//! is never persisted so the next launch opens in a normal window.

use std::path::{Path, PathBuf};

use gpui_kit::*;
use serde::{Deserialize, Serialize};

const DEFAULT_WIDTH: f32 = 1280.;
const DEFAULT_HEIGHT: f32 = 820.;
const MIN_WIDTH: f32 = 640.;
const MIN_HEIGHT: f32 = 400.;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

impl WindowState {
    /// Capture the window's bounds unless it is currently fullscreen.
    pub fn from_window(window: &Window) -> Option<Self> {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (bounds, false),
            WindowBounds::Maximized(bounds) => (bounds, true),
            WindowBounds::Fullscreen(_) => return None,
        };
        let width = f32::from(bounds.size.width);
        let height = f32::from(bounds.size.height);
        if !width.is_finite() || !height.is_finite() || width < MIN_WIDTH || height < MIN_HEIGHT {
            return None;
        }
        let x = f32::from(bounds.origin.x);
        let y = f32::from(bounds.origin.y);
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        Some(Self { x, y, width, height, maximized })
    }

    /// Resolve these saved bounds against the currently connected displays so
    /// unplugging a monitor never leaves Longhand off-screen.
    pub fn to_window_bounds(self, cx: &App) -> WindowBounds {
        let width = self.width.max(MIN_WIDTH);
        let height = self.height.max(MIN_HEIGHT);
        let bounds = Bounds::new(point(px(self.x), px(self.y)), size(px(width), px(height)));
        let displays = cx.displays();
        let visible = displays.is_empty() || displays.iter().any(|display| intersects(bounds, display.bounds()));
        if !visible {
            let centered = WindowBounds::centered(None, size(px(width), px(height)), cx);
            return if self.maximized {
                WindowBounds::Maximized(centered.get_bounds())
            } else {
                centered
            };
        }
        if self.maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }
    }
}

fn intersects(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    // Require at least 80 px of overlap in both axes so the titlebar stays reachable.
    let margin = px(80.);
    a.right() - margin > b.left()
        && a.left() + margin < b.right()
        && a.bottom() - margin > b.top()
        && a.top() + margin < b.bottom()
}

pub fn default_path() -> Option<PathBuf> {
    crate::ui_state::state_dir().map(|dir| dir.join("window.toml"))
}

pub fn load_from(path: &Path) -> Option<WindowState> {
    let text = std::fs::read_to_string(path).ok()?;
    toml::from_str(&text).ok()
}

pub fn save_to(path: &Path, state: WindowState) {
    let Ok(text) = toml::to_string(&state) else { return };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    let tmp = path.with_extension("toml.tmp");
    if std::fs::write(&tmp, &text).is_ok() {
        std::fs::rename(&tmp, path).ok();
    }
}

/// Saved window bounds if available and visible, otherwise centered 1280×820.
pub fn initial_bounds(cx: &App) -> WindowBounds {
    default_path()
        .and_then(|path| load_from(&path))
        .map(|state| state.to_window_bounds(cx))
        .unwrap_or_else(|| WindowBounds::centered(None, size(px(DEFAULT_WIDTH), px(DEFAULT_HEIGHT)), cx))
}

/// Persist the window's current bounds to the default state file.
pub fn save_window(window: &Window) {
    let Some(path) = default_path() else { return };
    let Some(state) = WindowState::from_window(window) else { return };
    save_to(&path, state);
}

#[cfg(test)]
mod tests {
    use super::{Bounds, WindowState, intersects, load_from, point, px, save_to, size};

    #[test]
    fn round_trips_window_state() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("window.toml");
        let saved = WindowState { x: 120., y: 80., width: 1440., height: 900., maximized: true };
        save_to(&path, saved);
        assert_eq!(load_from(&path), Some(saved));
    }

    #[test]
    fn off_screen_check_requires_reachable_overlap() {
        let display = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
        let on_screen = Bounds::new(point(px(100.), px(100.)), size(px(1200.), px(800.)));
        let off_screen = Bounds::new(point(px(2500.), px(100.)), size(px(1200.), px(800.)));
        assert!(intersects(on_screen, display));
        assert!(!intersects(off_screen, display));
    }
}
