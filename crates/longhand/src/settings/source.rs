//! Where a settings view reads and writes its settings: [`SettingsSource`],
//! and [`ConfigSource`] for the writer's `config.toml`. (The novel's
//! `longhand.toml` is the workspace's: `workspace::novel_settings`.)
//!
//! A write applies the change at once (the `Config` global, then the theme
//! and keymap if they changed) and writes the one key into the file with
//! `toml_edit`, keeping the rest of it. While the file doesn't parse,
//! nothing is written, so a write can't destroy what the writer typed.

use std::path::PathBuf;

use gpui_kit::{App, Global, SharedString, Window};
#[cfg(test)]
use longhand_core::structure::schema::LevelChange;
use longhand_theme::{LONGHAND_DARK_NAME, LONGHAND_LIGHT_NAME};

use super::file;
use super::registry::Scope;
use crate::config::{Config, ConfigDir};

/// A settings file, for a settings view.
pub trait SettingsSource {
    fn templates(&self) -> Option<gpui_kit::AnyElement> { None }
    fn fields(&self) -> Option<gpui_kit::AnyElement> { None }
    fn world(&self) -> Option<gpui_kit::AnyElement> { None }

    fn project_root(&self, _: &App) -> Option<PathBuf> {
        None
    }

    fn scope(&self) -> Scope;

    /// Every value the file has now, defaults filled in where its types have
    /// them, as a TOML table; a key left out has no value.
    fn table(&self, cx: &App) -> toml::Table;

    /// What's wrong with the file. While there is a problem the view is
    /// read-only.
    fn problem(&self, cx: &App) -> Option<SharedString>;

    /// Set `key` to `value`, or remove it from the file (`None`): apply it
    /// and write it.
    fn write(&self, key: &str, value: Option<toml::Value>, cx: &mut App) -> Result<(), String>;

    /// Show what `value` would look like for `key` without keeping it (as a
    /// picker's selection moves); `None` puts things back as they are.
    fn preview(&self, key: &str, value: Option<Option<toml::Value>>, cx: &mut App) {
        let _ = (key, value, cx);
    }

    /// Whether "Start over" can set a broken file aside.
    fn can_start_over(&self) -> bool {
        false
    }

    /// Set the broken file aside and start from the defaults. Returns what
    /// to tell the writer.
    fn start_over(&self, cx: &mut App) -> Result<String, String> {
        let _ = cx;
        Err("this file can't be started over".into())
    }

    /// Under a broken file's problem: what the writer can do about it.
    fn problem_help(&self) -> &'static str {
        "Longhand uses what it had before. Fix the file in a text editor, or start over."
    }

    /// A button under a broken file's problem that gets a working file back
    /// another way than Start over (from History): its label.
    fn restore_label(&self) -> Option<&'static str> {
        None
    }

    /// What that button does.
    fn restore(&self, window: &mut Window, cx: &mut App) {
        let _ = (window, cx);
    }

    /// Where the other scope overrides `key`, what it uses instead ("This
    /// novel uses Progress"), for the row to say.
    fn overridden(&self, key: &str, cx: &App) -> Option<SharedString> {
        let _ = (key, cx);
        None
    }

    /// Where no value for `key` means the writer's own setting, what that
    /// is ("Resume"), to say beside "My default".
    fn inherited(&self, key: &str, cx: &App) -> Option<String> {
        let _ = (key, cx);
        None
    }

    /// Change the manuscript's levels, and its sections with them, for a
    /// `Control::Levels` setting. What does something to the sections is
    /// asked about first, so it may not have happened yet on `Ok`.
    #[cfg(test)]
    fn change_levels(&self, change: LevelChange, window: &mut Window, cx: &mut App) -> Result<(), String> {
        let _ = (change, window, cx);
        Err("These settings have no levels.".into())
    }

    /// The values a `Control::Options` setting can take, with their labels.
    fn options(&self, key: &str, _: &App) -> Vec<(SharedString, toml::Value)> {
        if key == "agents.default" {
            return crate::launcher::TARGETS.iter()
                .filter(|target| target.launchable())
                .map(|target| (target.label.into(), target.id.into())).collect();
        }
        Vec::new()
    }
}

/// What's wrong with `config.toml`, if it doesn't parse.
#[derive(Default)]
pub struct ConfigProblem(pub Option<String>);

impl Global for ConfigProblem {}

/// The config before a preview began, to put back.
struct PreviewBase(Option<Config>);

impl Global for PreviewBase {}

/// The writer's own settings: the `Config` global and `config.toml`.
pub struct ConfigSource;

impl SettingsSource for ConfigSource {
    fn scope(&self) -> Scope {
        Scope::Config
    }

    fn table(&self, cx: &App) -> toml::Table {
        cx.try_global::<Config>().map(to_table).unwrap_or_default()
    }

    fn problem(&self, cx: &App) -> Option<SharedString> {
        cx.try_global::<ConfigProblem>().and_then(|p| p.0.clone()).map(Into::into)
    }

    fn write(&self, key: &str, value: Option<toml::Value>, cx: &mut App) -> Result<(), String> {
        if let Some(problem) = self.problem(cx) {
            return Err(format!("config.toml can't be changed until it's fixed: {problem}"));
        }
        let current = cx.try_global::<Config>().cloned().unwrap_or_default();
        let new = with_value(&current, key, value.clone())?;
        if let Some(path) = config_file(cx) {
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(format!("{}: {e}", path.display())),
            };
            let text = file::set_key(&text, key, value.as_ref()).map_err(|e| format!("{}: {e}", path.display()))?;
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        apply_config(new, cx);
        super::watch::ensure_watching(cx);
        Ok(())
    }

