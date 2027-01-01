//! Inline editing inside the combined parent view:
//! mounting per-child `ProseEditor`s, tracking unsaved edits and active
//! selection, and crossing cursor boundaries between adjacent children.

use gpui_kit::*;
use longhand_core::Slug;

use super::{ReadingView, Row};
use crate::binder::BinderRef;
use crate::editor::{ProseEditor, ProseEditorEvent};
use crate::story::StoryEvent;

/// Parent views with up to this many child text files mount every inline
/// editor on open so the writer can click and edit anywhere immediately.
/// Larger views mount inline editors lazily on click.
pub const EAGER_EDITOR_LIMIT: usize = 20;

/// A view switch selects the document for the inspector without taking keyboard
/// focus from the page (docs/spec/planning.md#plan-005).
pub(super) enum Selection {
    Revealed(Slug),
    Editing(Slug),
}

impl ReadingView {
    pub(crate) fn follow_plan(&mut self, document: Option<&Slug>, cx: &mut Context<Self>) {
        let document = document.filter(|id| self.documents.iter().any(|s| &s.id == *id));
        if let Some(id) = document {
            self.reveal(id, cx);
        }
        // A folder or a thread has no single document to carry over.
        self.selection = document.or_else(|| self.top_document()).cloned().map(Selection::Revealed);
    }

    pub(super) fn new_highlighter(cx: &mut Context<Self>) -> Entity<bool> {
        let highlighter = cx.new(|_| false);
        cx.observe(&highlighter, |_, _, cx| cx.notify()).detach();
        highlighter
    }

    /// Whether this view should mount inline editors for all its children up front.
    pub fn should_mount_all(&self) -> bool {
        !self.documents.is_empty() && self.documents.len() <= EAGER_EDITOR_LIMIT
    }

    /// IDs of child text files that don't have a mounted inline editor yet.
    pub fn unmounted_scene_ids(&self) -> Vec<Slug> {
        self.documents.iter().filter(|s| s.editor.is_none()).map(|s| s.id.clone()).collect()
    }

    pub(crate) fn mounted_editors(&self) -> impl Iterator<Item = (&Slug, &Entity<ProseEditor>)> {
        self.documents.iter().filter_map(|s| Some((&s.id, s.editor.as_ref()?)))
    }

    /// An already mounted document, including one outside the viewport.
    pub fn mounted_editor(&self, id: &Slug) -> Option<Entity<ProseEditor>> {
        self.documents.iter().find(|s| &s.id == id)?.editor.clone()
    }

    /// The currently active (focused or last-focused) inline editor, if any.
    pub fn active_editor(&self) -> Option<Entity<ProseEditor>> {
        self.mounted_editor(self.active_document()?)
    }

    /// Show the toolbar for the selected document, the top document or the first
    /// mounted editor.
    pub(crate) fn toolbar_editor(&self) -> Option<Entity<ProseEditor>> {
        let top = self.selected_document().or_else(|| self.top_document())?;
        self.documents
            .iter()
            .find(|s| &s.id == top)
            .and_then(|s| s.editor.clone())
            .or_else(|| self.documents.iter().find_map(|s| s.editor.clone()))
    }

    pub(crate) fn selected_document(&self) -> Option<&Slug> {
        match self.selection.as_ref()? {
            Selection::Revealed(id) | Selection::Editing(id) => Some(id),
        }
    }

    /// Prefer the active editor to the document at the top of the page.
    pub fn top_document(&self) -> Option<&Slug> {
        if let Some(active) = self.active_document()
            && self.documents.iter().any(|s| &s.id == active)
        {
            return Some(active);
        }
        let top = self.list.logical_scroll_top().item_ix;
        let ix = self.rows.iter().skip(top).find_map(Row::document)?;
        self.documents.get(ix).map(|document| &document.id)
    }

    /// The document ID of the currently active inline editor, if any.
    pub fn active_document(&self) -> Option<&Slug> {
        match self.selection.as_ref()? {
            Selection::Editing(id) => Some(id),
            Selection::Revealed(_) => None,
        }
    }

