//! Personal display preferences and recent choices for draft formatting.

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

    fn add_recent(&mut self, key: &str, value: &str) {
        let recent = if key == "font" {
            &mut self.fonts
        } else {
            &mut self.colors
        };
        recent.retain(|other| !other.eq_ignore_ascii_case(value));
        recent.insert(0, value.into());
        recent.truncate(if key == "font" { 5 } else { 8 });
    }

    pub fn remember_highlight(value: &str, cx: &mut App) {
        let mut screen = Self::current(cx);
        screen.add_recent("highlight", value);
        cx.set_global(screen);
    }

    pub fn remember(p: &Properties, cx: &mut App) {
        let mut screen = Self::current(cx);
        for key in ["font", "color", "highlight"] {
            let Some(v) = p.get(key).filter(|v| *v != "auto") else {
                continue;
            };
            if key == "font" || crate::color_picker::parse_hex(v).is_some() {
                screen.add_recent(key, v);
            }
        }
        cx.set_global(screen);
    }
}

pub const GOLD: &str = "#FFDF75";