    fn preview(&self, key: &str, value: Option<Option<toml::Value>>, cx: &mut App) {
        let Some(value) = value else {
            if let Some(base) = cx.try_global::<PreviewBase>().and_then(|b| b.0.clone()) {
                cx.set_global(PreviewBase(None));
                apply_config(base, cx);
            }
            crate::theme::apply_configured(cx.window_appearance(), cx);
            return;
        };
        if key.starts_with("theme.") {
            preview_theme(key, value.as_ref().and_then(toml::Value::as_str), cx);
            return;
        }
        let base = match cx.try_global::<PreviewBase>().and_then(|b| b.0.clone()) {
            Some(base) => base,
            None => cx.try_global::<Config>().cloned().unwrap_or_default(),
        };
        if let Ok(previewed) = with_value(&base, key, value) {
            cx.set_global(PreviewBase(Some(base)));
            apply_config(previewed, cx);
        }
    }

    fn can_start_over(&self) -> bool {
        true
    }

    fn start_over(&self, cx: &mut App) -> Result<String, String> {
        let message = match config_file(cx) {
            Some(path) if path.exists() => {
                let aside = set_aside_name(&path);
                std::fs::rename(&path, &aside).map_err(|e| format!("{}: {e}", path.display()))?;
                let name = aside.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                format!("Your config.toml is now {name}; Longhand starts from the defaults.")
            }
            Some(_) | None => "Longhand starts from the defaults.".to_owned(),
        };
        super::set_problem(None, cx);
        apply_config(Config::default(), cx);
        Ok(message)
    }
}

/// `config.toml`'s path; `None` without a configuration directory (tests).
fn config_file(cx: &App) -> Option<PathBuf> {
    cx.try_global::<ConfigDir>().and_then(|d| d.0.clone()).map(|d| d.join("config.toml"))
}

/// `config.toml.broken`, or `config.toml.broken-2` and on if that is taken.
fn set_aside_name(path: &std::path::Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let candidate = |n: u32| match n {
        1 => path.with_file_name(format!("{name}.broken")),
        n => path.with_file_name(format!("{name}.broken-{n}")),
    };
    (1..).map(candidate).find(|p| !p.exists()).unwrap_or_else(|| candidate(1))
}

/// A config as a TOML table: every key with a value.
pub fn to_table(config: &Config) -> toml::Table {
    match toml::Value::try_from(config) {
        Ok(toml::Value::Table(table)) => table,
        Ok(_) | Err(_) => toml::Table::new(),
    }
}

/// `config` with `key` set to `value` (or back to its default, `None`).
/// Fails if the value isn't one the key accepts.
pub fn with_value(config: &Config, key: &str, value: Option<toml::Value>) -> Result<Config, String> {
    let mut table = to_table(config);
    file::set(&mut table, key, value);
    toml::Value::Table(table).try_into().map_err(|e: toml::de::Error| format!("`{key}`: {}", e.message()))
}

/// Make `new` the configuration, following it in the theme and keymap.
pub fn apply_config(new: Config, cx: &mut App) {
    let old = cx.try_global::<Config>().cloned().unwrap_or_default();
    if old == new {
        return;
    }
    let keymap = old.keymap != new.keymap;
    let theme = old.theme != new.theme;
    let caret_blink = old.editor.caret_blink != new.editor.caret_blink;
    cx.set_global(new);
    if keymap {
        crate::keymap::reload(cx);
    }
    if theme {
        crate::theme::apply_configured(cx.window_appearance(), cx);
    }
    if caret_blink {
        crate::theme::apply_caret_blink(cx);
    }
    cx.refresh_windows();
}

/// Show the theme a theme setting would use with `name`.
fn preview_theme(key: &str, name: Option<&str>, cx: &mut App) {
    let name = match (key, name) {
        (_, Some(name)) => name.to_owned(),
        ("theme.light", None) => LONGHAND_LIGHT_NAME.to_owned(),
        ("theme.dark", None) => LONGHAND_DARK_NAME.to_owned(),
        (_, None) => {
            let config = crate::config::ThemeConfig { name: None, ..cx.global::<Config>().theme.clone() };
            crate::theme::configured_name(&config, cx.window_appearance())
        }
    };
    if let Some(theme) = crate::theme::find(&name, cx)
        && *crate::theme::active(cx) != theme
    {
        crate::theme::apply(&theme, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_change_a_config() {
        let config = Config::default();
        let bigger = with_value(&config, "prose.size", Some(toml::Value::Integer(20))).unwrap();
        assert_eq!(bigger.prose.size, 20.);
        let back = with_value(&bigger, "prose.size", None).unwrap();
        assert_eq!(back, config);
        assert!(with_value(&config, "keymap.preset", Some("emacs".into())).is_err());
        let a4 = with_value(&config, "export.page", Some("a4".into())).unwrap();
        assert_eq!(a4.export.page, Some(crate::config::PageConfig::A4));
        assert_eq!(file::get(&to_table(&config), "export.page"), None, "no value: left out");
    }

    #[test]
    fn a_broken_file_is_set_aside_under_a_free_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        assert_eq!(set_aside_name(&path), dir.path().join("config.toml.broken"));
        std::fs::write(dir.path().join("config.toml.broken"), "").unwrap();
        assert_eq!(set_aside_name(&path), dir.path().join("config.toml.broken-2"));
    }
}
