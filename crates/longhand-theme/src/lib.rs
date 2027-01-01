//! Longhand's color themes (`docs/design/ui/themes.md`).
//!
//! - [`Theme`]: the Longhand theme format, a TOML file of base tokens with
//!   optional overrides of GPUI Kit's theme keys and of the semantic palette.
//! - [`mod@derive`] computes the full GPUI Kit color set from a theme.
//! - [`semantic`]: the colorblind-safe palette for threads
//!   and knowledge states, adjusted to each theme.
//! - [`helix`], [`terminal`]: converters from Helix themes and from kitty and
//!   Ghostty terminal palettes; [`import`] picks one for a file.
//! - [`license`], [`bundle`]: which upstream themes may be bundled, and the
//!   bundled set, built by the app's `build.rs` from the snapshots in
//!   `upstream/`.
//!
//! No GUI dependencies: the app's build script uses this crate too.

// Tests may slice strings, cast with `as` and match with `_`: a panic or a
// wrong value there is a failed test. Non-test code is still checked, in the
// build without `cfg(test)`. (clippy.toml exempts tests from the rest.)
#![cfg_attr(
    test,
    allow(
        clippy::string_slice,
        clippy::as_conversions,
        clippy::wildcard_enum_match_arm,
        reason = "a panic or a wrong value in a test is a failed test"
    )
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod bundle;
pub mod color;
pub mod derive;
pub mod helix;
pub mod import;
pub mod license;
pub mod semantic;
pub mod terminal;

pub use color::Color;

/// Longhand's own light theme, the default for a light system appearance.
pub const LONGHAND_LIGHT: &str = include_str!("../themes/longhand-light.toml");
/// Longhand's own dark theme.
pub const LONGHAND_DARK: &str = include_str!("../themes/longhand-dark.toml");
pub const LONGHAND_LIGHT_NAME: &str = "Longhand Light";
pub const LONGHAND_DARK_NAME: &str = "Longhand Dark";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    pub fn is_dark(self) -> bool {
        self == Mode::Dark
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Light => "Light",
            Mode::Dark => "Dark",
        }
    }
}

/// Where a theme comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Collection {
    Longhand,
    Helix,
    Kitty,
    Ghostty,
    Zenbones,
    Oxocarbon,
}

impl Collection {
    /// As in a theme's `source`, `helix:gruvbox`.
    pub fn key(self) -> &'static str {
        match self {
            Collection::Longhand => "longhand",
            Collection::Helix => "helix",
            Collection::Kitty => "kitty",
            Collection::Ghostty => "ghostty",
            Collection::Zenbones => "zenbones",
            Collection::Oxocarbon => "oxocarbon",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Collection::Longhand => "Longhand",
            Collection::Helix => "Helix",
            Collection::Kitty => "kitty",
            Collection::Ghostty => "Ghostty",
            Collection::Zenbones => "Zenbones",
            Collection::Oxocarbon => "Oxocarbon",
        }
    }
}

/// A Longhand theme, as in its TOML file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub name: String,
    /// Inferred from the background when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// An SPDX license identifier or expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// `collection:name` for a converted theme (`helix:gruvbox`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Where the theme comes from: a repository or a web page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    pub colors: Colors,
    /// GPUI Kit theme keys, as in its JSON themes (`"tab_bar.background"`),
    /// over the colors computed by [`mod@derive`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<String, Color>,
    /// `thread-1` … `thread-8`, `manuscript` and `codex`, used as given; derived when absent.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub semantic: BTreeMap<String, Color>,
    /// Optional, in permanent document slot order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<DocumentPalette>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentPalette {
    pub text: [Color; 8],
    pub background: [Color; 8],
}

