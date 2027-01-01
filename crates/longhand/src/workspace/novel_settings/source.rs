//! The settings sources of a project window: [`NovelSource`], the novel's
//! `longhand.toml` for Project settings, and [`ProjectConfigSource`], the
//! writer's `config.toml` as Settings show it with a novel open, which says
//! where the novel overrides a setting.
//!
//! A write to `longhand.toml` changes the one key with `toml_edit`, keeping
//! the file's comments and order (`settings::file::set_key`), and goes
//! through the project, so the workspace follows it at once. The remote
//! isn't in the file: it is git's `origin`.

use std::cell::RefCell;

use gpui_kit::component::select::SelectState;
use gpui_kit::*;
use crate::export::BookChoice;
use longhand_core::manifest::MANIFEST_FILE;
use longhand_core::vcs::remote;

use super::super::Workspace;
use crate::config::Config;
use crate::settings::registry::{self, GIT_REMOTE, Scope};
use crate::settings::source::{SettingsSource, to_table};
use crate::settings::view::value_label;
use crate::settings::{ConfigSource, file};

/// The novel's settings: its `longhand.toml`, and git's remote.
pub(in crate::workspace) struct NovelSource {
    workspace: WeakEntity<Workspace>,
    /// The remote as last read or set: reading it runs git.
    remote: RefCell<Option<String>>,
    books: Entity<SelectState<Vec<BookChoice>>>,
    templates: Entity<super::templates::Page>,
    fields: Entity<super::fields::Page>,
    world: Entity<super::world::Page>,
}

impl NovelSource {
    pub(in crate::workspace) fn new(
        workspace: WeakEntity<Workspace>, remote: Option<String>, books: Entity<SelectState<Vec<BookChoice>>>,
        templates: Entity<super::templates::Page>, fields: Entity<super::fields::Page>,
        world: Entity<super::world::Page>,
    ) -> Self {
        Self { workspace, remote: RefCell::new(remote), books, templates, fields, world }
    }

    fn override_key(&self, key: &str, cx: &App) -> Option<String> {
        let id = self.books.read(cx).selected_value()?.as_ref()?;
        let field = match key {
            "manuscript.stage" => "stage",
            "manuscript.numbering_scope" => "numbering_scope",
            "export.byline" => "byline",
            "export.cover" => "cover",
            "goals.words" | "goals.deadline" | "goals.daily" | "goals.session" => key,
            _ if key.starts_with("manuscript.style.") => key.strip_prefix("manuscript.")?,
            _ if key.starts_with("manuscript.agent.") => key.strip_prefix("manuscript.")?,
            _ => return None,
        };
        Some(format!("manuscript.books.{id}.{field}"))
    }

    fn set_remote(&self, value: Option<&toml::Value>, cx: &mut App) -> Result<(), String> {
        let ws = self.workspace.upgrade().ok_or("The project is closed.")?;
        if ws.read(cx).vcs.is_none() {
            return Err("This project isn't under version control.".into());
        }
        if !remote::git_available() {
            return Err("Remotes need git, which isn't installed. Install git to push the project to a remote.".into());
        }
        let url = value.and_then(toml::Value::as_str).map(str::trim).filter(|u| !u.is_empty());
        let root = ws.read(cx).project.root().to_path_buf();
        remote::set_remote_url(&root, url).map_err(|e| format!("The remote couldn't be set: {e}"))?;
        *self.remote.borrow_mut() = url.map(str::to_owned);
        Ok(())
    }
}

impl SettingsSource for NovelSource {
    fn templates(&self) -> Option<AnyElement> { Some(self.templates.clone().into_any_element()) }
    fn fields(&self) -> Option<AnyElement> { Some(self.fields.clone().into_any_element()) }
    fn world(&self) -> Option<AnyElement> { Some(self.world.clone().into_any_element()) }
    fn book_selector(&self, cx: &App) -> Option<AnyElement> {
        let count = self.workspace.upgrade()?.read(cx).project.manuscripts().count();
        (count > 0).then(|| {
            use gpui_kit::component::Sizable as _;
            use gpui_kit::component::select::Select;
            div()
                .debug_selector(|| "settings-manuscript".into())
                .child(Select::new(&self.books).small().menu_width(px(280.)))
                .into_any_element()
        })
    }
    fn project_root(&self, cx: &App) -> Option<std::path::PathBuf> {
        Some(self.workspace.upgrade()?.read(cx).project.root().to_owned())
    }

    fn scope(&self) -> Scope {
        Scope::Novel
    }

