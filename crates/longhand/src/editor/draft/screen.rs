//! Personal display preferences and recent choices shared by both color palettes.

use gpui_kit::{App, Global};
use longhand_core::draft::Properties;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Screen {
    pub theme: bool,
    pub fonts: Vec<String>,
    pub colors: Vec<String>,
}
impl Global for Screen {}

impl Screen {
    pub fn current(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    pub fn remember_color(hex: String, cx: &mut App) {
        let mut screen = Self::current(cx);
        screen.add_recent("color", &hex);
        cx.set_global(screen);
    }

    fn add_recent(&mut self, key: &str, value: &str) {
        let recent = if key == "font" {
            &mut self.fonts
        } else {
            &mut self.colors
        };
        recent.retain(|other| !other.eq_ignore_ascii_case(value));
        recent.insert(0, value.into());
        recent.truncate(5);
    }

    pub fn remember(p: &Properties, cx: &mut App) {
        let mut screen = Self::current(cx);
        for key in ["font", "color", "highlight"] {
            let Some(v) = p.get(key).filter(|v| *v != "auto") else {
                continue;
            };
            screen.add_recent(key, v);
        }
        cx.set_global(screen);
    }
}

pub const SWATCHES: &[(&str, &str)] = &[
    ("Ink", "#244989"),
    ("Wine", "#933354"),
    ("Violet", "#7846A8"),
    ("Forest", "#17775C"),
    ("Gold", "#FFDF75"),
    ("Mint", "#86D9B2"),
    ("Sky", "#93CEFF"),
    ("Rose", "#FFA6BD"),
];

/// Both toolbar palettes offer the same named swatches and recent colors.
pub fn palette_colors(cx: &App) -> Vec<(String, String)> {
    let mut colors = SWATCHES
        .iter()
        .map(|&(name, hex)| (name.to_owned(), hex.to_owned()))
        .collect::<Vec<_>>();
    for hex in Screen::current(cx).colors {
        if !colors.iter().any(|(_, v)| v.eq_ignore_ascii_case(&hex)) {
            colors.push((hex.clone(), hex));
        }
    }
    colors
}
