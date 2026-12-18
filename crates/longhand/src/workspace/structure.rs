//! Structure actions on the binder's selection: new scenes, renaming,
//! changing IDs, moving and deleting. Those on the manuscript's sections are
//! in [`super::sections`].

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::templates::Kind;
use longhand_core::story::RecordKind;

use super::{ChangeItemId, DeleteItem, Doc, MoveItemDown, MoveItemUp, NewScene, RenameItem, Workspace};
use crate::binder::BinderRef;
use crate::manuscript::ManuscriptDoc;

impl Workspace {
    /// If the writer is currently in the chapter text editor (`ReadingView`),
    /// return the enclosing chapter section that holds scenes.
    fn reading_chapter(&self, cx: &App) -> Option<Slug> {
        if self.context_row.is_some() {
            return None;
        }
        let open = self.pane.open.as_ref()?;
        let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &open.doc else { return None };
        let levels = self.project.levels();
        if let BinderRef::Section(id) = &open.target
            && self.project.structure.section(id).is_some_and(|s| levels.has_leaf_child(&s.level))
        {
            return Some(id.clone());
        }
        let active = view.read(cx).active_scene()?;
        self.project.scene_parent(active).map(|s| s.id.clone())
    }

    pub(super) fn on_new_scene(&mut self, _: &NewScene, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chapter) = self.reading_chapter(cx) {
            let title = self
                .project
                .structure
                .section(&chapter)
                .map_or_else(|| longhand_core::scene::UNTITLED.to_owned(), |s| s.title.clone());
            let near = chapter.clone();
            self.pick_new_template(Kind::Scene, Some(&near), window, cx, move |ws, choice, window, cx| {
                let index = ws.project.structure.direct_children(Some(&chapter)).len();
                let result = ws.project.create_scene_from_template_titled(&chapter, index, &title, choice);
                ws.created_scene(result, window, cx);
            });
            return;
        }
        let target = self.target(cx);
        self.with_destination(window, cx, move |ws, book, window, cx| {
            let target = match book {
                Some(id) if ws.target_section(cx).and_then(|s| ws.project.manuscript_of(&s)).is_none() => Some(BinderRef::Section(id)),
                _ => target,
            };
            let near = match &target {
                Some(BinderRef::Section(id)) => Some(id.clone()),
                Some(BinderRef::Scene(id)) => ws.project.structure.section_of(id).map(|s| s.id.clone()),
                _ => None,
            };
            ws.pick_new_template(Kind::Scene, near.as_ref(), window, cx, move |ws, choice, window, cx| {
                ws.prompt_new_scene_near(target, choice, window, cx);
            });
        });
    }

    /// Prompt for a new scene's title (pre-filled if siblings follow a naming
    /// pattern), then create it near `target`.
    fn prompt_new_scene_near(
        &mut self,
        target: Option<BinderRef>,
        choice: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let levels = self.project.levels();
        let (level, parent) = match &target {
            Some(BinderRef::Scene(id)) => match self.project.structure.section_of(id) {
                Some(sec) if levels.is_leaf(&sec.level) => (sec.level.clone(), sec.parent.clone()),
                Some(sec) => (
                    levels.leaf_child(Some(&sec.level)).map_or_else(|| levels.lowest().id.clone(), |l| l.id.clone()),
                    Some(sec.id.clone()),
                ),
                None => (levels.lowest().id.clone(), None),
            },
            Some(BinderRef::Section(id)) => {
                let leaf = self
                    .project
                    .structure
                    .section(id)
                    .and_then(|s| levels.leaf_child(Some(&s.level)))
                    .map_or_else(|| levels.lowest().id.clone(), |l| l.id.clone());
                (leaf, Some(id.clone()))
            }
            _ => (levels.lowest().id.clone(), None),
        };
        let level_def = levels.get(&level).cloned();
        let word = level_def.as_ref().map_or_else(|| "scene".to_owned(), |l| l.lower());
        let required = level_def.as_ref().is_some_and(|l| l.in_book);
        let suggested = self.project.suggest_next_title(&level, parent.as_ref(), false);
        let detail = if required { "Title" } else { "Title (optional)" };
        self.prompt(
            format!("New {word}"),
            detail,
            suggested,
            "Create",
            move |ws, title, window, cx| {
                let trimmed = title.trim();
                if required && trimmed.is_empty() {
                    return Err(format!("A {word} needs a title."));
                }
                let stored = crate::scene_title::stored(trimmed).to_owned();
                ws.new_scene_near(target.clone(), Some(stored), choice.clone(), window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    fn new_scene_near(
        &mut self,
        target: Option<BinderRef>,
        explicit_title: Option<String>,
        choice: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let structure = &self.project.structure;
        let levels = self.project.levels();
        let holds_leaves = |id: &Slug| structure.section(id).is_some_and(|s| levels.has_leaf_child(&s.level));
        // After the selected leaf item, at the end of the selected container
        // (or the last leaf-holding container inside it), or at the end of the project.
        if let Some(BinderRef::Scene(id)) = &target
            && let Some(sec) = structure.section_of(id)
            && levels.is_leaf(&sec.level)
        {
            let level = sec.level.clone();
            let parent = sec.parent.clone();
            let children = structure.direct_children(parent.as_ref());
            let at = structure
                .section_index(&sec.id)
                .and_then(|ix| children.iter().position(|c| *c == ix))
                .map(|p| p + 1);
            let title = explicit_title.unwrap_or_else(|| {
                if levels.get(&level).is_some_and(|l| !l.in_book) {
                    longhand_core::scene::UNTITLED.to_owned()
                } else {
                    let book = parent.as_ref().and_then(|p| self.project.manuscript_of(p));
                    let number = self.new_section_number(&level, book);
                    let name = levels.get(&level).map_or("Scene", |l| l.name.as_str());
                    format!("{name} {number}")
                }
            });
            let result = self.project.create_leaf_item(&level, &title, parent.as_ref(), at, "", |meta| {
                meta.template = choice;
            });
            return self.created_scene(result, window, cx);
        }
        let place = match target {
            Some(BinderRef::Scene(id)) => {
                structure.position(&id).and_then(|(c, s)| Some((structure.sections.get(c)?.id.clone(), s + 1)))
            }
            Some(BinderRef::Section(id)) => {
                let inside = structure.subtree(&id).and_then(|range| structure.sections.get(range)).unwrap_or_default();
                let last = inside.iter().rfind(|s| holds_leaves(&s.id));
                match last {
                    Some(last) => Some((last.id.clone(), structure.direct_children(Some(&last.id)).len())),
                    None => {
                        let level = structure
                            .section(&id)
                            .and_then(|s| levels.children(Some(&s.level)).into_iter().next())
                            .map_or_else(|| levels.chapter_level().id.clone(), |l| l.id.clone());
                        return self.create_section_now(&level, None, Some(id), Some((Kind::Scene, choice)), window, cx);
                    }
                }
            }
            _ => None,
        };
        let place = place.filter(|(id, _)| holds_leaves(id)).or_else(|| {
            structure
                .sections
                .iter()
                .rfind(|s| holds_leaves(&s.id))
                .map(|s| (s.id.clone(), structure.direct_children(Some(&s.id)).len()))
        });
        if let Some((chapter, index)) = place {
            let title = explicit_title.unwrap_or_else(|| longhand_core::scene::UNTITLED.to_owned());
            let result = self.project.create_scene_from_template_titled(&chapter, index, &title, choice);
            self.created_scene(result, window, cx);
        } else {
            let level = levels.chapter_level().id.clone();
            self.create_section_now(&level, None, None, Some((Kind::Scene, choice)), window, cx);
        }
    }

    pub(super) fn on_rename(&mut self, _: &RenameItem, window: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                let Some(scene) = self.project.scene(&id) else { return };
                let meta = self.pending_meta.get(&id).unwrap_or(scene.meta());
                let title = crate::scene_title::field_text(&meta.title).to_owned();
                let word = self
                    .project
                    .scene_level(&id)
                    .map_or_else(|| "scene".to_owned(), |l| l.lower());
                self.prompt(format!("Rename {word}"), "Title (optional)", title, "Rename", move |this, title, _, cx| {
                    this.save_now(cx);
                    this.project.rename_scene(&id, crate::scene_title::stored(&title)).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Section(id)) => self.rename_section(id, window, cx),
            Some(BinderRef::Entity(id)) => self.rename_entity(id, window, cx),
            Some(BinderRef::EntityType(id)) => {
                // The type editor has the name fields.
                self.open_entity_type(id, true, window, cx);
            }
            Some(BinderRef::Event(id)) => self.rename_record(RecordKind::Event, id, window, cx),
            Some(BinderRef::Fact(id)) => self.rename_record(RecordKind::Fact, id, window, cx),
            Some(BinderRef::FactGroup(id)) => {
                let Some(current) = self.project.fact_group(&id).map(|g| g.name.clone()) else { return };
                self.prompt("Rename fact group", "Group name", current, "Rename", move |this, name, _, cx| {
                    let mut group = this
                        .project
                        .fact_group(&id)
                        .cloned()
                        .ok_or_else(|| format!("no fact group {id}"))?;
                    group.name = name.trim().to_owned();
                    this.project.save_fact_group(group).map_err(|e| e.to_string())?;
                    this.story_changed(cx);
                    this.schedule_commit(cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Thread(id)) => self.rename_record(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.rename_calendar(id, window, cx),
            Some(BinderRef::Note(path) | BinderRef::NoteFolder(path)) => self.rename_note(path, window, cx),
            _ => {}
        }
    }

    pub(super) fn on_change_id(&mut self, _: &ChangeItemId, window: &mut Window, cx: &mut Context<Self>) {
        let parse = |s: &str| Slug::new(s.trim()).map_err(|e| e.to_string());
        match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                let detail = "Scene ID (lowercase letters, digits and hyphens; also the file name)";
                self.prompt("Change scene ID", detail, id.to_string(), "Change ID", move |this, new, _, cx| {
                    let new = parse(&new)?;
                    this.change_scene_id(&id, &new, cx).map_err(|e| e.to_string())
                }, window, cx);
            }
            Some(BinderRef::Section(id)) => self.change_section_id(id, window, cx),
            Some(BinderRef::Entity(id)) => self.change_entity_id(id, window, cx),
            Some(BinderRef::Event(id)) => self.change_record_id(RecordKind::Event, id, window, cx),
            Some(BinderRef::Fact(id)) => self.change_record_id(RecordKind::Fact, id, window, cx),
            Some(BinderRef::FactGroup(id)) => {
                let detail = "Fact group ID (lowercase letters, digits and hyphens; also the file name)";
                self.prompt("Change fact group ID", detail, id.to_string(), "Change ID", move |this, new, _, cx| {
                    let new = parse(&new)?;
                    this.project.change_fact_group_id(&id, &new).map_err(|e| e.to_string())?;
                    this.story_changed(cx);
                    this.schedule_commit(cx);
                    this.select_in_binder(&BinderRef::FactGroup(new), cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Thread(id)) => self.change_record_id(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.change_calendar_id(id, window, cx),
            _ => {}
        }
    }

    pub(super) fn change_scene_id(&mut self, id: &Slug, new: &Slug, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        self.before_rename(cx)?;
        self.project.change_scene_id(id, new)?;
        if let Some(open) = &mut self.pane.open
            && open.target == BinderRef::Scene(id.clone())
        {
            open.target = BinderRef::Scene(new.clone());
        }
        self.documents_moved(|item| (item == &BinderRef::Scene(id.clone())).then(|| BinderRef::Scene(new.clone())));
        self.inspector_dirty = true;
        self.persist_ui_state(cx);
        self.structure_changed(cx);
        self.select_in_binder(&BinderRef::Scene(new.clone()), cx);
        self.commit_id_change(id, &BinderRef::Scene(new.clone()), cx);
        Ok(())
    }

    pub(super) fn on_move_up(&mut self, _: &MoveItemUp, window: &mut Window, cx: &mut Context<Self>) {
        self.step(true, window, cx);
    }

    pub(super) fn on_move_down(&mut self, _: &MoveItemDown, window: &mut Window, cx: &mut Context<Self>) {
        self.step(false, window, cx);
    }

    fn step(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.target(cx) else { return };
        let mut order = self.project.structure.clone();
        let moved = if let BinderRef::Scene(id) = &item {
            order.step_scene(id, up, self.project.levels())
        } else if let BinderRef::Section(id) = &item {
            order.step_section(id, up, self.project.levels())
        } else {
            return;
        };
        if moved {
            self.preview_move(&item, Ok(order), window, cx);
        }
    }

    pub(super) fn on_delete(&mut self, _: &DeleteItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.target(cx).filter(|item| self.can_delete(item)) {
            self.ask_to_delete(item, window, cx);
        }
    }

    /// All binder deletions offer the same way back. Keep the target in the
    /// callback because the selection can change while the dialog is open.
    pub(super) fn confirm_delete(
        title: String,
        description: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        delete: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + Clone + 'static,
    ) {
        let this = cx.entity().downgrade();
        let description = format!("{description} Use Undo in the status bar to restore it.");
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, delete) = (this.clone(), delete.clone());
            alert
                .confirm()
                .title(title.clone())
                .description(description.clone())
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    // Return focus immediately so Ctrl+Z works even during
                    // the dialog's exit animation. Don't close it twice.
                    window.close_dialog(cx);
                    this.update(cx, |ws, cx| delete(ws, window, cx)).ok(); // gone with its window
                    false
                })
        });
    }

    /// Ask whether to delete `item`, then delete it. If it has edits that
    /// can't be saved, which the history wouldn't have, ask about those first.
    pub(super) fn ask_to_delete(&mut self, item: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_to_delete(&item, cx) {
            let this = cx.entity().downgrade();
            // Once the dialog that asks has closed: closing it closes
            // whichever is on top.
            let then = move |window: &mut Window, cx: &mut App| {
                window.defer(cx, move |window, cx| {
                    this.update(cx, |this, cx| this.ask_to_delete(item, window, cx)).ok();
                });
            };
            return self.ask_to_leave(then, window, cx);
        }
        match item {
            BinderRef::Scene(id) => {
                let live_prose = match self.pane.open.as_ref().map(|open| (&open.target, &open.doc)) {
                    Some((BinderRef::Scene(open), Doc::Scene(editor))) if open == &id => Some(editor.read(cx).text(cx)),
                    _ => None,
                };
                if self.project.is_blank_scene(&id, self.pending_meta.get(&id), live_prose.as_deref()) {
                    return self.delete_scene(&id, cx);
                }
                let title = format!("Delete the scene “{}”?", self.scene_label(&id));
                let detail = "Longhand saves the scene and its annotations in project history before removing them.";
                Self::confirm_delete(title, detail, window, cx, move |ws, _, cx| ws.delete_scene(&id, cx));
            }
            BinderRef::Section(id) => {
                if self.project.is_blank_section(&id) {
                    return self.delete_section_now(&id, cx);
                }
                self.ask_to_delete_section(id, window, cx);
            }
            BinderRef::Entity(id) => self.delete_entity(id, window, cx),
            BinderRef::EntityType(id) => self.delete_entity_type(id, window, cx),
            BinderRef::Event(id) => self.delete_record(RecordKind::Event, id, window, cx),
            BinderRef::Fact(id) => self.delete_record(RecordKind::Fact, id, window, cx),
            BinderRef::Thread(id) => self.delete_record(RecordKind::Thread, id, window, cx),
            BinderRef::Calendar(id) => self.delete_calendar(id, window, cx),
            BinderRef::Finding(id) => self.ask_to_delete_finding(id, window, cx),
            BinderRef::Note(path) | BinderRef::NoteFolder(path) => self.ask_to_delete_note(path, window, cx),
            BinderRef::FactGroup(id) => self.delete_fact_group(id, window, cx),
            // Nothing that can be deleted.
            BinderRef::Research(_) | BinderRef::ResearchFolder(_) | BinderRef::Editorial(_)
            | BinderRef::FactType(_) | BinderRef::FactEntity(_)
            | BinderRef::Group(_) | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::Import => {}
        }
    }

    pub(super) fn delete_scene(&mut self, id: &Slug, cx: &mut Context<Self>) {
        // Commit first, so the scene can be restored from history.
        let Some(change) = self.commit_before_deleting(&BinderRef::Scene(id.clone()), cx) else { return };
        if self.open_scene_id() == Some(id) {
            self.close_open(cx);
        }
        match self.project.delete_scene(id) {
            Ok(()) => {
                self.structure_changed(cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// After any change to the manuscript's structure or titles.
    pub(super) fn structure_changed(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.refresh_sheet_targets(cx);
        // The chapter being read is gone.
        if let Some(section @ BinderRef::Section(_)) = self.pane.target()
            && !self.exists(section)
        {
            self.close_open(cx);
        }
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
        self.refresh_open_view(cx);
        self.refresh_progress(cx);
        self.schedule_commit(cx);
    }
}
