//! Confirm one saved snapshot and return focus to its neighbor.

use super::*;
use crate::workspace::notes::bookmark::{Change, Origin};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use std::cell::Cell;

struct Confirmation {
    origin: Origin,
    detail: EntityId,
    id: String,
    error: Option<String>,
}

impl Render for Confirmation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entry = self
            .origin
            .excerpt(&self.id)
            .expect("the confirmation owns the reviewed snapshot");
        div()
            .id("delete-preview")
            .debug_selector(|| "delete-preview".into())
            .max_h(window.viewport_size().height * 0.55)
            .pr_3()
            .child(v_flex()
                .gap_2()
                .child(preview(&entry.text))
                .child(entry.source.url.clone())
                .child("The page, its source, observations, other excerpts and attachments stay.")
                .child("Undo won’t restore this excerpt. Restoring from History replaces the whole page, including later observations, and keeps current attachments.")
                .children(self.error.as_ref().map(|message| {
                    div().debug_selector(|| "delete-error".into()).text_color(cx.theme().danger).child(message.clone())
                })))
            .overflow_y_scrollbar()
    }
}

impl Workspace {
    pub(in crate::workspace) fn excerpt_target(&self, cx: &App) -> Option<EntityId> {
        let browser = &self.panels.excerpts;
        let detail = browser.detail.as_ref()?;
        (browser.page == self.quotations(cx).map(|(page, _)| page))
            .then(|| detail.quote.entity_id())
    }

    pub(in crate::workspace::notes) fn on_delete_excerpt(
        &mut self,
        _: &crate::workspace::notes::DeleteExcerpt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.excerpt_target(cx) {
            self.request_excerpt_delete(id, window, cx);
        }
    }

    pub(in crate::workspace) fn request_excerpt_delete(
        &mut self,
        id: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.excerpt_action(id, Action::Delete, window, cx);
    }

    pub(super) fn confirm_excerpt_delete(
        &mut self,
        origin: Origin,
        detail: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = cx.new(|_| Confirmation {
            origin,
            detail,
            id: self.panels.excerpts.selected.clone(),
            error: None,
        });
        let owner = cx.weak_entity();
        let cancel = cx.focus_handle();
        let delete = cx.focus_handle();
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                cancel.focus(window, cx);
            }
            let (submit, owner) = (form.clone(), owner.clone());
            let cancel_key = cancel.clone();
            let confirm = submit.clone();
            let workspace = owner.clone();
            dialog
                .title("Delete excerpt?")
                .close_button(false)
                .child(form.clone())
                .footer(
                    crate::sheet::tab_moves_focus(div().id("delete-actions")).child(DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| {
                            button
                                .track_focus(&cancel)
                                .debug_selector(|| "cancel-delete".into())
                                .label("Cancel")
                        }))
                        .child(
                            Button::new("delete-excerpt")
                                .track_focus(&delete)
                                .debug_selector(|| "delete-excerpt".into())
                                .danger()
                                .label("Delete excerpt")
                                .on_click(move |_, window, cx| {
                                    if workspace.update(cx, |ws, cx| ws.delete_excerpt(&confirm, window, cx)).unwrap_or(true) {
                                        window.close_dialog(cx);
                                    }
                                }),
                        )),
                )
                .on_ok(move |_, window, cx| {
                    if cancel_key.is_focused(window) {
                        return true;
                    }
                    owner
                        .update(cx, |ws, cx| ws.delete_excerpt(&submit, window, cx))
                        .unwrap_or(true)
                })
        });
    }

    fn delete_excerpt(
        &mut self,
        form: &Entity<Confirmation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let request = form.read(cx);
        let browser = &self.panels.excerpts;
        if browser.selected != request.id
            || browser
                .detail
                .as_ref()
                .is_none_or(|d| d.quote.entity_id() != request.detail)
        {
            self.report(
                "The selection changed. Choose the excerpt again.".into(),
                cx,
            );
            return true;
        }
        let mut origin = request.origin.clone();
        let id = request.id.clone();
        let Some((page, entries)) = self.quotations(cx) else {
            return true;
        };
        let Some(index) = entries.iter().position(|e| e.id == id) else {
            return true;
        };
        let next = entries
            .get(index + 1)
            .or_else(|| index.checked_sub(1).and_then(|i| entries.get(i)))
            .map(|entry| entry.id.clone());
        if let Err(error) = self.save_bookmark(&mut origin, &Change::Delete(id), cx) {
            if origin.published() || matches!(error, longhand_core::Error::ChangedOnDisk(_)) {
                self.sync_excerpts(window, cx);
                self.report(error.to_string().into(), cx);
                return true;
            }
            form.update(cx, |form, cx| {
                form.error = Some(error.to_string());
                cx.notify();
            });
            return false;
        }
        self.sync_excerpts(window, cx);
        self.panels.excerpts.detail = None;
        // The dialog restores its previous focus when it closes.
        cx.spawn_in(window, async move |owner, cx| {
            owner
                .update_in(cx, |ws, window, cx| {
                    if let Some(id) = next {
                        if ws.panels.excerpts.page == Some(page) {
                            ws.select_excerpt(page, &id, false, window, cx);
                            ws.panels.excerpts.focus.focus(window, cx);
                        }
                    } else if ws.is_web_page(page.editor, page.generation, cx) {
                        ws.focus_open(window, cx);
                    }
                })
                .ok(); // Window closed.
        })
        .detach();
        true
    }
}