    fn table(&self, cx: &App) -> toml::Table {
        let Some(ws) = self.workspace.upgrade() else { return toml::Table::new() };
        let mut table = match toml::Value::try_from(&ws.read(cx).project.manifest) {
            Ok(toml::Value::Table(table)) => table,
            Ok(_) | Err(_) => toml::Table::new(),
        };
        if let Some(url) = self.remote.borrow().clone() {
            file::set(&mut table, GIT_REMOTE, Some(toml::Value::String(url)));
        }
        // What the file leaves out is its default, as `config.toml`'s are.
        for setting in registry::settings(Scope::Novel) {
            if let Some(key) = self.override_key(setting.key, cx) {
                let value = file::get(&table, &key).cloned();
                if matches!(setting.key, "manuscript.stage" | "manuscript.numbering_scope") && value.is_none() {
                    continue;
                }
                file::set(&mut table, setting.key, value);
            }
            if file::get(&table, setting.key).is_none()
                && let Some(value) = setting.default.to_value()
            {
                file::set(&mut table, setting.key, Some(value));
            }
        }
        if file::get(&table, "manuscript.stage").is_none() {
            file::set(&mut table, "manuscript.stage", Some("draft".into()));
        }
        table
    }

    fn problem(&self, cx: &App) -> Option<SharedString> {
        let ws = self.workspace.upgrade()?;
        let project = &ws.read(cx).project;
        let path = project.root().join(MANIFEST_FILE);
        project.problems.iter().find(|p| p.path == path && !p.is_template_warning())
            .map(|p| p.message.clone().into())
    }

    fn write(&self, key: &str, value: Option<toml::Value>, cx: &mut App) -> Result<(), String> {
        if let Some(problem) = self.problem(cx) {
            return Err(format!("longhand.toml can't be changed until it's fixed: {problem}"));
        }
        if key == GIT_REMOTE {
            return self.set_remote(value.as_ref(), cx);
        }
        let ws = self.workspace.upgrade().ok_or("The project is closed.")?;
        let scoped = self.override_key(key, cx);
        let key = scoped.as_deref().unwrap_or(key);
        ws.update(cx, |ws, cx| ws.write_novel_setting(key, value.as_ref(), cx))
    }

    fn problem_help(&self) -> &'static str {
        "Longhand uses what it had before. Fix the file in a text editor, or restore it from History: \
         it holds the novel's id and title, so it can't start over."
    }

    fn restore_label(&self) -> Option<&'static str> {
        Some("Restore from History")
    }

    fn restore(&self, window: &mut Window, cx: &mut App) {
        if let Some(ws) = self.workspace.upgrade() {
            ws.update(cx, |ws, cx| ws.restore_manifest(window, cx));
        }
    }

    fn inherited(&self, key: &str, cx: &App) -> Option<String> {
        if matches!(key, "manuscript.stage" | "manuscript.numbering_scope") {
            let ws = self.workspace.upgrade()?;
            let project = &ws.read(cx).project;
            let book = self.books.read(cx).selected_value()?.as_ref()?;
            let explicit = project.book_settings(Some(book)).is_some_and(|b| {
                if key == "manuscript.stage" { b.stage.is_some() } else { b.numbering_scope.is_some() }
            });
            if !explicit {
                return Some("Inherited from project defaults".into());
            }
            return None;
        }
        let mine = registry::find(Scope::Config, key)?;
        let config = to_table(cx.try_global::<Config>()?);
        Some(value_label(mine, file::get(&config, key)))
    }


    fn options(&self, key: &str, cx: &App) -> Vec<(SharedString, toml::Value)> {
        let Some(ws) = self.workspace.upgrade() else { return Vec::new() };
        match key {
            "timeline.calendar" => ws
                .read(cx)
                .project
                .calendars()
                .iter()
                .filter(|(id, _)| id.as_str() != longhand_core::story::calendar::GREGORIAN)
                .map(|(id, calendar)| (calendar.name.clone().into(), toml::Value::String(id.to_string())))
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// The writer's settings, with a novel open: where the novel overrides a
/// setting (same key in `longhand.toml`), its row says so.
pub(in crate::workspace) struct ProjectConfigSource {
    pub workspace: WeakEntity<Workspace>,
}

impl SettingsSource for ProjectConfigSource {
    fn scope(&self) -> Scope {
        ConfigSource.scope()
    }

    fn table(&self, cx: &App) -> toml::Table {
        ConfigSource.table(cx)
    }

    fn problem(&self, cx: &App) -> Option<SharedString> {
        ConfigSource.problem(cx)
    }

    fn write(&self, key: &str, value: Option<toml::Value>, cx: &mut App) -> Result<(), String> {
        ConfigSource.write(key, value, cx)
    }

    fn preview(&self, key: &str, value: Option<Option<toml::Value>>, cx: &mut App) {
        ConfigSource.preview(key, value, cx);
    }

    fn can_start_over(&self) -> bool {
        ConfigSource.can_start_over()
    }

    fn start_over(&self, cx: &mut App) -> Result<String, String> {
        ConfigSource.start_over(cx)
    }

    fn overridden(&self, key: &str, cx: &App) -> Option<SharedString> {
        let theirs = registry::find(Scope::Novel, key)?;
        let ws = self.workspace.upgrade()?;
        let manifest = match toml::Value::try_from(&ws.read(cx).project.manifest) {
            Ok(toml::Value::Table(table)) => table,
            Ok(_) | Err(_) => return None,
        };
        let value = file::get(&manifest, key)?;
        Some(format!("This novel uses {}", value_label(theirs, Some(value))).into())
    }
}
