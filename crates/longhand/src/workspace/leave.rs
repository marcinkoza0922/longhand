//! Leaving the open document: documents and other documents are saved first, and
//! if a save can't finish (the file changed on disk, the disk is full, a
//! calendar has a mistake in it), the writer is asked before the edits are
//! dropped. Codex entries are never autosaved, so leaving one with unsaved
//! edits prompts the writer to Save, Discard, or Cancel.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;

use super::{Doc, SaveState, Workspace};
use crate::binder::BinderRef;

impl Workspace {
    /// Save everything before the project is left. `false` if a document has
    /// unsaved edits (a Codex entry waiting for explicit save, or a save that
    /// failed/conflicted): it is the open one now, and [`Self::ask_to_leave`]
    /// asks about them.
    pub(crate) fn save_all_to_leave(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.save_to_leave(cx) {
            return false;
        }
        if self.in_other_pane(cx, Self::flush_typing) == Some(false) || self.beside_unsaved() {
            self.lead_other(cx);
            return self.save_to_leave(cx);
        }
        true
    }

    /// Save the open document before it is left. Codex entries are never
    /// autosaved, so an edited Codex entry returns `false` and prompts first.
    pub(super) fn save_to_leave(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.flush_typing(cx) { return false; }
        if self.check_missing(cx) { return false; }
        if matches!(self.pane.open.as_ref().map(|o| &o.doc), Some(Doc::Entity(_))) {
            return self.pane.is_saved();
        }
        self.accept_inspector_draft(cx);
        self.save_now(cx);
        self.pane.open.is_none() || matches!(self.pane.save_state, SaveState::Saved)
    }

    /// Save what the writer changed in `item`, which is about to be deleted.
    /// `false` if it has edits that couldn't be saved, in the open document
    /// or made to it in the inspector from a story view.
    pub(super) fn save_to_delete(&mut self, item: &BinderRef, cx: &mut Context<Self>) -> bool {
        if self.beside_unsaved() && self.in_other_pane(cx, |this, _| this.is_open_in(item)) == Some(true) {
            self.lead_other(cx);
        }
        if self.save_to_leave(cx) {
            return true;
        }
        let inspected = matches!(item, BinderRef::Document(id) if self.pane.pending_meta.contains_key(id));
        !(self.is_open_in(item) || inspected)
    }

