//! The first document of a new novel and what opens on later visits.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::manifest::StartupOpen;

use super::Workspace;
use crate::binder::{self, BinderRef};
use crate::ui_state::UiState;

/// An explicit choice when creating a novel applies only to that first visit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    Open,
    Writing,
}

impl Workspace {
    pub(super) fn start(&mut self, start: Start, restored: &UiState, window: &mut Window, cx: &mut Context<Self>) {
        match start {
            Start::Writing => {
                let first = self.project.structure.documents().next().cloned();
                if let Some(id) = first {
                    self.open_document(id, true, window, cx);
                }
            }
            Start::Open => {
                if let Some(active) = self.active_reminder(cx) {
                    self.open_document(active.scene_id.clone(), true, window, cx);
                    if let Some(place) = &active.place
                        && let Some(editor) = self.annotated_editor(cx)
                    {
                        let start = place.start;
                        editor.update(cx, |editor, cx| {
                            editor.set_cursor(start, window, cx);
                            editor.flash_arrival(None, cx);
                        });
                    }
                    let this = cx.entity().downgrade();
                    window.defer(cx, move |window, cx| {
                        this.update(cx, |ws, cx| ws.open_reminder_modal(active, window, cx)).ok();
                    });
                } else {
                    self.restore_documents(restored, window, cx);
                }
            }
        }
    }

    fn defer_progress(&self, window: &mut Window, cx: &mut Context<Self>) {
        // Wait for the window's Root to mount its dialog layer.
        let this = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            this.update(cx, |ws, cx| ws.open_progress_modal(true, window, cx)).ok();
        });
    }

    fn restore_documents(&mut self, restored: &UiState, window: &mut Window, cx: &mut Context<Self>) {
        // The last item open, or the last document (as UI state from before
        // milestone 3 recorded it), or the first document.
        let last = restored
            .item
            .as_deref()
            .and_then(BinderRef::parse)
            .or_else(|| restored.scene.as_deref().and_then(|s| Slug::new(s).ok()).map(BinderRef::Document))
            .filter(|item| self.exists(item));
        let first = self.project.structure.documents().next().cloned().map(BinderRef::Document);
        match self.startup(cx) {
            StartupOpen::LastPosition => match (last, first) {
                (Some(BinderRef::EntityType(id)), first) => {
                    // Older versions kept a type open as a document. Give the
                    // writer a document underneath and wait for the window's
                    // dialog layer before showing its schema.
                    let beside = restored.beside.as_deref().and_then(BinderRef::parse)
                        .filter(|item| item.opens() && self.exists(item));
                    if let Some(item) = beside.or(first) {
                        self.open_item(item, false, window, cx);
                        self.focus_open(window, cx);
                    } else {
                        self.focus.focus(window, cx);
                    }
                    let workspace = cx.entity().downgrade();
                    window.defer(cx, move |window, cx| {
                        // The window may have closed before the callback.
                        workspace.update(cx, |ws, cx| ws.open_entity_type(id, false, window, cx)).ok();
                    });
                }
                (Some(BinderRef::View(binder::StoryView::Progress)), _) => self.defer_progress(window, cx),
                (Some(item), _) => {
                    self.open_item(item.clone(), !matches!(item, BinderRef::Research(_)), window, cx);
                    if matches!(item, BinderRef::Research(_)) { self.focus_open(window,cx); }
                    let in_sheet_view = matches!(
                        self.pane.open.as_ref().map(|o| &o.doc),
                        Some(super::Doc::Entity(sheet)) if sheet.read(cx).is_view_mode()
                    );
                    if !in_sheet_view
                        && let Some(editor) = self.pane.open.as_ref().and_then(|open| open.prose(cx))
                    {
                        editor.update(cx, |editor, cx| editor.set_cursor(restored.cursor, window, cx));
                        self.restore_scroll(&item, &editor, cx);
                    }
                }
                (None, Some(item)) => self.open_item(item, true, window, cx),
                (None, None) => self.focus.focus(window, cx),
            },
            StartupOpen::Progress => self.defer_progress(window, cx),
            StartupOpen::Timeline => self.open_item(BinderRef::View(binder::StoryView::Timeline), true, window, cx),
            StartupOpen::Issues => self.open_item(BinderRef::View(binder::StoryView::Issues), true, window, cx),
            StartupOpen::Corkboard => self.open_manuscript(binder::ManuscriptView::Corkboard, true, window, cx),
            StartupOpen::Outline => self.open_manuscript(binder::ManuscriptView::Outline, true, window, cx),
            StartupOpen::None => self.focus.focus(window, cx),
        }
        self.restore_panes(restored, window, cx);
    }
}
