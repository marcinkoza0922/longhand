//! `themes`: theme files the writer imports (Helix, kitty, Ghostty,
//! Longhand).

use std::path::Path;

use longhand_theme::{Theme, derive, import, semantic};

use crate::input::{Input, SEPARATOR};

/// Input: a theme file and, separated, the Helix theme it may inherit from.
pub fn run(data: &[u8]) {
    let Some(text) = Input::new(data).text() else { return };
    let (text, parent) = text.split_once(SEPARATOR).unwrap_or((text, ""));
    let Ok((theme, _)) = import::convert(Path::new("some_theme.toml"), text, &|_| Some(parent.to_owned())) else {
        return;
    };
    let written = theme.to_toml();
    let again = Theme::parse(&written);
    assert!(again.is_ok(), "an imported theme reads back: {again:?}\n{written}");
    theme.problems();
    derive::gpui_color_map(&theme);
    semantic::palette(&theme);
    longhand_theme::normalize_name(&theme.name);
    assert!(!longhand_theme::slug(&theme.name).is_empty());
}
