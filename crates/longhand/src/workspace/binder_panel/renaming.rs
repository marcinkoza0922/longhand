//! Inline renaming in the binder: the project title at the top and any
//! renamable tree row (scenes, sections, Codex entries, notes, note folders,
//! story records, and custom calendars).

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;
use longhand_core::story::{Calendar, Event, Fact, RecordKind, Thread};

use super::super::Workspace;
use crate::binder::{self, BinderRef};

/// Attach click (lead pane, or other pane with Ctrl) and middle-click (other pane) handlers.
pub(super) fn attach_row_clicks<E: InteractiveElement + StatefulInteractiveElement>(
    el: E,
    workspace: &WeakEntity<Workspace>,
    target: &BinderRef,
) -> E {
    let click_ws = workspace.clone();
    let click_target = target.clone();
    let mid_ws = workspace.clone();
    let mid_target = target.clone();
    el.on_click(move |event, window, cx| {
        cx.stop_propagation();
        let to_side = event.modifiers().secondary(cx);
        let click_count = event.click_count();
        click_ws
            .update(cx, |ws, cx| ws.click_row_name(click_target.clone(), click_count, to_side, window, cx))
            .ok();
    })
    .on_mouse_down(MouseButton::Middle, move |_, window, cx| {
        cx.stop_propagation();
        mid_ws.update(cx, |ws, cx| ws.click_row_name(mid_target.clone(), 1, true, window, cx)).ok();
    })
}

/// Whether a click on this binder row opens a document in the last-focused
/// pane: every openable item (scenes, sections, entries, calendars, notes,
/// research, editorial pages, views) plus Project.
pub(super) fn opens_on_click(row: &BinderRef) -> bool {
    *row == binder::MANUSCRIPT || row.opens()
}

/// What is currently being renamed inline in the binder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    Project,
    Row(BinderRef),
}

/// Active inline rename session in the binder.
pub(in crate::workspace) struct Renaming {
    target: Target,
    input: Entity<InputState>,
    _subscription: Subscription,
    _escape: Subscription,
}

impl Renaming {
    pub(super) fn is_project(&self) -> bool {
        self.target == Target::Project
    }

    pub(super) fn clone_target_id(&self) -> Option<SharedString> {
        match &self.target {
            Target::Project => None,
            Target::Row(row) => Some(row.id()),
        }
    }

    pub(super) fn matches_row(&self, id: &SharedString) -> bool {
        matches!(&self.target, Target::Row(row) if row.id() == *id)
    }

    pub(super) fn input(&self) -> &Entity<InputState> {
        &self.input
    }
}

impl Workspace {
    /// Whether clicking an already-selected `row` starts inline rename instead
    /// of reopening it. Only fires for a plain single click on the row that is
    /// already selected and (for openable items) already open in the active
    /// pane, never while filtering the binder.
    pub(in crate::workspace) fn should_rename_on_click(
        &self,
        row: &BinderRef,
        click_count: usize,
        to_side: bool,
        window: &Window,
        cx: &App,
    ) -> bool {
        if to_side || click_count != 1 {
            return false;
        }
        if self.binder_filter.focus_handle(cx).is_focused(window) {
            return false;
        }
        if self.renaming.as_ref().is_some_and(|r| r.matches_row(&row.id())) {
            return false;
        }
        let selected = self.binder.read(cx).selected_item().is_some_and(|item| item.id == row.id());
        if !selected {
            return false;
        }
        if row.opens() && !self.is_open(row) {
            return false;
        }
        self.can_be_renamed(row) && self.inline_rename_value(row, cx).is_some()
    }

