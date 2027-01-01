//! Project settings in the workspace (`docs/design/ui/novel-settings.md`): a
//! dialog over the window for the novel's `longhand.toml` and Codex types
//! ([`source::NovelSource`]), opened from the binder's gear,
//! the File menu, `workspace::OpenNovelSettings`, and at its Version control
//! page by `workspace::VersionControlSettings`. A change is written at once
//! and followed at once (the checker, Progress, the commit's limits); a
//! change on disk while it is open (an agent, a text editor) shows in it.

pub(super) mod fields;
mod source;
mod templates;
mod world;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::select::SelectState;
use crate::export::BookChoice;
use gpui_kit::*;
use longhand_core::manifest::{MANIFEST_FILE, Manifest};
use longhand_core::vcs::{history, remote};

pub(super) use source::ProjectConfigSource;
use source::NovelSource;

use super::Workspace;
use super::remote::VersionControlSettings;
use super::{EditStructure, ManageSchemas};
use crate::binder::BinderRef;
use crate::settings::registry::{self, Scope, VERSION_CONTROL_PAGE};
use crate::settings::{SettingsEvent, SettingsView, file};

actions!(
    workspace,
    [
        /// Open Project settings: this novel's settings, in its `longhand.toml`.
        OpenNovelSettings,
        RetryAgentInstructions,
    ]
);

/// How many of `longhand.toml`'s commits "Restore from History" looks
/// through for one that reads.
const RESTORE_DEPTH: usize = 200;

/// The open Project settings dialog's view, and the workspace's subscription
/// to it.
pub(super) struct NovelSettings {
    view: WeakEntity<SettingsView>,
    pub(super) fields: Entity<fields::Page>,
    _subscription: Subscription,
}

impl Workspace {
    pub(super) fn on_edit_structure(&mut self, _: &EditStructure, window: &mut Window, cx: &mut Context<Self>) {
        self.open_schema("project".into(), window, cx);
    }

