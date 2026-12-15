//! Structure actions on the binder's selection: new scenes and chapters,
//! renaming, changing IDs, moving and deleting.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::RecordKind;

use super::{ChangeItemId, DeleteItem, MoveItemDown, MoveItemUp, NewChapter, NewScene, RenameItem, Workspace};
use crate::binder::BinderRef;

impl Workspace {
    pub(super) fn on_new_scene(&mut self, _: &NewScene, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        // After the selected scene, at the end of the selected chapter, or at
        // the end of the manuscript.
        let place = match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                structure.position(&id).and_then(|(c, s)| Some((structure.chapters.get(c)?.id.clone(), s + 1)))
            }
            Some(BinderRef::Chapter(id)) => structure.chapter(&id).map(|c| (id.clone(), c.scenes.len())),
            _ => None,
        };
        let place = place.or_else(|| structure.chapters.last().map(|c| (c.id.clone(), c.scenes.len())));
        let (chapter, index) = match place {
            Some(place) => place,
            None => match self.project.create_chapter("Chapter 1") {
                Ok(id) => (id, 0),
                Err(e) => return self.report_error(e, cx),
            },
        };
        match self.project.create_scene_at(&chapter, index, "Untitled scene") {
            Ok(id) => {
                self.structure_changed(cx);
                self.open_scene(id, true, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn on_new_chapter(&mut self, _: &NewChapter, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        let after = match self.target(cx) {
            Some(BinderRef::Scene(id)) => structure.position(&id).map(|(c, _)| c),
            Some(BinderRef::Chapter(id)) => structure.chapter_index(&id),
            _ => None,
        };
        let index = after.map_or(structure.chapters.len(), |c| c + 1);
        let title = format!("Chapter {}", structure.chapters.len() + 1);
        let created = self
            .project
            .create_chapter_at(index, &title)
            .and_then(|chapter| self.project.create_scene(&chapter, "Untitled scene"));
        match created {
            Ok(scene) => {
                self.structure_changed(cx);
                self.open_scene(scene, true, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn on_rename(&mut self, _: &RenameItem, window: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                let Some(title) = self.project.scene(&id).map(|s| s.meta().title.clone()) else { return };
                self.prompt("Rename scene", "Title", title, "Rename", move |this, title, _, cx| {
                    this.save_now(cx);
                    this.project.rename_scene(&id, &title).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Chapter(id)) => {
                let Some(title) = self.project.structure.chapter(&id).map(|c| c.title.clone()) else { return };
                self.prompt("Rename chapter", "Title", title, "Rename", move |this, title, _, cx| {
                    this.project.rename_chapter(&id, &title).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Entity(id)) => self.rename_entity(id, window, cx),
            Some(BinderRef::EntityType(id) | BinderRef::EntityGroup { kind: id, .. }) => {
                // The type editor has the name fields.
                self.open_entity_type(id, true, window, cx);
            }
            Some(BinderRef::Event(id)) => self.rename_record(RecordKind::Event, id, window, cx),
            Some(BinderRef::Fact(id)) => self.rename_record(RecordKind::Fact, id, window, cx),
            Some(BinderRef::Thread(id)) => self.rename_record(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.rename_calendar(id, window, cx),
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
            Some(BinderRef::Chapter(id)) => {
                let detail = "Chapter ID (lowercase letters, digits and hyphens)";
                self.prompt("Change chapter ID", detail, id.to_string(), "Change ID", move |this, new, _, cx| {
                    let new = parse(&new)?;
                    this.project.change_chapter_id(&id, &new).map_err(|e| e.to_string())?;
                    this.structure_changed(cx);
                    this.select_in_binder(&BinderRef::Chapter(new), cx);
                    Ok(())
                }, window, cx);
            }
            Some(BinderRef::Entity(id)) => self.change_entity_id(id, window, cx),
            Some(BinderRef::EntityType(id)) => self.change_entity_type_id(id, window, cx),
            Some(BinderRef::Event(id)) => self.change_record_id(RecordKind::Event, id, window, cx),
            Some(BinderRef::Fact(id)) => self.change_record_id(RecordKind::Fact, id, window, cx),
            Some(BinderRef::Thread(id)) => self.change_record_id(RecordKind::Thread, id, window, cx),
            Some(BinderRef::Calendar(id)) => self.change_calendar_id(id, window, cx),
            _ => {}
        }
    }

    pub(super) fn change_scene_id(&mut self, id: &Slug, new: &Slug, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        self.save_now(cx);
        self.project.change_scene_id(id, new)?;
        if let Some(open) = &mut self.open
            && open.target == BinderRef::Scene(id.clone())
        {
            open.target = BinderRef::Scene(new.clone());
        }
        self.inspector_dirty = true;
        self.persist_ui_state(cx);
        self.structure_changed(cx);
        self.select_in_binder(&BinderRef::Scene(new.clone()), cx);
        Ok(())
    }

    pub(super) fn on_move_up(&mut self, _: &MoveItemUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step(true, cx);
    }

    pub(super) fn on_move_down(&mut self, _: &MoveItemDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step(false, cx);
    }

    pub(super) fn step(&mut self, up: bool, cx: &mut Context<Self>) {
        let moved = match self.target(cx) {
            Some(BinderRef::Scene(id)) => self.project.step_scene(&id, up),
            Some(BinderRef::Chapter(id)) => self.project.step_chapter(&id, up),
            _ => return,
        };
        match moved {
            Ok(true) => self.structure_changed(cx),
            Ok(false) => {}
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn on_delete(&mut self, _: &DeleteItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.target(cx) {
            self.ask_to_delete(item, window, cx);
        }
    }

    /// Ask whether to delete `item`, then delete it. If it has edits that
    /// can't be saved, which the history wouldn't have, ask about those first.
    pub(super) fn ask_to_delete(&mut self, item: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        if !self.save_to_delete(&item, cx) {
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
                let title = self.project.scene(&id).map(|s| s.meta().title.clone()).unwrap_or_else(|| id.to_string());
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, id) = (this.clone(), id.clone());
                    alert
                        .confirm()
                        .title(format!("Delete the scene “{title}”?"))
                        .description(
                            "Its file is removed from the project folder. A snapshot is committed first, \
                             so the scene stays in the project's history and can be restored.",
                        )
                        .ok_text("Delete")
                        .on_ok(move |_, _, cx| {
                            this.update(cx, |this, cx| this.delete_scene(&id, cx)).ok();
                            true
                        })
                });
            }
            BinderRef::Chapter(id) => {
                let Some(chapter) = self.project.structure.chapter(&id) else { return };
                let (title, scenes) = (chapter.title.clone(), chapter.scenes.len());
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, id) = (this.clone(), id.clone());
                    let description = match scenes {
                        0 => "The chapter is empty.".to_owned(),
                        1 => "Its scene is kept, under “Unplaced scenes”.".to_owned(),
                        n => format!("Its {n} scenes are kept, under “Unplaced scenes”."),
                    };
                    alert
                        .confirm()
                        .title(format!("Delete the chapter “{title}”?"))
                        .description(description)
                        .ok_text("Delete")
                        .on_ok(move |_, _, cx| {
                            this.update(cx, |this, cx| match this.project.delete_chapter(&id) {
                                Ok(_) => this.structure_changed(cx),
                                Err(e) => this.report_error(e, cx),
                            })
                            .ok();
                            true
                        })
                });
            }
            BinderRef::Entity(id) => self.delete_entity(id, window, cx),
            BinderRef::EntityType(id) => self.delete_entity_type(id, window, cx),
            BinderRef::Event(id) => self.delete_record(RecordKind::Event, id, window, cx),
            BinderRef::Fact(id) => self.delete_record(RecordKind::Fact, id, window, cx),
            BinderRef::Thread(id) => self.delete_record(RecordKind::Thread, id, window, cx),
            BinderRef::Calendar(id) => self.delete_calendar(id, window, cx),
            BinderRef::Finding(id) => self.ask_to_delete_finding(id, window, cx),
            // Nothing that can be deleted.
            BinderRef::Group(_) | BinderRef::EntityGroup { .. } | BinderRef::Story | BinderRef::View(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::Import => {}
        }
    }

    pub(super) fn delete_scene(&mut self, id: &Slug, cx: &mut Context<Self>) {
        // Commit first, so the scene can be restored from history.
        if !self.commit_before_deleting(&BinderRef::Scene(id.clone()), cx) {
            return;
        }
        if self.open_scene_id() == Some(id) {
            self.close_open(cx);
        }
        match self.project.delete_scene(id) {
            Ok(()) => self.structure_changed(cx),
            Err(e) => self.report_error(e, cx),
        }
    }

    /// After any change to the manuscript's structure or titles.
    pub(super) fn structure_changed(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
        self.refresh_progress(cx);
        self.schedule_commit(cx);
    }
}
