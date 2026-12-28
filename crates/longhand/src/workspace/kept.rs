//! Documents the writer went away from, kept as they left them
//! (`docs/design/editor/README.md#going-back-to-a-document`): going back to a
//! scene, an entity sheet or a note finds its undo history, selection and
//! scroll. The views of Story and the Manuscript are kept by `views`.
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
use longhand_core::num::LossyFrom as _;
use longhand_core::story::{Event, Fact, Thread};

use super::doc::NoteDoc;
use super::{Doc, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::editor::SceneEditor;
use crate::story::AnyRecord;

/// How many editors are kept; the ones left longest ago go first.
pub(super) const MAX_KEPT: usize = 20;

#[derive(Default)]
pub(super) struct Kept {
    /// The last one left is at the end.
    docs: Vec<OpenDoc>,
    /// Where the cursor was in each document with prose, by binder id. One
    /// at the start isn't listed.
    cursors: BTreeMap<String, usize>,
    /// Exact vertical scroll offset (`<= 0.0`) in each document with prose.
    scrolls: BTreeMap<String, f32>,
}

impl Kept {
    pub(super) fn new(cursors: BTreeMap<String, usize>, scrolls: BTreeMap<String, f32>) -> Self {
        Self { docs: Vec::new(), cursors, scrolls }
    }

    /// Where the cursor was in `item`, if it isn't the start.
    fn cursor(&self, item: &BinderRef) -> Option<usize> {
        self.cursors.get(item.id().as_ref()).copied()
    }

    /// Saved vertical scroll offset for `item`, if scrolled away from the top.
    fn scroll(&self, item: &BinderRef) -> Option<f64> {
        self.scrolls
            .get(item.id().as_ref())
            .copied()
            .filter(|y| y.is_finite() && *y < -0.5)
            .map(f64::from)
    }

    fn set_cursor(&mut self, item: &BinderRef, cursor: usize) {
        let id = item.id().to_string();
        if cursor == 0 {
            self.cursors.remove(&id);
        } else {
            self.cursors.insert(id, cursor);
        }
    }

    fn set_scroll(&mut self, item: &BinderRef, y: f64) {
        let id = item.id().to_string();
        if !y.is_finite() || y >= -0.5 {
            self.scrolls.remove(&id);
        } else {
            self.scrolls.insert(id, f32::lossy_from(y));
        }
    }

    fn keep(&mut self, open: OpenDoc) {
        self.docs.push(open);
        if self.docs.len() > MAX_KEPT {
            self.docs.remove(0);
        }
    }

    /// The document as the writer left it, if it was open before.
    pub(super) fn take(&mut self, item: &BinderRef) -> Option<OpenDoc> {
        let ix = self.docs.iter().position(|open| &open.target == item)?;
        Some(self.docs.remove(ix))
    }

    /// Documents that were moved or got another id are elsewhere now: `moved`
    /// says where. Their editors are dropped, since a sheet knows its id.
    fn follow(&mut self, moved: impl Fn(&BinderRef) -> Option<BinderRef>) {
        self.docs.retain(|open| moved(&open.target).is_none());
        let cursors = std::mem::take(&mut self.cursors);
        self.cursors = (cursors.into_iter())
            .map(|(id, cursor)| {
                let new = BinderRef::parse(&id).as_ref().and_then(&moved);
                (new.map_or(id, |new| new.id().to_string()), cursor)
            })
            .collect();
        let scrolls = std::mem::take(&mut self.scrolls);
        self.scrolls = (scrolls.into_iter())
            .map(|(id, scroll)| {
                let new = BinderRef::parse(&id).as_ref().and_then(&moved);
                (new.map_or(id, |new| new.id().to_string()), scroll)
            })
            .collect();
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.docs.len()
    }
}

impl Workspace {
    /// Documents were moved or got another id, and `moved` says what they are
    /// now: what was open before, the places to go back to and the document
    /// beside follow. The open one is its command's to see to.
    pub(super) fn documents_moved(&mut self, moved: impl Fn(&BinderRef) -> Option<BinderRef>) {
        self.web_generation.set(self.web_generation.get() + 1);
        self.kept.follow(&moved);
        self.pane.places.follow(&moved);
        for pane in std::iter::once(&mut self.pane).chain(self.beside.as_deref_mut()) {
            if let Some(page) = pane.reading.as_ref().and_then(&moved) {
                pane.reading = Some(page);
            }
        }
        if let Some(beside) = self.beside.as_deref_mut() {
            beside.places.follow(&moved);
            if let Some(open) = &mut beside.open
                && let Some(target) = moved(&open.target)
            {
                open.target = target;
            }
        }
        self.beside_dirty = true;
    }

    /// Keep a document that another replaced.
    pub(super) fn keep_left(&mut self, open: OpenDoc, cx: &mut App) {
        if let Some(editor) = open.prose(cx) {
            if matches!(open.doc, Doc::Note(_)) {
                editor.update(cx, |body, cx| body.suspend_web(cx));
            }
            let editor = editor.read(cx);
            self.kept.set_cursor(&open.target, editor.cursor(cx));
            self.kept.set_scroll(&open.target, editor.scroll_y(cx));
            self.kept.keep(open);
        } else if matches!(open.target, BinderRef::Section(_)) {
            self.kept.keep(open);
        } else if let BinderRef::View(view) = open.target {
            self.story_doc.views.keep(view, open);
        } else if let BinderRef::Manuscript(view) = open.target {
            self.manuscript_doc.keep(view, open);
        }
    }

    /// The cursors to write in the UI state: the open document's as it is now.
    pub(super) fn kept_cursors(&self, cx: &App) -> BTreeMap<String, usize> {
        let mut cursors = self.kept.cursors.clone();
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            let Some(editor) = open.prose(cx) else { continue };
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

    /// The vertical scroll offsets to write in the UI state.
    pub(super) fn kept_scrolls(&self, cx: &App) -> BTreeMap<String, f32> {
        let mut scrolls = self.kept.scrolls.clone();
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            let Some(editor) = open.prose(cx) else { continue };
            let y = editor.read(cx).scroll_y(cx);
            let id = open.target.id().to_string();
            if !y.is_finite() || y >= -0.5 {
                scrolls.remove(&id);
            } else {
                scrolls.insert(id, f32::lossy_from(y));
            }
        }
        scrolls
    }

    /// Put the cursor and scroll offset of a document opened anew where the
    /// writer left them.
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
        self.restore_scroll(item, editor, cx);
    }

    /// Restore a saved vertical scroll offset, if any.
    pub(super) fn restore_scroll(&self, item: &BinderRef, editor: &Entity<SceneEditor>, cx: &mut App) {
        if let Some(y) = self.kept.scroll(item) {
            editor.update(cx, |editor, cx| editor.set_scroll_y(y, cx));
        }
    }

    /// Forget documents that are gone, so that a new one with the same id
    /// doesn't get an old one's undo history.
    pub(super) fn prune_kept(&mut self) {
        let mut kept = std::mem::take(&mut self.kept);
        kept.docs.retain(|open| self.exists(&open.target));
        kept.cursors.retain(|id, _| BinderRef::parse(id).is_some_and(|item| self.exists(&item)));
        kept.scrolls.retain(|id, _| BinderRef::parse(id).is_some_and(|item| self.exists(&item)));
        self.kept = kept;
    }

    /// Show `item` again as the writer left it: `false` if it wasn't kept, or
    /// isn't what the project has any more. The open document must be saved
    /// ([`Self::may_open`]).
    pub(super) fn resume(
        &mut self,
        item: &BinderRef,
        arrival: &super::open::Arrival,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(open) = self.kept.take(item) else { return false };
        if !self.is_current(&open, cx) {
            return false;
        }
        let Some(body) = open.prose(cx) else { return false };
        body.update(cx, |body, cx| body.resume(cx));
        // A kept sheet can still be in Edit after leaving an unchanged form.
        if let Doc::Entity(sheet) = &open.doc {
            sheet.update(cx, |sheet, cx| sheet.set_view_mode(cx));
        }
        self.set_open(open, cx);
        self.refresh_open_doc(cx);
        self.finish_visit(arrival, window, cx);
        true
    }

    /// Give the open document what may have changed around its own text and
    /// fields while it was out of sight, or in the pane that doesn't lead.
    pub(super) fn refresh_open_doc(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.pane.open else { return };
        match &open.doc {
            Doc::Scene(editor) => self.refresh_scene_editor(&open.target, editor, cx),
            Doc::Entity(sheet) => {
                let links = self.links(Some(sheet.read(cx).id().clone()));
                let provenance = self.project.entity(sheet.read(cx).id()).map(|e| e.meta().provenance);
                let cards = self.cards.clone();
                sheet.update(cx, |sheet, cx| {
                    sheet.set_cards(cards, cx);
                    sheet.update_targets(&self.project, cx);
                    if let Some(provenance) = provenance {
                        sheet.set_provenance(provenance, cx);
                    }
                });
                let body = sheet.read(cx).body().clone();
                body.update(cx, |body, cx| body.set_links(Some(links), cx));
            }
            Doc::Note(note) => {
                self.update_note_links(note, cx);
                if let (Some(path), NoteDoc::Fields { sheet, .. }) = (open.note_path(), note) {
                    let name = path.name().to_owned();
                    sheet.update(cx, |sheet, cx| sheet.set_note_name(name, cx));
                }
            }
            Doc::Record(sheet) => {
                let provenance = self.record_provenance(&sheet.read(cx).record(cx));
                sheet.update(cx, |sheet, cx| {
                    sheet.project_changed(&self.project, cx);
                    if let Some(provenance) = provenance {
                        sheet.set_provenance(provenance, cx);
                    }
                });
            }
            Doc::Calendar(editor) => editor.update(cx, |editor, cx| editor.project_changed(&self.project, cx)),
            Doc::Timeline(_) | Doc::Knowledge(_) | Doc::Issues(_) | Doc::Progress(_) | Doc::Manuscript(_) => {
                self.refresh_open_view(cx);
            }
            Doc::Research(_) | Doc::Manual(_) | Doc::History(_) | Doc::Import(_) => {}
        }
        if let Some(body) = self.prose_editor(cx) {
            let checker = self.checker.clone();
            body.update(cx, |body, cx| body.set_checker(checker, cx));
        }
        self.push_sheet_staleness(cx);
        self.sync_findings(cx);
    }

    /// Links, and annotations, as the project has them now.
    fn refresh_scene_editor(&self, item: &BinderRef, editor: &Entity<SceneEditor>, cx: &mut Context<Self>) {
        let links = if let BinderRef::Scene(id) = item {
            self.links_for_scene(id)
        } else {
            self.links(None)
        };
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
        editor.update(cx, |editor, cx| {
            if let BinderRef::Scene(id) = item { editor.set_checker(self.scene_checker(id), cx); }
            editor.share_palette(self.palette.clone(), cx);
            editor.set_styles(&styles, cx);
            editor.set_links(Some(links), cx);
            if let BinderRef::Scene(id) = item
                && !self.project.annotations_match(id, editor.annotations())
            {
                let annotations = self.project.saved_annotations(id);
                let text = editor.text_str();
                if annotations.to_jsonl(text) != editor.annotations().to_jsonl(text) {
                    editor.set_annotations(annotations.clone(), cx);
                }
            }
        });
    }

    /// Whether a document that is out of sight, or in the pane that doesn't
    /// lead, is still what the project has: its text, and a sheet's fields and
    /// the type its form is made from. Views and pages have none of their own.
    pub(super) fn is_current(&self, open: &OpenDoc, cx: &App) -> bool {
        match (&open.target, &open.doc) {
            (BinderRef::Scene(id), Doc::Scene(editor)) => {
                self.project.scene(id).is_some_and(|scene| scene.prose() == editor.read(cx).text_str())
            }
            (BinderRef::Entity(id), Doc::Entity(sheet)) => {
                let Some(entity) = self.project.entity(id) else { return false };
                let sheet = sheet.read(cx);
                let mut meta = sheet.meta(cx);
                // Not the writer's to edit in the form; the project's are used.
                meta.provenance = entity.meta().provenance;
                meta.source_hashes = entity.meta().source_hashes.clone();
                let same_form = sheet.entity_type() == self.project.entity_type(&meta.kind);
                same_form && &meta == entity.meta() && entity.prose() == sheet.prose(cx)
            }
            (BinderRef::Note(path), Doc::Note(doc)) => {
                let Some(note) = self.project.note(path) else { return false };
                let (fields, prose) = doc.content(cx);
                let same_form = match doc {
                    NoteDoc::Text(editor) => {
                        let editor = editor.read(cx);
                        editor.page_base.as_ref().is_some_and(|base| base.same_page_kind(note))
                            && editor.repairing_page == note.protected_range().is_some()
                    }
                    NoteDoc::Fields { sheet, meta } => sheet.read(cx).entity_type() == self.note_type(meta).as_ref(),
                };
                same_form && note.meta() == fields.as_ref() && note.prose() == prose
            }
            (_, Doc::Record(sheet)) => match sheet.read(cx).record(cx) {
                AnyRecord::Event(r) => self.project.record::<Event>(&r.id) == Some(&r),
                AnyRecord::Fact(r) => self.project.record::<Fact>(&r.id) == Some(&r),
                AnyRecord::Thread(r) => self.project.record::<Thread>(&r.id) == Some(&r),
            },
            (BinderRef::Calendar(id), Doc::Calendar(editor)) => {
                let editor = editor.read(cx);
                editor.is_read_only() || (editor.id() == id && self.project.calendar_text(id) == Some(&editor.text(cx)))
            }
            (BinderRef::View(_) | BinderRef::Manuscript(_), _) | (BinderRef::Section(_), Doc::Manuscript(_)) | (BinderRef::Research(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import, _) => true,
            _ => false,
        }
    }
}