    /// Start renaming the project title at the top of the binder.
    pub(super) fn begin_rename_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.project.title().to_owned();
        self.begin_inline_rename(Target::Project, current, "Project title", window, cx);
    }

    /// Start renaming a binder tree row inline.
    pub(in crate::workspace) fn begin_rename_row(&mut self, row: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.inline_rename_value(&row, cx) else { return };
        let placeholder = match row {
            BinderRef::Scene(_) => "Title (optional)",
            BinderRef::NoteFolder(_) => "Folder name",
            BinderRef::Fact(_) => "Statement",
            BinderRef::Group(_)
            | BinderRef::Section(_)
            | BinderRef::EntityType(_)
            | BinderRef::Entity(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Thread(_)
            | BinderRef::Finding(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Note(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => "Name",
        };
        self.begin_inline_rename(Target::Row(row), current, placeholder, window, cx);
    }

    fn begin_inline_rename(
        &mut self,
        target: Target,
        current: String,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Cancel any previous inline rename cleanly without committing it.
        self.renaming = None;
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(current));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.commit_inline_rename(window, cx),
            InputEvent::Blur => this.commit_inline_rename(window, cx),
            InputEvent::Change | InputEvent::Focus => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let weak = cx.entity().downgrade();
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            let plain = event.keystroke.key == "escape" && !event.keystroke.modifiers.modified();
            if plain {
                cx.stop_propagation();
                weak.update(cx, |this, cx| this.cancel_inline_rename(window, cx)).ok();
            }
        });
        self.renaming = Some(Renaming { target, input, _subscription: subscription, _escape: escape });
        cx.notify();
    }

    /// Cancel the active inline rename without saving.
    pub(super) fn cancel_inline_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming.take().is_some() {
            self.binder.update(cx, |tree, cx| tree.focus(window, cx));
            cx.notify();
        }
    }

    /// Save the active inline rename and close the field.
    pub(super) fn commit_inline_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else { return };
        let value = renaming.input.read(cx).value().to_string();
        let result = match renaming.target {
            Target::Project => self.apply_project_title(&value, window, cx),
            Target::Row(row) => self.apply_row_rename(row, &value, window, cx),
        };
        if let Err(err) = result {
            self.report(err.into(), cx);
        }
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
        cx.notify();
    }

    /// Render the inline rename `Input` with Escape wired to cancel.
    pub(super) fn render_inline_rename_input(
        &self,
        input: &Entity<InputState>,
        debug_name: &'static str,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(debug_name)
            .flex_1()
            .min_w_0()
            .debug_selector(move || debug_name.into())
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(Input::new(input).xsmall().w_full())
    }

    fn inline_rename_value(&self, row: &BinderRef, _cx: &App) -> Option<String> {
        match row {
            BinderRef::Scene(id) => {
                let scene = self.project.scene(id)?;
                let meta = self.pane.pending_meta.get(id).unwrap_or(scene.meta());
                Some(crate::scene_title::field_text(&meta.title).to_owned())
            }
            BinderRef::Section(id) => self.project.structure.section(id).map(|s| s.title.clone()),
            BinderRef::Entity(id) => self.project.entity(id).map(|e| e.meta().name.clone()),
            BinderRef::Note(path) => Some(path.name().to_owned()),
            BinderRef::NoteFolder(path) => Some(path.file_name().to_owned()),
            BinderRef::Event(id) => self.record_title(RecordKind::Event, id),
            BinderRef::Fact(id) => self.record_title(RecordKind::Fact, id),
            BinderRef::Thread(id) => self.record_title(RecordKind::Thread, id),
            BinderRef::Calendar(id) => {
                let cal = self.project.calendars().get(id)?;
                if cal.is_real_world() || self.project.calendar_text(id).is_none() {
                    return None;
                }
                Some(cal.name.clone())
            }
            BinderRef::EntityType(_)
            | BinderRef::Group(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Finding(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => None,
        }
    }

    fn apply_project_title(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let title = value.trim();
        if title == self.project.title() {
            return Ok(());
        }
        if title.is_empty() {
            return Err("A project needs a title.".into());
        }
        self.write_novel_setting("title", Some(&toml::Value::String(title.to_owned())), cx)?;
        window.set_window_title(&format!("{title} — Longhand"));
        Ok(())
    }

    fn apply_row_rename(
        &mut self,
        row: BinderRef,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        match row {
            BinderRef::Scene(id) => {
                let stored = crate::scene_title::stored(value);
                let unchanged = self.project.scene(&id).is_some_and(|s| {
                    self.pane.pending_meta.get(&id).unwrap_or(s.meta()).title == stored
                });
                if unchanged {
                    return Ok(());
                }
                self.save_now(cx);
                self.project.rename_scene(&id, stored).map_err(|e| e.to_string())?;
                self.structure_changed(cx);
            }
            BinderRef::Section(id) => {
                let title = value.trim();
                let unchanged = self.project.structure.section(&id).is_some_and(|s| s.title == title);
                if unchanged {
                    return Ok(());
                }
                self.project.rename_section(&id, title).map_err(|e| e.to_string())?;
                self.structure_changed(cx);
            }
            BinderRef::Entity(id) => {
                let name = value.trim();
                let current = self.project.entity(&id).ok_or("The entry no longer exists.")?;
                if current.meta().name == name {
                    return Ok(());
                }
                if name.is_empty() {
                    return Err("An entry needs a name.".into());
                }
                let reopen = self.is_open(&BinderRef::Entity(id.clone()));
                if reopen {
                    self.save_now(cx);
                }
                let snapshot = self.capture_codex_snapshot(&id);
                let entity = self.project.entity(&id).ok_or("The entry no longer exists.")?;
                let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
                let prev = meta.name.clone();
                let ty = self.project.resolved_entity_type(&meta.kind);
                meta.name = name.to_owned();
                longhand_core::entity::sync_parts_from_name(&mut meta, ty.as_ref(), &prev);
                self.project.save_entity(meta, &prose).map_err(|e| e.to_string())?;
                if reopen {
                    self.reopen(false, window, cx);
                }
                self.refresh_beside(window, cx);
                self.codex_changed(cx);
                self.schedule_commit(cx);
                if let Some(snapshot) = snapshot {
                    self.maybe_open_codex_review(&id, snapshot, std::collections::BTreeMap::new(), window, cx);
                }
            }
            BinderRef::Note(path) | BinderRef::NoteFolder(path) => {
                let current = if self.project.has_note_folder(&path) { path.file_name() } else { path.name() };
                if value.trim() == current {
                    return Ok(());
                }
                self.before_rename(cx).map_err(|e| e.to_string())?;
                let new = self.project.rename_note(&path, value).map_err(|e| e.to_string())?;
                self.note_moved(&path, &new, cx);
                self.commit_move(&path.to_project(), &new.to_project(), cx);
            }
            BinderRef::Event(id) => self.apply_record_rename(RecordKind::Event, id, value, window, cx)?,
            BinderRef::Fact(id) => self.apply_record_rename(RecordKind::Fact, id, value, window, cx)?,
            BinderRef::Thread(id) => self.apply_record_rename(RecordKind::Thread, id, value, window, cx)?,
            BinderRef::Calendar(id) => {
                let name = value.trim();
                let current = self.project.calendars().get(&id).map(|c| c.name.as_str()).unwrap_or_default();
                if name == current {
                    return Ok(());
                }
                if self.project.calendars().get(&id).is_some_and(Calendar::is_real_world) {
                    return Err("Built-in calendars can't be renamed.".into());
                }
                if name.is_empty() {
                    return Err("A calendar needs a name.".into());
                }
                let text = self.project.calendar_text(&id).ok_or("Calendar file is missing.")?.to_owned();
                let reopen = self.is_open(&BinderRef::Calendar(id.clone()));
                if reopen {
                    self.save_now(cx);
                }
                let mut doc: toml_edit::DocumentMut =
                    text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
                *doc.entry("name").or_insert(toml_edit::Item::None) = toml_edit::value(name);
                self.project.save_calendar_text(&id, &doc.to_string()).map_err(|e| e.to_string())?;
                if reopen {
                    self.reopen(false, window, cx);
                }
                self.story_changed(cx);
                self.schedule_commit(cx);
            }
            BinderRef::EntityType(_)
            | BinderRef::Group(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Finding(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => {}
        }
        Ok(())
    }

    fn apply_record_rename(
        &mut self,
        kind: RecordKind,
        id: longhand_core::Slug,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let text = value.trim();
        let current = self.record_title(kind, &id).ok_or_else(|| format!("The {} no longer exists.", kind.key()))?;
        if text == current {
            return Ok(());
        }
        if text.is_empty() {
            return Err(format!("{} needs a title.", kind.label()));
        }
        let target = BinderRef::story(kind, id.clone());
        let reopen = self.is_open(&target);
        if reopen {
            self.save_now(cx);
        }
        let saved = match kind {
            RecordKind::Event => {
                let mut record = self.project.record::<Event>(&id).cloned().ok_or("The event no longer exists.")?;
                record.title = text.to_owned();
                self.project.save_record(record)
            }
            RecordKind::Fact => {
                let mut record = self.project.record::<Fact>(&id).cloned().ok_or("The fact no longer exists.")?;
                record.statement = text.to_owned();
                self.project.save_record(record)
            }
            RecordKind::Thread => {
                let mut record = self.project.record::<Thread>(&id).cloned().ok_or("The thread no longer exists.")?;
                record.title = text.to_owned();
                self.project.save_record(record)
            }
        };
        saved.map_err(|e| e.to_string())?;
        if reopen {
            self.reopen(false, window, cx);
        }
        self.story_changed(cx);
        self.schedule_commit(cx);
        Ok(())
    }
}