/// The base tokens. Only the background and foreground are required; the
/// rest are derived from them and the ANSI colors when absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colors {
    pub background: Color,
    pub foreground: Color,
    /// Secondary text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Color>,
    /// The side panels' background, and the bars'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Color>,
    /// The sheet the writer writes on, and views that fill their pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<Color>,
    /// Around the sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desk: Option<Color>,
    /// The sheet's sides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_border: Option<Color>,
    /// Primary buttons, the focus ring, the current item, links.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Color>,
    /// Selected text's background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_bar: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub danger: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub red: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub green: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yellow: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blue: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magenta: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cyan: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bright_red: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bright_green: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bright_yellow: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bright_blue: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bright_magenta: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bright_cyan: Option<Color>,
}

impl Colors {
    pub fn new(background: Color, foreground: Color) -> Self {
        Self {
            background,
            foreground,
            muted: None,
            border: None,
            panel: None,
            page: None,
            desk: None,
            page_border: None,
            accent: None,
            selection: None,
            cursor: None,
            status_bar: None,
            info: None,
            success: None,
            warning: None,
            danger: None,
            red: None,
            green: None,
            yellow: None,
            blue: None,
            magenta: None,
            cyan: None,
            bright_red: None,
            bright_green: None,
            bright_yellow: None,
            bright_blue: None,
            bright_magenta: None,
            bright_cyan: None,
        }
    }
}

impl Theme {
    /// Read a theme file's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("a theme always serializes")
    }

    /// Light or dark: as set, or from the background.
    pub fn mode(&self) -> Mode {
        self.mode.unwrap_or(if self.colors.background.is_dark() { Mode::Dark } else { Mode::Light })
    }

    /// Things in the file that are ignored: unknown override keys, unknown
    /// semantic slots.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for key in self.overrides.keys() {
            if !derive::GPUI_KEYS.contains(&key.as_str()) {
                problems.push(format!("[overrides] “{key}” is not a GPUI Kit theme color; ignored"));
            }
        }
        for key in self.semantic.keys() {
            if semantic::slot_index(key).is_none()
                && !semantic::SECTION_SLOTS.contains(&key.as_str())
                && key.as_str() != semantic::BOOK_SLOT
            {
                problems.push(format!(
                    "[semantic] “{key}” is not one of thread-1 … thread-8, manuscript, codex or book; ignored"
                ));
            }
        }
        problems
    }

    /// The collection in [`Self::source`], if any.
    pub fn collection(&self) -> Option<Collection> {
        let key = self.source.as_deref()?.split_once(':')?.0;
        [Collection::Longhand, Collection::Helix, Collection::Kitty, Collection::Ghostty, Collection::Zenbones, Collection::Oxocarbon]
            .into_iter()
            .find(|c| c.key() == key)
    }
}

/// A bundled theme, as embedded in the app by its build script. The theme
/// itself is kept as its TOML text and parsed when it's used.
#[derive(Debug, Clone, Copy)]
pub struct Bundled {
    pub name: &'static str,
    pub mode: Mode,
    pub collection: Collection,
    pub author: Option<&'static str>,
    pub license: &'static str,
    pub upstream: Option<&'static str>,
    pub toml: &'static str,
}

impl Bundled {
    #[expect(clippy::panic, reason = "bundled themes ship in the binary; a bad one is a programming bug, not a user error")]
    pub fn theme(&self) -> Theme {
        Theme::parse(self.toml).unwrap_or_else(|e| panic!("bundled theme {}: {e}", self.name))
    }
}

/// The name themes are matched on: lowercased, letters and digits only,
/// without a trailing "theme". `Gruvbox Dark`, `gruvbox_dark` and
/// `GruvboxDark Theme` are the same theme.
pub fn normalize_name(name: &str) -> String {
    let mut key: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if key.len() > "theme".len() && key.ends_with("theme") {
        key.truncate(key.len() - "theme".len());
    }
    key
}

/// A file name for a theme: `Gruvbox Dark` → `gruvbox-dark`.
pub fn slug(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-').to_owned();
    if slug.is_empty() { "theme".to_owned() } else { slug }
}