    /// Save the open document so that another can take its place. If it has
    /// unsaved Codex edits or can't be saved, returns `false`: the writer is
    /// asked, and `open` runs if they save or discard the edits.
    pub(super) fn may_open(
        &mut self,
        open: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let leaving_entity = match self.pane.open.as_ref().map(|o| &o.doc) {
            Some(Doc::Entity(sheet)) => Some(sheet.read(cx).id().clone()),
            _ => None,
        };
        if self.save_to_leave(cx) {
            if let Some(id) = leaving_entity {
                self.edit_baselines.remove(&id);
            }
            return true;
        }
        // The binder's selection may already have moved on.
        if let Some(target) = self.pane.open.as_ref().map(|open| open.target.clone()) {
            self.select_in_binder(&target, cx);
        }
        let this = cx.entity().downgrade();
        let then = move |window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| open(this, window, cx)).ok();
        };
        self.ask_to_leave(then, window, cx);
        false
    }

    /// Ask whether to save or discard the open document's unsaved edits; if
    /// saved or discarded, run `then`.
    pub(crate) fn ask_to_leave(
        &mut self,
        then: impl FnOnce(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.flush_typing(cx) {
            return self.report("Save the suggestion or copy its text before leaving.".into(), cx);
        }
        let missing = self.check_missing(cx);
        let name = self.pane.missing.as_ref().map(|m| m.name.clone())
            .or_else(|| self.pane.open.as_ref().and_then(|open| self.title_of(&open.target))).unwrap_or_default();
        let codex_pending = matches!(self.pane.open.as_ref().map(|o| &o.doc), Some(Doc::Entity(_)))
            && matches!(self.pane.save_state, SaveState::Pending);
        let entity_info = match self.pane.open.as_ref().map(|o| &o.doc) {
            Some(Doc::Entity(sheet)) => Some((sheet.clone(), sheet.read(cx).id().clone())),
            _ => None,
        };
        let this = cx.entity().downgrade();
        let then = Rc::new(Cell::new(Some(then)));

        if missing || codex_pending {
            let (title, description, action) = if missing {
                (format!("Save a copy of “{name}”?"),
                    "A file was moved or deleted outside Longhand. Save your edits in a new Recovered folder in the project. Discard permanently loses the unsaved edits in this pane.",
                    "Save a copy")
            } else {
                (format!("Save changes to “{name}”?"), "Your edits to this Codex entry haven’t been saved yet.", "Save")
            };
            // Once a prompt or picker that led here has closed: closing one
            // closes whichever dialog is on top.
            window.defer(cx, move |window, cx| {
                window.open_dialog(cx, move |dialog, _, cx| {
                    let (this_save, then_save, entity_save) = (this.clone(), then.clone(), entity_info.clone());
                    let (this_discard, then_discard) = (this.clone(), then.clone());
                    let danger = cx.theme().danger;
                    dialog
                        .title(title.clone())
                        .child(
                            v_flex()
                                .gap_4()
                                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(description))
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            Button::new("leave-cancel")
                                                .debug_selector(|| "leave-cancel".into())
                                                .ghost()
                                                .label("Cancel")
                                                .on_click(|_, window, cx| window.close_dialog(cx)),
                                        )
                                        .child(
                                            Button::new("leave-discard")
                                                .debug_selector(|| "leave-discard".into())
                                                .outline()
                                                .text_color(danger)
                                                .label("Discard")
                                                .on_click(move |_, window, cx| {
                                                    window.close_dialog(cx);
                                                    let Some(then) = then_discard.take() else { return };
                                                    this_discard
                                                        .update(cx, |this, cx| this.discard_edits(window, cx))
                                                        .ok();
                                                    then(window, cx);
                                                }),
                                        )
                                        .child(
                                            Button::new("leave-save")
                                                .debug_selector(|| "leave-save".into())
                                                .primary()
                                                .label(action)
                                                .on_click(move |_, window, cx| {
                                                    window.close_dialog(cx);
                                                    let Some(then) = then_save.take() else { return };
                                                    if missing {
                                                        if this_save.update(cx, |this, cx| this.save_recovery_copy(window, cx)).unwrap_or(false) {
                                                            then(window, cx);
                                                        }
                                                        return;
                                                    }
                                                    let Some((sheet, id)) = entity_save.clone() else { return };
                                                    let this_save = this_save.clone();
                                                    window.defer(cx, move |window, cx| {
                                                        this_save
                                                            .update(cx, |this, cx| {
                                                                this.request_codex_save_then(
                                                                    &sheet,
                                                                    &id,
                                                                    Some(Box::new(move |window, cx| {
                                                                        then(window, cx);
                                                                    })),
                                                                    window,
                                                                    cx,
                                                                );
                                                            })
                                                            .ok();
                                                    });
                                                }),
                                        ),
                                ),
                        )
                });
            });
            return;
        }

        let description: SharedString = match &self.pane.save_state {
            SaveState::Conflict => "Its file changed on disk, so Longhand stopped saving it. To keep your edits, \
                                    cancel and choose Keep mine in the status bar."
                .into(),
            SaveState::Failed(e) => {
                format!("They couldn't be saved ({e}). To keep them, cancel and fix that first.").into()
            }
            SaveState::Saved | SaveState::Pending => "To keep them, cancel and save first.".into(),
        };
        // Once a prompt or picker that led here has closed: closing one
        // closes whichever dialog is on top.
        window.defer(cx, move |window, cx| {
            window.open_alert_dialog(cx, move |alert, _, _| {
                let (this, then) = (this.clone(), then.clone());
                alert
                    .confirm()
                    .title(format!("Discard your unsaved edits to “{name}”?"))
                    .description(description.clone())
                    .ok_text("Discard edits")
                    .on_ok(move |_, window, cx| {
                        let Some(then) = then.take() else { return true };
                        this.update(cx, |this, cx| this.discard_edits(window, cx)).ok();
                        then(window, cx);
                        true
                    })
            });
        });
    }

    /// Show the open document as the project has it, without the edits that
    /// weren't saved.
    pub(super) fn discard_edits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|o| &o.doc) {
            let id = sheet.read(cx).id().clone();
            self.edit_baselines.remove(&id);
        }
        if self.pane.missing.is_some() {
            self.close_open(cx);
            self.refresh_from_disk(window, cx);
        } else {
            self.reopen(false, window, cx);
        }
    }
}