    /// Live word counts for every mounted inline child editor.
    pub fn live_words(&self) -> std::collections::HashMap<Slug, usize> {
        self.documents.iter().filter(|s| s.editor.is_some()).map(|s| (s.id.clone(), s.words)).collect()
    }

    /// Mounted editors whose prose or annotations changed since last save.
    pub fn dirty_editors(&self) -> Vec<(Slug, Entity<ProseEditor>)> {
        self.documents
            .iter()
            .filter(|s| s.dirty)
            .filter_map(|s| s.editor.as_ref().map(|e| (s.id.clone(), e.clone())))
            .collect()
    }

    /// Whether any inline child editor has unsaved edits.
    pub fn has_dirty(&self) -> bool {
        self.documents.iter().any(|s| s.dirty)
    }

    /// Record that `id` was just saved with `prose`.
    pub fn mark_saved(&mut self, id: &Slug, prose: &str) {
        if let Some(document) = self.documents.iter_mut().find(|s| &s.id == id) {
            document.dirty = false;
            document.prose = prose.to_owned();
        }
    }

    /// Install a fully-wired inline `ProseEditor` for `document_id`.
    /// If `focus_at` is `Some(offset)`, focuses the editor (`usize::MAX` = end).
    pub fn mount_editor(
        &mut self,
        document_id: &Slug,
        editor: Entity<ProseEditor>,
        ws_sub: Subscription,
        focus_at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.documents.iter().position(|s| &s.id == document_id) else { return };
        let id = document_id.clone();
        let view_sub = cx.subscribe_in(&editor, window, move |this, ed, event: &ProseEditorEvent, window, cx| {
            this.on_child_editor_event(&id, ed.clone(), event, window, cx);
        });
        editor.update(cx, |ed, cx| ed.share_highlighter(self.highlighter.clone(), cx));
        let words = editor.read(cx).words();
        if let Some(document) = self.documents.get_mut(ix) {
            document.editor = Some(editor.clone());
            document.words = words;
            document._subs = vec![view_sub, ws_sub];
        }
        self.rebuild_rows_keeping_scroll();
        if let Some(offset) = focus_at {
            self.selection = Some(Selection::Editing(document_id.clone()));
            editor.update(cx, |ed, cx| {
                if offset == usize::MAX {
                    ed.focus_at_end(window, cx);
                } else {
                    ed.focus_at(offset, window, cx);
                }
            });
            if let Some(row) = self.row_of_editor(ix) {
                self.list.scroll_to_reveal_item(row);
            }
            cx.emit(StoryEvent::Selected(Some(BinderRef::Document(document_id.clone()))));
        }
        cx.notify();
    }

    /// Focus an already-mounted child editor, or ask the workspace to mount it.
    pub(super) fn edit_inline(&mut self, document_ix: usize, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get(document_ix) else { return };
        let id = document.id.clone();
        if let Some(editor) = document.editor.clone() {
            self.selection = Some(Selection::Editing(id.clone()));
            editor.update(cx, |ed, cx| {
                if at == usize::MAX {
                    ed.focus_at_end(window, cx);
                } else {
                    ed.focus_at(at, window, cx);
                }
            });
            if let Some(row) = self.row_of_editor(document_ix) {
                self.list.scroll_to_reveal_item(row);
            }
            cx.emit(StoryEvent::Selected(Some(BinderRef::Document(id))));
            cx.notify();
        } else {
            cx.emit(StoryEvent::MountEditor { scene: id, at: Some(at) });
        }
    }

    pub(crate) fn clear_active_document(&mut self, cx: &mut Context<Self>) {
        if self.selection.take().is_some() {
            cx.emit(StoryEvent::Selected(None));
            cx.notify();
        }
    }

    pub(crate) fn activate_document(&mut self, document_id: &Slug, cx: &mut Context<Self>) {
        if self.active_document() != Some(document_id) {
            self.selection = Some(Selection::Editing(document_id.clone()));
            cx.emit(StoryEvent::Selected(Some(BinderRef::Document(document_id.clone()))));
            cx.notify();
        }
    }