    pub(super) fn schema_for(&self, item: &BinderRef) -> Option<(String, String)> {
        let codex =
            |id: &longhand_core::Slug| Some((format!("codex:{id}"), self.project.entity_type(id)?.name.clone()));
        match item {
            BinderRef::EntityType(id) => codex(id),
            BinderRef::Entity(id) => codex(&self.project.entity(id)?.meta().kind),
            BinderRef::Document(_)
            | BinderRef::Section(_)
            | BinderRef::Group(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Issue(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Note(_)
            | BinderRef::NoteFolder(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => None,
        }
    }

    pub(super) fn on_manage_schemas(&mut self, _: &ManageSchemas, window: &mut Window, cx: &mut Context<Self>) {
        self.open_schema("codex".into(), window, cx);
    }

    pub(super) fn open_schema(&mut self, target: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_novel_settings(Some("Schemas"), None, window, cx);
        if let Some(settings) = &self.novel_settings {
            settings.fields.update(cx, |page, cx| page.select(target, cx));
        }
    }

    pub(super) fn open_entity_type(
        &mut self,
        id: longhand_core::Slug,
        details: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_schema(format!("codex:{id}"), window, cx);
        if details && let Some(settings) = &self.novel_settings {
            // The workspace is borrowed here. Read the type after this action.
            let page = settings.fields.clone();
            window.defer(cx, move |window, cx| page.update(cx, |page, cx| page.edit_details(window, cx)));
        }
    }

    pub(super) fn on_retry_agent_instructions(&mut self, _: &RetryAgentInstructions, _: &mut Window, cx: &mut Context<Self>) {
        match self.project.refresh_guidance() {
            Ok(_) => {
                self.schedule_commit(cx);
                self.report_info("Agent instructions updated".into(), None, cx);
            }
            Err(err) => self.report_error(err, cx),
        }
    }

    pub(super) fn on_open_novel_settings(&mut self, _: &OpenNovelSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.open_novel_settings(None, None, window, cx);
    }

    pub(super) fn on_version_control_settings(&mut self, _: &VersionControlSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.open_novel_settings(Some(VERSION_CONTROL_PAGE), None, window, cx);
    }

    /// The open Project settings' view, if the dialog is open.
    pub(crate) fn novel_settings_view(&self) -> Option<Entity<SettingsView>> {
        self.novel_settings.as_ref().and_then(|n| n.view.upgrade())
    }

    /// Open Project settings at `page` (where they were left if `None`),
    /// searching for `query` if given. If they are open, go there in them.
    pub(super) fn open_novel_settings(
        &mut self,
        page: Option<&str>,
        query: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.novel_settings_view() {
            view.update(cx, |view, cx| {
                if let Some(page) = page.and_then(|p| registry::pages(Scope::Novel).into_iter().find(|q| *q == p)) {
                    view.show_page(page, window, cx);
                }
                if let Some(query) = query {
                    view.set_query(query, window, cx);
                }
                view.focus(window, cx);
            });
            return;
        }
        self.save_now(cx);
        let remote = remote::remote_url(self.project.root()).ok().flatten();
        let books = cx.new(|cx| SelectState::new(Vec::<BookChoice>::new(), None, window, cx));
        let workspace = cx.entity().downgrade();
        let templates = cx.new(|cx| templates::Page::new(workspace.clone(), books.clone(), cx));
        let fields = cx.new(|_| fields::Page::new(workspace.clone()));
        let world = cx.new(|cx| world::Page::new(workspace.clone(), window, cx));
        let source = Rc::new(NovelSource::new(workspace, remote, books.clone(), templates, fields.clone(), world));
        let title = dialog_title(self.project.title());
        let view = cx.new(|cx| {
            cx.observe(&books, |_, _, cx| cx.notify()).detach();
            let mut view = SettingsView::new(source, page, window, cx);
            view.set_title(title, cx);
            view.set_show_other(true, cx);
            if let Some(query) = query {
                view.set_query(query, window, cx);
            }
            view
        });
        let subscription = cx.subscribe_in(&view, window, Self::on_novel_settings_event);
        self.novel_settings = Some(NovelSettings { view: view.downgrade(), fields, _subscription: subscription });
        let this = cx.entity().downgrade();
        let first = Cell::new(true);
        let options = RefCell::new(Vec::<BookChoice>::new());
        let shown_title = RefCell::new(self.project.title().to_owned());
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                view.update(cx, |view, cx| view.focus(window, cx));
            }
            // The title as it is now: it may have just been changed here,
            // and the window's title follows.
            if let Some(title) = this.upgrade().map(|ws| ws.read(cx).project.title().to_owned())
                && *shown_title.borrow() != title
            {
                window.set_window_title(&format!("{title} — Longhand"));
                view.update(cx, |view, cx| view.set_title(dialog_title(&title), cx));
                *shown_title.borrow_mut() = title;
            }
            let mut choices = vec![BookChoice { id: None, title: "Project defaults".into() }];
            if let Some(ws) = this.upgrade() {
                choices.extend(ws.read(cx).project.manuscripts().map(|s| BookChoice {
                    id: Some(s.id.clone()), title: s.title.clone(),
                }));
            }
            if choices != *options.borrow() {
                books.update(cx, |list, cx| {
                    list.set_items(choices.clone(), window, cx);
                    if list.selected_value().is_none() {
                        list.set_selected_value(&None, window, cx);
                    }
                });
                *options.borrow_mut() = choices;
            }
            let this = this.clone();
            crate::settings::dialog(dialog, window, &view)
                .on_close(move |_, _, cx| {
                    this.update(cx, |ws, _| ws.novel_settings = None).ok();
                })
        });
    }

    fn on_novel_settings_event(
        &mut self,
        _: &Entity<SettingsView>,
        event: &SettingsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Everything the view asks for is outside the dialog.
        self.close_novel_settings(window, cx);
        match event {
            SettingsEvent::Back => {}
            SettingsEvent::OpenManual(location) => self.open_manual(Some(location), true, window, cx),
            SettingsEvent::SearchManual(query) => self.search_manual(query, window, cx),
            SettingsEvent::OpenOther(query) => self.open_settings(Some(query), true, window, cx),
        }
    }

