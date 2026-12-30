//! User configuration: `~/.config/longhand/config.toml`
//! (`docs/design/project-layout.md`, `docs/design/ui/README.md`).
//!
//! A missing file means the defaults;
//! a broken one is reported and the defaults are used, because a typo in the
//! config must never stop the writer from opening their novel.

mod template;

pub use template::ensure_default;

use std::path::{Path, PathBuf};

use gpui_kit::Global;
use longhand_core::export::{Contact, ManuscriptFont, PageSize};
use serde::{Deserialize, Serialize};


#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub keymap: KeymapConfig,
    pub theme: ThemeConfig,
    pub prose: ProseConfig,
    pub editor: EditorConfig,
    pub focus: FocusConfig,
    pub export: ExportConfig,
    /// What to do with images added to `research/`
    /// (`docs/design/version-control/milestone-9.md#adding-images`).
    pub images: longhand_core::research::ImageSettings,
    pub files: FilePreferences,
    pub startup: StartupConfig,
    pub agents: crate::launcher::Preferences,
}

impl Global for Config {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportPreference {
    #[default]
    Copy,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilePreferences {
    pub preferred: ImportPreference,
    pub ask_on_large_drops: bool,
}

impl Default for FilePreferences {
    fn default() -> Self {
        Self { preferred: ImportPreference::Copy, ask_on_large_drops: true }
    }
}

/// `[startup]`: what opens with a project (`docs/design/ui/README.md#startup`).
/// A project's `longhand.toml` can override it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartupConfig {
    /// What opens inside a project when it opens.
    pub open: longhand_core::manifest::StartupOpen,
    /// What Longhand does when it starts without a project to open.
    pub launch: Launch,
    /// Parent folder for new projects and the Open project picker.
    #[serde(deserialize_with = "project_directory")]
    pub projects_dir: Option<PathBuf>,
}

fn project_directory<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<PathBuf>, D::Error> {
    Ok(Option::<PathBuf>::deserialize(deserializer)?.filter(|path| !path.as_os_str().is_empty()))
}

impl StartupConfig {
    pub fn projects_dir(&self) -> PathBuf {
        self.projects_dir.clone().unwrap_or_else(Self::default_projects_dir)
    }

    pub fn default_projects_dir() -> PathBuf {
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join("Documents").join("Longhand Projects"))
            .unwrap_or_else(|| PathBuf::from("Longhand Projects"))
    }
}

/// `[startup] launch`: what Longhand shows when started without a project.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Launch {
    /// The welcome screen, with the recent projects.
    #[default]
    Welcome,
    /// The project open last.
    LastProject,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeymapConfig {
    pub preset: Preset,
    /// The key that `leader` stands for in keymap files. Used by the Helix
    /// and Vim presets for pickers (`leader f` opens the manuscript picker).
    pub leader: String,
}

impl Default for KeymapConfig {
    fn default() -> Self {
        Self { preset: Preset::Standard, leader: "space".into() }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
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
/// the system's appearance (`docs/design/ui/themes.md`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeConfig {
    pub name: Option<String>,
    /// Default: Longhand Light.
    pub light: Option<String>,
    /// Default: Longhand Dark.
    pub dark: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PageAppearance {
    #[default]
    Theme,
    White,
    Sepia,
    Dark,
}

/// `[prose]`: typography of the prose editor, separate from the theme.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProseConfig {
    pub page: PageAppearance,
    /// A font family or `system-serif`. Defaults to the bundled book face.
    pub font: Option<String>,
    /// In px.
    pub size: f32,
    /// A multiple of the size.
    pub line_height: f32,
    /// Characters per line. Without a setting the page can widen in fullscreen.
    pub measure: Option<f32>,
    /// Rows between paragraphs
    /// (`docs/design/editor/README.md#gutter-overview-ruler-and-spacing`).
    pub paragraph_spacing: f32,
}

impl Default for ProseConfig {
    fn default() -> Self {
        Self { page: PageAppearance::Theme, font: None, size: 17., line_height: 1.6, measure: None, paragraph_spacing: 0.5 }
    }
}

/// `[editor]`: writing aids (`docs/design/editor/writing-aids.md`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct EditorConfig {
    /// Show the live word count beside the title in prose panes.
    pub pane_word_count: bool,
    /// Keep the cursor's row in the middle of the editor.
    pub typewriter: bool,
    /// Curly quotes, dashes and ellipses as you type.
    pub autocorrect: bool,
    /// How the text caret blinks.
    pub caret_blink: CaretBlink,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self { pane_word_count: true, typewriter: false, autocorrect: true, caret_blink: CaretBlink::Blink }
    }
}

/// `[editor] caret_blink`: caret animation style.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CaretBlink {
    #[default]
    Blink,
    Slow,
    Steady,
}

/// `[focus]`: focus mode.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct FocusConfig {
    /// Make the window fullscreen in focus mode.
    pub fullscreen: bool,
    /// Start focus mode with the marks in the prose hidden.
    pub clean_page: bool,
    /// What stays undimmed around the cursor.
    pub dim: FocusDim,
    /// Characters per line in focus mode. Without a setting it follows the window.
    pub measure: Option<f32>,
    /// Show a faint corner word count in focus mode that fades while typing.
    pub word_count: bool,
}

