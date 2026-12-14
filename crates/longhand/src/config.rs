//! User configuration: `~/.config/longhand/config.toml` (`docs/design.md` §2, §8).
//!
//! A missing file means the defaults;
//! a broken one is reported and the defaults are used, because a typo in the
//! config must never stop the writer from opening their novel.

use std::path::{Path, PathBuf};

use gpui_kit::Global;
use serde::Deserialize;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub keymap: KeymapConfig,
    pub theme: ThemeConfig,
    pub prose: ProseConfig,
    pub editor: EditorConfig,
    pub focus: FocusConfig,
}

impl Global for Config {}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeymapConfig {
    pub preset: Preset,
    /// The key that `leader` stands for in keymap files. Used by the Helix
    /// and Vim presets for pickers (`leader f` opens the scene picker).
    pub leader: String,
}

impl Default for KeymapConfig {
    fn default() -> Self {
        Self { preset: Preset::Standard, leader: "space".into() }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Standard,
    Helix,
    Vim,
}

impl Preset {
    /// The name in `config.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Helix => "helix",
            Self::Vim => "vim",
        }
    }
}

/// `[theme]`: `name` picks one theme; otherwise `light` and `dark` follow
/// the system's appearance (`docs/design.md` §8, Themes).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeConfig {
    pub name: Option<String>,
    /// Default: Longhand Light.
    pub light: Option<String>,
    /// Default: Longhand Dark.
    pub dark: Option<String>,
}

/// `[prose]`: typography of the prose editor, separate from the theme.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProseConfig {
    /// A font family; `None` is the platform's serif.
    pub font: Option<String>,
    /// In px.
    pub size: f32,
    /// A multiple of the size.
    pub line_height: f32,
    /// Characters per line, of the prose font.
    pub measure: f32,
    /// Rows between paragraphs in live preview and rendered (`docs/design.md` §5).
    pub paragraph_spacing: f32,
}

impl Default for ProseConfig {
    fn default() -> Self {
        Self { font: None, size: 17., line_height: 1.6, measure: 70., paragraph_spacing: 0.5 }
    }
}

/// `[editor]`: writing aids (`docs/design.md` §5, Writing aids).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EditorConfig {
    /// Keep the cursor's row in the middle of the editor.
    pub typewriter: bool,
    /// Curly quotes, dashes and ellipses as you type.
    pub autocorrect: bool,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self { typewriter: false, autocorrect: true }
    }
}

/// `[focus]`: focus mode.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FocusConfig {
    /// Make the window fullscreen in focus mode.
    pub fullscreen: bool,
    /// What stays undimmed around the cursor.
    pub dim: FocusDim,
}

impl Default for FocusConfig {
    fn default() -> Self {
        Self { fullscreen: true, dim: FocusDim::Paragraph }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusDim {
    #[default]
    Paragraph,
    Sentence,
    None,
}

/// Where the configuration lives; `None` in tests, so nothing is written.
pub struct ConfigDir(pub Option<PathBuf>);

impl Global for ConfigDir {}

/// `~/.config/longhand`, honouring `XDG_CONFIG_HOME`.
pub fn config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("longhand"))
}

/// Read `config.toml` from `dir`. Returns the defaults and a message if the
/// file exists but can't be used.
pub fn load(dir: Option<&std::path::Path>) -> (Config, Option<String>) {
    let Some(path) = dir.map(|d| d.join("config.toml")) else { return (Config::default(), None) };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Config::default(), None),
        Err(e) => return (Config::default(), Some(format!("{}: {e}", path.display()))),
    };
    match toml::from_str(&text) {
        Ok(config) => (config, None),
        Err(e) => (Config::default(), Some(format!("{}: {e}", path.display()))),
    }
}

/// Set the keymap preset in `config.toml`, keeping the rest of the file
/// (comments and all) as it is.
pub fn save_preset(dir: &Path, preset: Preset) -> Result<(), String> {
    save_setting(dir, "keymap", "preset", toml_edit::value(preset.key()))
}

/// Set `[section] key = value` in `config.toml`, keeping the rest of the
/// file (comments and all) as it is.
pub fn save_setting(dir: &Path, section: &str, key: &str, value: toml_edit::Item) -> Result<(), String> {
    let path = dir.join("config.toml");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
    let table = doc.entry(section).or_insert(toml_edit::table());
    let Some(table) = table.as_table_like_mut() else {
        return Err(format!("{}: `{section}` isn't a table", path.display()));
    };
    table.insert(key, value);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(&path, doc.to_string()).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_means_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(Some(dir.path())), (Config::default(), None));
    }

    #[test]
    fn reads_the_keymap_preset() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.toml"), "[keymap]\npreset = \"helix\"\n").unwrap();
        let (config, problem) = load(Some(dir.path()));
        assert_eq!(problem, None);
        assert_eq!(config.keymap.preset, Preset::Helix);
        assert_eq!(config.keymap.leader, "space");
    }

    #[test]
    fn saving_the_preset_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        save_preset(dir.path(), Preset::Vim).unwrap();
        assert_eq!(load(Some(dir.path())).0.keymap.preset, Preset::Vim);

        let text = "# My settings\n[keymap]\nleader = \",\" # comma\npreset = \"vim\"\n";
        std::fs::write(dir.path().join("config.toml"), text).unwrap();
        save_preset(dir.path(), Preset::Helix).unwrap();
        let saved = std::fs::read_to_string(dir.path().join("config.toml")).unwrap();
        assert_eq!(saved, text.replace("\"vim\"", "\"helix\""));
    }

    #[test]
    fn a_broken_file_is_reported_and_ignored() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.toml"), "[keymap]\npreset = \"emacs\"\n").unwrap();
        let (config, problem) = load(Some(dir.path()));
        assert_eq!(config, Config::default());
        assert!(problem.unwrap().contains("emacs"));
    }
}