    pub(super) fn close_novel_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.novel_settings.take().is_some() {
            window.close_dialog(cx);
        }
    }

    pub(super) fn set_stage(&mut self, book: Option<&longhand_core::Slug>, stage: Option<longhand_core::levels::Stage>, cx: &mut Context<Self>) {
        let key = book.map_or_else(|| "manuscript.stage".into(), |id| format!("manuscript.books.{id}.stage"));
        let value = stage.map(|stage| toml::Value::from(stage.key()));
        if let Err(error) = self.write_novel_setting(&key, value.as_ref(), cx) {
            self.report(error.into(), cx);
            self.refresh_progress(cx);
        }
        self.novel_settings_reload(cx);
    }

    /// Set `key` in `longhand.toml` to `value`, or remove it (`None`),
    /// keeping the rest of the file, and follow the change.
    pub(super) fn write_novel_setting(&mut self, key: &str, value: Option<&toml::Value>, cx: &mut Context<Self>) -> Result<(), String> {
        let path = self.project.root().join(MANIFEST_FILE);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some((path, "stage" | "numbering_scope")) = key.rsplit_once('.') {
            let disk: Manifest = toml::from_str(&text).map_err(|error| error.to_string())?;
            let book = path.strip_prefix("manuscript.books.");
            if let Some(id) = book && !self.project.manuscripts().any(|b| b.id.as_str() == id) {
                return Err("Choose a manuscript that still exists.".into());
            }
            if disk.manuscript != self.project.manifest.manuscript {
                return Err("Manuscript settings changed on disk. Refresh the project and try again.".into());
            }
        }
        let text = file::set_key(&text, key, value).map_err(|e| format!("{MANIFEST_FILE}: {e}"))?;
        let undo = key.ends_with(".numbering_scope").then(|| {
            longhand_core::vcs::binder::Edit::rewriting(self.root(), MANIFEST_FILE.to_owned())
        }).transpose().map_err(|e| e.to_string())?;
        self.project.write_manifest_text(&text).map_err(|e| e.to_string())?;
        if let Some(mut edit) = undo {
            match edit.rewritten(self.root()) {
                Ok(()) => self.record_combination(crate::binder::MANUSCRIPT, "Changed numbering scope".into(), edit, cx),
                Err(error) => self.report_error(error, cx),
            }
        }
        self.novel_setting_changed(key, cx);
        self.schedule_commit(cx);
        Ok(())
    }

    /// Follow a change Project settings made: what reads the setting reads it
    /// again.
    fn novel_setting_changed(&mut self, key: &str, cx: &mut Context<Self>) {
        if key.ends_with(".cover") || key.starts_with("versioning.") {
            self.refresh_research_status(cx);
        }
        let section = key.split_once('.').map_or("", |(section, _)| section);
        match section {
            "language" => self.language_changed(cx),
            "goals" => self.refresh_progress(cx),
            "manuscript" => {
                if key.ends_with(".numbering_scope") {
                    self.refresh_binder(cx);
                }
                self.refresh_progress(cx);
                if key.ends_with(".stage") {
                    self.review_changed(cx);
                }
                if key.contains(".style.") || key.contains(".agent.") || key.ends_with(".stage") {
                    if let Err(err) = self.project.refresh_guidance() {
                        if key.ends_with(".stage") {
                            self.report(format!("Stage saved. Couldn’t update agent instructions. Run Retry agent instructions. {err}").into(), cx);
                        } else {
                            self.report_error(err, cx);
                        }
                    }
                    if key.contains(".style.") {
                        self.language_changed(cx);
                    }
                }
            }
            "export" if key == "export.scene_break" => self.refresh_styles(cx),
            "timeline" => self.story_changed(cx),
            // Read when they are used: opening the project, exporting,
            // adding research. The title and author are drawn from the project.
            _ => {}
        }
        cx.notify();
    }

    /// `longhand.toml` changed on disk, or its problem did: Project settings,
    /// if open, show it.
    pub(super) fn novel_settings_reload(&mut self, cx: &mut Context<Self>) {
        // Not `update`: this can come from the view itself (Restore from
        // History), which is being updated then.
        if let Some(view) = self.novel_settings_view() {
            App::notify(cx, view.entity_id());
        }
    }

    /// "Restore from History" for a broken `longhand.toml`: the newest
    /// committed version that reads, written over it.
    pub(super) fn restore_manifest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.project.root().to_path_buf();
        let found = history::log(&root, Some(MANIFEST_FILE), RESTORE_DEPTH).map(|log| {
            log.commits.into_iter().find(|commit| {
                history::file_at(&root, &commit.id, MANIFEST_FILE)
                    .ok()
                    .flatten()
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .is_some_and(|text| toml::from_str::<Manifest>(&text).is_ok())
            })
        });
        let commit = match found {
            Ok(Some(commit)) => commit,
            Ok(None) => return self.report("History has no version of longhand.toml that reads.".into(), cx),
            Err(e) => return self.report_error(e, cx),
        };
        if let Err(e) = history::restore_file(&root, &commit.id, MANIFEST_FILE) {
            return self.report_error(e, cx);
        }
        self.refresh_from_disk(window, cx);
        self.report_info(format!("longhand.toml is back as it was at “{}”.", commit.summary).into(), None, cx);
    }
}

/// "Manuscript settings — Harbour".
fn dialog_title(title: &str) -> String {
    format!("Manuscript settings — {title}")
}