/// A display name from a file name: `gruvbox_dark_hard` → `Gruvbox Dark
/// Hard`, `AtomOneLight` → `Atom One Light` (as kitty names its themes).
pub fn name_from_file_stem(stem: &str) -> String {
    let mut spaced = String::new();
    let mut previous: Option<char> = None;
    for c in stem.chars() {
        let c = if c == '_' || c == '-' { ' ' } else { c };
        if c.is_uppercase() && previous.is_some_and(|p| p.is_lowercase()) {
            spaced.push(' ');
        }
        spaced.push(c);
        previous = Some(c);
    }
    spaced
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map(|first| first.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longhand_themes_parse() {
        for (text, name, mode) in
            [(LONGHAND_LIGHT, LONGHAND_LIGHT_NAME, Mode::Light), (LONGHAND_DARK, LONGHAND_DARK_NAME, Mode::Dark)]
        {
            let theme = Theme::parse(text).unwrap();
            assert_eq!(theme.name, name);
            assert_eq!(theme.mode(), mode);
            assert_eq!(theme.problems(), Vec::<String>::new());
            assert_eq!(theme.collection(), Some(Collection::Longhand));
            let c = &theme.colors;
            assert!(c.foreground.contrast(c.background) >= 7., "{name}: body text is AAA");
            assert!(c.muted.unwrap().contrast(c.background) >= 4.5, "{name}: muted text is AA");
        }
    }

    #[test]
    fn a_minimal_theme_is_two_colors() {
        let theme =
            Theme::parse("name = \"Ink\"\n[colors]\nbackground = \"#101010\"\nforeground = \"#e0e0e0\"\n").unwrap();
        assert_eq!(theme.mode(), Mode::Dark, "inferred");
        assert_eq!(Theme::parse(&theme.to_toml()).unwrap(), theme);
    }

    #[test]
    fn unknown_keys_are_errors_or_problems() {
        let err =
            Theme::parse("name = \"X\"\n[colors]\nbackground = \"#fff\"\nforeground = \"#000\"\nbackgrnd = \"#fff\"\n");
        assert!(err.unwrap_err().contains("backgrnd"));
        let theme = Theme::parse(
            "name = \"X\"\n[colors]\nbackground = \"#fff\"\nforeground = \"#000\"\n\
             [overrides]\n\"tab_bar.background\" = \"#eee\"\n\"tab_bar.bg\" = \"#eee\"\n[semantic]\nthread-9 = \"#123456\"\n",
        )
        .unwrap();
        let problems = theme.problems();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("tab_bar.bg"));
        assert!(problems[1].contains("thread-9"));
    }

    #[test]
    fn names() {
        assert_eq!(normalize_name("Gruvbox Dark"), "gruvboxdark");
        assert_eq!(normalize_name("gruvbox_dark"), "gruvboxdark");
        assert_eq!(normalize_name("Night Owl Theme"), "nightowl");
        assert_eq!(normalize_name("Theme"), "theme");
        assert_eq!(normalize_name("🇺🇸 U.S. Air Force"), "usairforce");
        assert_eq!(slug("Gruvbox Dark (Hard)"), "gruvbox-dark-hard");
        assert_eq!(slug("!!!"), "theme");
        assert_eq!(name_from_file_stem("gruvbox_dark_hard"), "Gruvbox Dark Hard");
        assert_eq!(name_from_file_stem("AtomOneLight"), "Atom One Light");
        assert_eq!(name_from_file_stem("1984_dark"), "1984 Dark");
        assert_eq!(name_from_file_stem("CLRS"), "CLRS");
        assert_eq!(name_from_file_stem("ayu_light"), "Ayu Light");
        assert_eq!(name_from_file_stem("rose-pine"), "Rose Pine");
        assert_eq!(name_from_file_stem("penumbra+"), "Penumbra+");
    }
}
