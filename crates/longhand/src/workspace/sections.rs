//! Create, rename, move and delete manuscript items in the binder.

use gpui_kit::*;
use longhand_core::Slug;

use super::{MoveNote, MoveTo, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

impl Workspace {
    /// Copy a document's prose and metadata immediately after the original.
    pub(super) fn duplicate_document(&mut self, document_id: &Slug, cx: &mut Context<Self>) {
        self.save_now(cx);
        let Some(orig) = self.project.document(document_id) else { return };
        let orig_meta = orig.meta().clone();
        let prose = orig.prose().to_owned();
        let structure = &self.project.structure;
        let levels = self.project.levels();
        let Some(sec) = structure.section_of(document_id) else { return };
        let (parent, at) = if sec.is_file(levels) {
            let parent = sec.parent.clone();
            let children = structure.direct_children(parent.as_ref());
            let pos = structure
                .section_index(&sec.id)
                .and_then(|ix| children.iter().position(|c| *c == ix))
                .map_or(children.len(), |p| p + 1);
            (parent, pos)
        } else {
            let pos = sec.scenes.iter().position(|id| id == document_id).map_or(sec.scenes.len(), |p| p + 1);
            (Some(sec.id.clone()), pos)
        };
        let copy_title = if orig_meta.title == longhand_core::scene::UNTITLED {
            orig_meta.title.clone()
        } else {
            format!("{} (copy)", orig_meta.title)
        };
        let role = if sec.is_file(levels) { sec.role(levels) } else { longhand_core::structure::SectionRole::Scene };
        let navigation = sec.is_file(levels).then_some((sec.opening, sec.show_in_contents));
        let created = self.project.create_document(role, &copy_title, parent.as_ref(), Some(at), &prose, |_| {});
        match created {
            Ok(new_id) => {
                let mut meta = orig_meta;
                meta.id = new_id.clone();
                meta.title = copy_title;
                if let Some((opening, show)) = navigation
                    && let Some(id) = self.project.structure.section_of(&new_id).map(|s| s.id.clone())
                    && let Err(error) = self.project.set_navigation(&id, opening, show)
                {
                    self.report_error(error, cx);
                }
                if let Err(e) = self.project.set_document_meta(meta) {
                    self.report_error(e, cx);
                }
                self.structure_changed(cx);
                self.reveal_created_document(&new_id, cx);
                self.schedule_commit(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }
    /// The section the selection is in, or is.
    pub(super) fn target_section(&self, cx: &App) -> Option<Slug> {
        let target = self.target(cx)?;
        if let BinderRef::Document(id) = &target {
            return self.project.structure.section_of(id).map(|s| s.id.clone());
        }
        if let BinderRef::Section(id) = target { Some(id) } else { None }
    }

    pub(super) fn reveal_new_folder(&mut self, id: Slug, parent: Option<&Slug>, window: &mut Window, cx: &mut Context<Self>) {
        let item = BinderRef::Section(id.clone());
        if let Some(doc) = self.manuscript().filter(|doc| doc.is_corkboard_or_outline()).cloned() {
            let scope = match self.pane.target() {
                Some(BinderRef::Section(id)) => Some(id),
                _ => None,
            };
            if parent != scope || self.planning.filters.active() {
                self.show_in_folder(&crate::manuscript::ItemRef::Section(id), window, cx);
                return;
            }
            doc.reveal_section(&id, cx);
        }
        self.select_in_binder(&item, cx);
    }

    pub(super) fn created_document(&mut self, result: longhand_core::Result<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        match result {
            Ok(document_id) => {
                self.structure_changed(cx);
                if let Some(doc) = self.manuscript().filter(|doc| doc.is_corkboard_or_outline())
                    && !doc.shows(&document_id, cx)
                {
                    self.show_in_folder(&crate::manuscript::ItemRef::Document(document_id.clone()), window, cx);
                }
                if !self.show_new_document(&document_id, window, cx) {
                    self.open_document(document_id, true, window, cx);
                }
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Lowercase item label for use inside a sentence.
    fn level_word(&self, id: &Slug) -> String {
        self.project.structure.section(id).map_or_else(String::new, |s| self.project.level_name(s).to_lowercase())
    }

    pub(super) fn rename_section(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(title) = self.project.structure.section(&id).map(|s| s.title.clone()) else { return };
        let heading = format!("Rename {}", self.level_word(&id));
        self.prompt(heading, "Title", title, "Rename", move |this, title, _, cx| {
            this.project.rename_section(&id, &title).map_err(|e| e.to_string())?;
            this.structure_changed(cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn change_section_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let heading = format!("Change {} ID", self.level_word(&id));
        let detail = "ID in structure.toml (lowercase letters, digits and hyphens)";
        self.prompt(
            heading,
            detail,
            id.to_string(),
            "Change ID",
            move |this, new, _, cx| {
                let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
                this.save_both(cx)?;
                this.project.change_section_id(&id, &new).map_err(|e| e.to_string())?;
                if this.writing.progress.book.as_ref() == Some(&id) {
                    this.writing.progress.book = Some(new.clone());
                }
                let moved = |item: &BinderRef| {
                    (item == &BinderRef::Section(id.clone())).then(|| BinderRef::Section(new.clone()))
                };
                if let Some(open) = &mut this.pane.open
                    && let Some(target) = moved(&open.target)
                {
                    open.target = target;
                }
                this.documents_moved(moved);
                this.structure_changed(cx);
                this.select_in_binder(&BinderRef::Section(new), cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    /// Ask whether to delete a section, saying what becomes of what it holds.
    pub(super) fn ask_to_delete_section(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        let (Some(section), Some(inside)) = (structure.section(&id), structure.subtree(&id)) else { return };
        let word = self.level_word(&id);
        let scenes = match section.scenes.len() {
            0 => None,
            1 => Some("Its scene is kept, under “Unplaced scenes”.".to_owned()),
            n => Some(format!("Its {n} scenes are kept, under “Unplaced scenes”.")),
        };
        let held = match inside.len().saturating_sub(1) {
            0 => None,
            1 => Some("The section in it is kept, in its place in the order.".to_owned()),
            n => Some(format!("The {n} sections in it are kept, in their places in the order.")),
        };
        let mut description = match (held, scenes) {
            (None, None) => format!("The {word} is empty."),
            (held, scenes) => held.into_iter().chain(scenes).collect::<Vec<_>>().join(" "),
        };
        if self.project.manuscript(&id).is_some() {
            let mut after = structure.clone();
            if let Err(e) = after.delete_section(&id, self.project.levels()) {
                return self.report_error(e, cx);
            }
            if let Some(child) = structure.sections.get(inside.start + 1).filter(|s| s.parent.as_ref() == Some(&id))
                && let Some(book) = after.manuscript_of(&child.id, self.project.levels())
            {
                description.push_str(&format!(" Its contents will join “{}”.", book.title));
            }
            if self.project.book_settings(Some(&id)).is_some() {
                description.push_str(" Its manuscript settings will be removed.");
            }
        }
        let heading = format!("Delete the {word} “{}”?", section.title);
        Self::confirm_delete(heading, &description, window, cx, move |ws, _, cx| {
            ws.delete_section_now(&id, cx);
        });
    }

    pub(super) fn delete_section_now(&mut self, id: &Slug, cx: &mut Context<Self>) {
        let Some(change) = self.commit_before_deleting(&BinderRef::Section(id.clone()), cx) else { return };
        match self.project.delete_section(id) {
            Ok(_) => {
                self.structure_changed(cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Move to… offers the valid destinations for the entire selected subtree.
    pub(super) fn on_move_to(&mut self, _: &MoveTo, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        let (title, places, current) = match self.target(cx) {
            Some(BinderRef::Document(id)) => {
                let levels = self.project.levels();
                let leaf_sec = structure.section_of(&id).filter(|s| s.is_file(levels));
                let places = match leaf_sec {
                    Some(sec) => structure.section_places(&sec.id, levels),
                    None => structure
                        .sections
                        .iter()
                        .filter(|s| structure.check_parent(Some(&s.id), longhand_core::structure::SectionRole::Scene, levels).is_ok())
                        .map(|s| Some(s.id.clone()))
                        .collect(),
                };
                let current = leaf_sec.map(|s| s.parent.clone()).or_else(|| self.project.document_parent(&id).map(|s| Some(s.id.clone())));
                (self.document_title(&id), places, current)
            }
            Some(BinderRef::Section(id)) => {
                let Some(section) = structure.section(&id) else { return };
                let around = structure.ancestors(&id).last().map(|s| s.id.clone());
                (section.title.clone(), structure.section_places(&id, self.project.levels()), Some(around))
            }
            Some(BinderRef::Note(_) | BinderRef::NoteFolder(_)) => return self.on_move_note(&MoveNote, window, cx),
            _ => return self.report("Select a scene, a section of the manuscript or a note to move.".into(), cx),
        };
        if places.iter().all(|place| Some(place) == current.as_ref()) {
            return self.report(format!("There is nowhere else to move “{title}” to.").into(), cx);
        }
        let items = places.iter().map(|place| {
            let here = Some(place) == current.as_ref();
            let Some(id) = place else {
                let item = PickerItem::new("On its own, in no other section");
                return if here { item.detail("where it is now") } else { item };
            };
            let path = self.project.section_path(id);
            let detail = [path.as_str(), if here { "where it is now" } else { "" }];
            let detail = detail.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            PickerItem::new(self.title_of(&BinderRef::Section(id.clone())).unwrap_or_default()).detail(detail)
        });
        let items = items.collect();
        let Some(moving) = self.target(cx) else { return };
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Move “{title}” to…"),
            items,
            move |ix, window, cx| {
                let Some(place) = places.get(ix) else { return };
                this.update(cx, |ws, cx| ws.move_into(&moving, place.as_ref(), window, cx)).ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Move a document or folder to the end of the destination folder or root.
    pub(super) fn move_into(
        &mut self,
        moving: &BinderRef,
        into: Option<&Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let proposed = match (moving, into) {
            (BinderRef::Document(document_id), Some(into)) => {
                let end = self.project.structure.direct_children(Some(into)).len();
                self.project.plan_document_placement(document_id, Some((into, end)))
            }
            (BinderRef::Document(document_id), None) => {
                let Some(sec_id) = self
                    .project
                    .structure
                    .section_of(document_id)
                    .filter(|s| s.is_file(self.project.levels()))
                    .map(|s| s.id.clone())
                else {
                    return;
                };
                let mut order = self.project.structure.clone();
                order.move_section(&sec_id, None, self.project.levels()).map(|()| order)
            }
            (BinderRef::Section(section), into) => {
                let mut order = self.project.structure.clone();
                order.move_section(section, into, self.project.levels()).map(|()| order)
            }
            _ => return,
        };
        self.preview_move(moving, proposed, window, cx);
    }
}