    fn on_child_editor_event(
        &mut self,
        document_id: &Slug,
        editor: Entity<ProseEditor>,
        event: &ProseEditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ProseEditorEvent::Changed | ProseEditorEvent::AnnotationsChanged => {
                let words = editor.read(cx).words();
                if let Some(document) = self.documents.iter_mut().find(|s| &s.id == document_id) {
                    document.dirty = true;
                    document.words = words;
                }
                cx.emit(StoryEvent::Changed);
                cx.notify();
            }
            ProseEditorEvent::Focused => {
                self.activate_document(document_id, cx);
                self.schedule_caret_reveal(window, cx);
                cx.notify();
            }
            ProseEditorEvent::HeightChanged => {
                self.list.remeasure();
                self.schedule_caret_reveal(window, cx);
                cx.notify();
            }
            ProseEditorEvent::SelectionChanged => {
                self.schedule_caret_reveal(window, cx);
                cx.notify();
            }
            ProseEditorEvent::BoundaryUp => {
                if let Some(ix) = self.documents.iter().position(|s| &s.id == document_id)
                    && let Some(prev) = ix.checked_sub(1)
                {
                    self.edit_inline(prev, usize::MAX, window, cx);
                }
            }
            ProseEditorEvent::BoundaryDown => {
                if let Some(ix) = self.documents.iter().position(|s| &s.id == document_id)
                    && ix + 1 < self.documents.len()
                {
                    self.edit_inline(ix + 1, 0, window, cx);
                }
            }
            ProseEditorEvent::DiagnosticsChanged | ProseEditorEvent::TitleChanged(_)
            | ProseEditorEvent::OpenEntity { .. }
            | ProseEditorEvent::Create(_)
            | ProseEditorEvent::AddAlias(..)
            | ProseEditorEvent::Review(_)
            | ProseEditorEvent::Issue(_)
            | ProseEditorEvent::AddToDictionary(_)
            | ProseEditorEvent::AddToLanguageLexicon(_)
            | ProseEditorEvent::IgnoreHere { .. } | ProseEditorEvent::IgnoreDiagnostic { .. } => {}
        }
    }

    /// The list owns scrolling for inline editors. Follow the caret after layout,
    /// centering only when typewriter scrolling is enabled.
    pub(super) fn schedule_caret_reveal(&self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let visit = self.scroll_visit;
        window.on_next_frame(move |window, cx| {
            this.update(cx, |view, cx| {
                if view.scroll_visit != visit { return; }
                let Some(editor) = view.active_editor() else { return };
                let center = editor.read(cx).centering(cx);
                if !editor.read(cx).is_focused(window, cx) || (!center && crate::editor::typewriter::enabled(cx)) {
                    return;
                }
                let Some(caret) = editor.read(cx).caret_bounds(cx) else { return };
                let viewport = view.list.viewport_bounds();
                if viewport.size.height <= px(0.) {
                    return;
                }
                let delta = if center {
                    caret.center().y - viewport.center().y
                } else if caret.top() < viewport.top() {
                    caret.top() - viewport.top()
                } else {
                    (caret.bottom() - viewport.bottom()).max(px(0.))
                };
                if delta.abs() > px(1.) {
                    view.list.scroll_by(delta);
                    cx.notify();
                }
            })
            .ok();
        });
    }

    pub(crate) fn header_child(&self) -> Option<(Slug, String)> {
        self.section.as_ref()?;
        self.new_child.clone()
    }

    pub(crate) fn contains_document(&self, id: &Slug) -> bool {
        self.documents.iter().any(|document| &document.id == id)
    }

    pub(super) fn row_of_editor(&self, document: usize) -> Option<usize> {
        self.rows.iter().position(|row| matches!(row, Row::Editor { document: ix } if *ix == document))
    }

    pub(super) fn rebuild_rows_keeping_scroll(&mut self) {
        let top = self.list.logical_scroll_top();
        let previous_document = self.rows.get(top.item_ix).and_then(Row::document);
        self.rebuild_rows();
        let item_ix = previous_document
            .and_then(|s| self.row_of_editor(s).or_else(|| self.row_of(s, None)))
            .unwrap_or_else(|| top.item_ix.min(self.rows.len().saturating_sub(1)));
        self.list.reset(self.rows.len());
        self.list.scroll_to(ListOffset { item_ix, offset_in_item: px(0.) });
    }
}