impl Default for FocusConfig {
    fn default() -> Self {
        Self { fullscreen: true, clean_page: true, dim: FocusDim::Paragraph, measure: None, word_count: true }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusDim {
    #[default]
    Paragraph,
    Sentence,
    None,
}

/// `[export]`: the writer's own details for a standard manuscript's cover,
/// and its page and font (`docs/design/import-export/export.md`). Personal,
/// so they are here and not in the project.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExportConfig {
    /// The writer's legal name, top left of a manuscript's cover.
    pub legal_name: String,
    /// Under it, one line each: address, email, phone.
    pub contact: Vec<String>,
    /// `None`: from the locale (`LC_PAPER`), Letter where unknown.
    pub page: Option<PageConfig>,
    pub font: FontConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PageConfig {
    Letter,
    A4,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FontConfig {
    #[default]
    Times,
    Courier,
}

impl ExportConfig {
    pub fn contact(&self) -> Contact {
        Contact { legal_name: self.legal_name.trim().to_owned(), lines: self.contact.clone() }
    }

    /// The page size: the configured one, else the locale's.
    pub fn page(&self) -> PageSize {
        match self.page {
            Some(PageConfig::Letter) => PageSize::Letter,
            Some(PageConfig::A4) => PageSize::A4,
            None => locale_page(),
        }
    }

    pub fn font(&self) -> ManuscriptFont {
        match self.font {
            FontConfig::Times => ManuscriptFont::Times,
            FontConfig::Courier => ManuscriptFont::Courier,
        }
    }
}

/// The paper size of the writer's locale: `LC_ALL`, else `LC_PAPER`, else
/// `LANG`.
fn locale_page() -> PageSize {
    let locale = ["LC_ALL", "LC_PAPER", "LANG"].iter().find_map(|var| std::env::var(var).ok().filter(|v| !v.is_empty()));
    locale.map_or(PageSize::Letter, |l| page_for_locale(&l))
}

/// Letter in the Americas where it is the custom, A4 elsewhere; Letter
/// when the locale names no country (`C`, `POSIX`).
pub fn page_for_locale(locale: &str) -> PageSize {
    const LETTER: &[&str] = &["US", "CA", "MX", "PH", "CL", "CO", "VE", "CR", "GT", "PA", "PR", "SV", "NI", "DO", "BZ"];
    // language_TERRITORY.codeset@modifier
    let name = locale.split(['.', '@']).next().unwrap_or("");
    match name.split_once('_') {
        Some((_, territory)) if LETTER.contains(&territory) => PageSize::Letter,
        Some((_, territory)) if territory.len() == 2 => PageSize::A4,
        _ => PageSize::Letter,
    }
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
pub fn load(dir: Option<&Path>) -> (Config, Option<String>) {
    let Some(path) = dir.map(|d| d.join("config.toml")) else { return (Config::default(), None) };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Config::default(), None),
        Err(e) => return (Config::default(), Some(format!("{}: {e}", path.display()))),
    };
    // Retire the old editor preference in memory only, keeping the file and
    // strict unknown-key validation for every other setting.
    let text = longhand_core::manifest::set_key(&text, "editor.view", None).unwrap_or(text);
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
    save_settings(dir, section, vec![(key, value)])
}

/// Set several keys of `[section]` in `config.toml` at once, keeping the
/// rest of the file as it is.
pub fn save_settings(dir: &Path, section: &str, values: Vec<(&str, toml_edit::Item)>) -> Result<(), String> {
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
    for (key, value) in values {
        if value.is_none() {
            table.remove(key);
        } else {
            table.insert(key, value);
        }
    }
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
    fn retired_editor_view_keeps_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let text = "[editor]\nview = 'source'\ntypewriter = true\n";
        std::fs::write(&path, text).unwrap();
        let (config, problem) = load(Some(dir.path()));
        assert_eq!(problem, None);
        assert!(config.editor.typewriter);
        assert_eq!(std::fs::read_to_string(path).unwrap(), text);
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
    fn reads_the_export_section() {
        let dir = tempfile::tempdir().unwrap();
        let text = "[export]\nlegal_name = \"Margaret Hale\"\ncontact = [\"1 Quay St\", \"mh@example.com\"]\n\
                    page = \"a4\"\nfont = \"courier\"\n";
        std::fs::write(dir.path().join("config.toml"), text).unwrap();
        let (config, problem) = load(Some(dir.path()));
        assert_eq!(problem, None);
        let contact = config.export.contact();
        assert_eq!(contact.legal_name, "Margaret Hale");
        assert_eq!(contact.lines, ["1 Quay St", "mh@example.com"]);
        assert_eq!(config.export.page(), PageSize::A4);
        assert_eq!(config.export.font(), ManuscriptFont::Courier);
    }

    #[test]
    fn the_page_size_follows_the_locale() {
        assert_eq!(page_for_locale("en_US.UTF-8"), PageSize::Letter);
        assert_eq!(page_for_locale("fr_CA.UTF-8"), PageSize::Letter);
        assert_eq!(page_for_locale("en_GB.UTF-8"), PageSize::A4);
        assert_eq!(page_for_locale("de_DE@euro"), PageSize::A4);
        assert_eq!(page_for_locale("C.UTF-8"), PageSize::Letter);
        assert_eq!(page_for_locale("POSIX"), PageSize::Letter);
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
