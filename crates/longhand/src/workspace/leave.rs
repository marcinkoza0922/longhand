//! Leaving the open document: it is saved first, and if it can't be (the
//! file changed on disk, the disk is full, a calendar has a mistake in it),
//! the writer is asked before the edits are dropped. Opening another
//! document, deleting the open one, closing the project and quitting all go
//! through here.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::*;

use super::{Doc, SaveState, Workspace};
use crate::binder::BinderRef;

impl Workspace {
    /// Save everything before the project is left. `false` if a document has
    /// edits that couldn't be saved: it is the open one now, and
    /// [`Self::ask_to_leave`] asks about them.
    pub(crate) fn save_all_to_leave(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.save_to_leave(cx) {
            return false;
        }
        if self.beside_unsaved() {
            self.lead_other(cx);
            return self.save_to_leave(cx);
        }
        true
    }

    /// Save the open document before it is left. `false` if it has edits
    /// that couldn't be saved; [`Self::ask_to_leave`] then asks about them.
    pub(super) fn save_to_leave(&mut self, cx: &mut Context<Self>) -> bool {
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
        let inspected = matches!(item, BinderRef::Scene(id) if self.pending_meta.contains_key(id));
        !(self.is_open_in(item) || inspected)
    }

    /// Save the open document so that another can take its place. If it
    /// can't be saved, `false`: the writer is asked, and `open` runs if
    /// they give up the edits.
    pub(super) fn may_open(
        &mut self,
        open: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.save_to_leave(cx) {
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

    /// Ask whether to give up the open document's unsaved edits; if so,
    /// drop them, then run `then`.
    pub(crate) fn ask_to_leave(
        &mut self,
        then: impl FnOnce(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = self.pane.open.as_ref().and_then(|open| self.title_of(&open.target)).unwrap_or_default();
        if let Some(Doc::Editorial(doc)) = self.pane.open.as_ref().map(|open| &open.doc) {
            let doc = doc.clone();
            let this = cx.entity().downgrade();
            let then = Rc::new(Cell::new(Some(then)));
            window.defer(cx, move |window, cx| {
                window.open_dialog(cx, move |dialog, _, _| {
                    let (discard, save, doc, this) = (then.clone(), then.clone(), doc.clone(), this.clone());
                    dialog
                        .title(format!("Save changes to “{name}”?"))
                        .overlay_closable(false)
                        .footer(
                            DialogFooter::new()
                                .child(DialogAction::new().child(Button::new("save-draft").primary().label("Save")))
                                .child(DialogClose::new().trigger(|b| b.label("Keep editing")))
                                .child(div().debug_selector(|| "editorial-discard".into()).child(
                                    Button::new("discard").ghost().label("Discard changes").on_click(
                                        move |_, window, cx| {
                                            let Some(then) = discard.take() else { return };
                                            window.close_dialog(cx);
                                            if this.update(cx, |ws, cx| ws.discard_edits(window, cx)).is_ok() {
                                                window.defer(cx, then);
                                            }
                                        },
                                    ),
                                )),
                        )
                        .on_ok(move |_, window, cx| {
                            // Close even on failure to show the editor's error. Only a
                            // successful save should continue the original navigation.
                            if doc.save(window, cx)
                                && let Some(then) = save.take()
                            {
                                window.defer(cx, then);
                            }
                            true
                        })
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
        let this = cx.entity().downgrade();
        let then = Rc::new(Cell::new(Some(then)));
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
    fn discard_edits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reopen(false, window, cx);
    }
}
