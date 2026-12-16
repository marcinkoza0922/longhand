//! Documents the writer went away from, kept as they left them
//! (`docs/design/editor/README.md#going-back-to-a-document`): going back to a
//! scene, an entity sheet or a note finds its undo history, selection and
//! scroll. The story views are kept by `story_doc`.
//!
//! A document is saved before another replaces it, so a kept editor holds
//! what the project does. Whatever changes the project meanwhile (Replace
//! all, a version restored, an agent, another editor) doesn't have to know
//! about kept editors: one is compared with the project when it is shown
//! again ([`Workspace::resume`]), and dropped if its text or fields differ.
//! The document is then opened anew, at the cursor it was left at. That
//! cursor is also in the UI state, for the next time the app starts.

use std::collections::BTreeMap;

use gpui_kit::*;

use super::doc::NoteDoc;
use super::save::same_type;
use super::{Doc, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::editor::SceneEditor;

/// How many editors are kept; the ones left longest ago go first.
pub(super) const MAX_KEPT: usize = 20;

#[derive(Default)]
pub(super) struct Kept {
    /// The last one left is at the end.
    docs: Vec<OpenDoc>,
    /// Where the cursor was in each document with prose, by binder id. One
    /// at the start isn't listed.
    cursors: BTreeMap<String, usize>,
}

impl Kept {
    pub(super) fn new(cursors: BTreeMap<String, usize>) -> Self {
        Self { docs: Vec::new(), cursors }
    }

    /// Where the cursor was in `item`, if it isn't the start.
    fn cursor(&self, item: &BinderRef) -> Option<usize> {
        self.cursors.get(item.id().as_ref()).copied()
    }

    fn set_cursor(&mut self, item: &BinderRef, cursor: usize) {
        let id = item.id().to_string();
        if cursor == 0 {
            self.cursors.remove(&id);
        } else {
            self.cursors.insert(id, cursor);
        }
    }

    /// Documents that were moved or got another id are elsewhere now: `moved`
    /// says where. Their editors are dropped, since a sheet knows its id.
    pub(super) fn follow(&mut self, moved: impl Fn(&BinderRef) -> Option<BinderRef>) {
        self.docs.retain(|open| moved(&open.target).is_none());
        let cursors = std::mem::take(&mut self.cursors);
        self.cursors = (cursors.into_iter())
            .map(|(id, cursor)| {
                let new = BinderRef::parse(&id).as_ref().and_then(&moved);
                (new.map_or(id, |new| new.id().to_string()), cursor)
            })
            .collect();
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.docs.len()
    }
}

impl Workspace {
    /// Keep a document that another replaced.
    pub(super) fn keep_left(&mut self, open: OpenDoc, cx: &App) {
        if let Some(editor) = open.prose(cx) {
            self.kept.set_cursor(&open.target, editor.read(cx).cursor(cx));
            self.kept.docs.push(open);
            if self.kept.docs.len() > MAX_KEPT {
                self.kept.docs.remove(0);
            }
        } else {
            self.story_doc.keep(open);
        }
    }

    /// The cursors to write in the UI state: the open document's as it is now.
    pub(super) fn kept_cursors(&self, cx: &App) -> BTreeMap<String, usize> {
        let mut cursors = self.kept.cursors.clone();
        if let Some(open) = &self.open
            && let Some(editor) = open.prose(cx)
        {
            let cursor = editor.read(cx).cursor(cx);
            let id = open.target.id().to_string();
            if cursor == 0 {
                cursors.remove(&id)
            } else {
                cursors.insert(id, cursor)
            };
        }
        cursors
    }

    /// Put the cursor of a document opened anew where the writer left it.
    pub(super) fn restore_cursor(
        &self,
        item: &BinderRef,
        editor: &Entity<SceneEditor>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(cursor) = self.kept.cursor(item) {
            editor.update(cx, |editor, cx| editor.set_cursor(cursor, window, cx));
        }
    }

    /// Forget documents that are gone, so that a new one with the same id
    /// doesn't get an old one's undo history.
    pub(super) fn prune_kept(&mut self) {
        let mut kept = std::mem::take(&mut self.kept);
        kept.docs.retain(|open| self.exists(&open.target));
        kept.cursors.retain(|id, _| BinderRef::parse(id).is_some_and(|item| self.exists(&item)));
        self.kept = kept;
    }

    /// Show `item` again as the writer left it: `false` if it wasn't kept, or
    /// isn't what the project has any more. The open document must be saved
    /// ([`Self::may_open`]).
    pub(super) fn resume(
        &mut self,
        item: &BinderRef,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(ix) = self.kept.docs.iter().position(|open| &open.target == item) else { return false };
        let open = self.kept.docs.remove(ix);
        if !self.is_current(&open, cx) {
            return false;
        }
        let Some(body) = open.prose(cx) else { return false };
        let view = self.view_for(item);
        body.update(cx, |body, cx| body.resume(view, cx));
        // What may have changed around the text since.
        match &open.doc {
            Doc::Scene(editor) => self.refresh_scene_editor(item, editor, cx),
            Doc::Entity(sheet) => {
                let links = self.links(Some(sheet.read(cx).id().clone()));
                let provenance = self.project.entity(sheet.read(cx).id()).map(|e| e.meta().provenance);
                let cards = self.cards.clone();
                sheet.update(cx, |sheet, cx| {
                    sheet.set_cards(cards, cx);
                    if let Some(provenance) = provenance {
                        sheet.set_provenance(provenance, cx);
                    }
                });
                body.update(cx, |body, cx| body.set_links(Some(links), cx));
            }
            Doc::Note(note) => self.update_note_links(note, cx),
            Doc::Type(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Threads(_)
            | Doc::Findings(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
            | Doc::Import(_) => {}
        }
        let checker = self.checker.clone();
        body.update(cx, |body, cx| {
            body.set_checker(checker, cx);
            if focus {
                body.focus(window, cx);
            }
        });
        self.set_open(open, cx);
        true
    }

    /// Links, annotations and revision passes, as the project has them now.
    fn refresh_scene_editor(&self, item: &BinderRef, editor: &Entity<SceneEditor>, cx: &mut Context<Self>) {
        let links = self.links(None);
        let annotations = if let BinderRef::Scene(id) = item { Some(self.project.annotations(id)) } else { None };
        editor.update(cx, |editor, cx| {
            editor.set_links(Some(links), cx);
            if let Some(annotations) = annotations {
                let text = editor.text(cx);
                if annotations.to_jsonl(&text) != editor.annotations().to_jsonl(&text) {
                    editor.set_annotations(annotations, cx);
                }
            }
        });
        self.configure_revision(editor, cx);
    }

    /// Whether a kept document is still what the project has: its text, and
    /// a sheet's fields and the type its form is made from.
    fn is_current(&self, open: &OpenDoc, cx: &App) -> bool {
        match (&open.target, &open.doc) {
            (BinderRef::Scene(id), Doc::Scene(editor)) => {
                self.project.scene(id).is_some_and(|scene| scene.prose() == editor.read(cx).text(cx))
            }
            (BinderRef::Entity(id), Doc::Entity(sheet)) => {
                let Some(entity) = self.project.entity(id) else { return false };
                let sheet = sheet.read(cx);
                let mut meta = sheet.meta(cx);
                // Not the writer's to edit in the form; the project's are used.
                meta.provenance = entity.meta().provenance;
                meta.source_hashes = entity.meta().source_hashes.clone();
                let same_form = match (sheet.entity_type(), self.project.entity_type(&meta.kind)) {
                    (Some(a), Some(b)) => same_type(a, b),
                    (None, None) => true,
                    (Some(_), None) | (None, Some(_)) => false,
                };
                same_form && &meta == entity.meta() && entity.prose() == sheet.prose(cx)
            }
            (BinderRef::Note(path), Doc::Note(doc)) => {
                let Some(note) = self.project.note(path) else { return false };
                let (fields, prose) = doc.content(cx);
                let same_form = match doc {
                    NoteDoc::Text(_) => true,
                    NoteDoc::Fields { sheet, meta } => match (sheet.read(cx).entity_type(), self.note_type(meta)) {
                        (Some(a), Some(b)) => same_type(a, &b),
                        (None, None) => true,
                        (Some(_), None) | (None, Some(_)) => false,
                    },
                };
                same_form && note.meta() == fields.as_ref() && note.prose() == prose
            }
            _ => false,
        }
    }
}
