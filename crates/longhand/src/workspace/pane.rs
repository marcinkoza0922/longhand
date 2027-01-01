//! The panes of the editor area
//! (`docs/design/ui/side-by-side.md`): one document, or two side by side.
//!
//! The pane with the keyboard leads, and is [`Workspace::pane`]: the binder's
//! selection, the inspector, the status bar and the bottom panel are about its
//! document, and what opens, opens there. The other, if there is one, is
//! [`Workspace::beside`]. Going to it swaps the two, so the rest of the
//! workspace only ever deals with the one that leads.
//!
//! A pane autosaves before the other takes the lead. Editorial drafts wait
//! for an explicit save and stay in their pane. Whatever changes the
//! project marks it ([`Workspace::beside_dirty`]), and before the next frame it
//! is brought up to date, or opened again if its own text or fields changed.

use gpui_kit::*;

use super::places::Places;
use super::{OpenDoc, SaveState, Workspace};
use crate::binder::BinderRef;
use crate::ui_state::UiState;

mod prose;
mod navigation;
mod render;
mod title;

actions!(
    workspace,
    [
        /// Open the item selected in the binder beside the open document.
        OpenToSide,
        /// Choose what to open beside the current document.
        SplitPane,
        /// Close the pane with the keyboard, leaving the other.
        ClosePane,
        /// Go to the other of the two panes.
        FocusOtherPane,
    ]
);

/// A document in the editor area, and what is kept for it while it is open.
pub(super) struct Pane {
    pub(super) recording_slot: std::sync::Arc<std::sync::Mutex<()>>,
    pub(super) navigation: navigation::Measurements,
    pub(super) open: Option<OpenDoc>,
    /// Return target when a document opens separately from a combined Draft.
    pub(super) reading: Option<BinderRef>,
    pub(super) save_state: SaveState,
    pub(super) pending_save: Option<Task<()>>,
    /// Pending metadata by document ID. Keep it in this pane until saved,
    /// even if the inspector selection changes (docs/spec/workspace.md#ui-006).
    pub(super) pending_meta: std::collections::BTreeMap<longhand_core::Slug, longhand_core::scene::DocumentMeta>,
    pub(super) missing: Option<super::save::recovery::Missing>,
    /// What is selected in the open story view; the inspector shows it.
    pub(super) story_selection: Option<BinderRef>,
    pub(super) outline_expansion: crate::manuscript::outline::Expansion,
    /// The writer opened the inspector on a page with nothing to inspect,
    /// where it is otherwise hidden; until they leave the page.
    pub(super) inspector_anyway: bool,
    /// Where the writer has been in this pane.
    pub(super) places: Places,
    /// Holds whatever has the keyboard in the pane.
    focus: FocusHandle,
    _focus_in: [Subscription; 2],
}

impl Pane {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let focus = cx.focus_handle();
        let (within, itself) = (focus.clone(), focus.clone());
        let focus_in = [
            cx.on_focus_in(&focus, window, move |this, window, cx| this.keyboard_in(&within, window, cx)),
            // A click beside the document: the keyboard goes to it.
            cx.on_focus(&focus, window, move |this, window, cx| {
                this.keyboard_in(&itself, window, cx);
                this.focus_open(window, cx);
            }),
        ];
        Self {
            navigation: navigation::Measurements::new(cx),
            recording_slot: Default::default(),
            open: None,
            reading: None,
            save_state: SaveState::Saved,
            pending_save: None,
            pending_meta: Default::default(),
            missing: None,
            story_selection: None,
            outline_expansion: Default::default(),
            inspector_anyway: false,
            places: Places::default(),
            focus,
            _focus_in: focus_in,
        }
    }

    pub(super) fn target(&self) -> Option<&BinderRef> {
        self.open.as_ref().map(|open| &open.target)
    }

    pub(super) fn is_saved(&self) -> bool {
        self.open.is_none() || matches!(self.save_state, SaveState::Saved)
    }
}

impl Workspace {
    /// The pane that leads, then the other.
    pub(super) fn panes(&self) -> impl Iterator<Item = &Pane> {
        std::iter::once(&self.pane).chain(self.beside.as_deref())
    }

    /// The document of the pane that doesn't lead is `item`.
    pub(super) fn is_beside(&self, item: &BinderRef) -> bool {
        self.beside.as_ref().is_some_and(|pane| pane.target() == Some(item))
    }

    /// The document of the pane that doesn't lead has edits that couldn't be
    /// saved.
    pub(super) fn beside_unsaved(&self) -> bool {
        self.beside.as_ref().is_some_and(|pane| !pane.is_saved())
    }

    /// `item` is open already: lead with the pane it is in. A document isn't
    /// in both panes at once.
    pub(super) fn show_open(&mut self, item: &BinderRef, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.aside && self.is_beside(item) {
            self.switch_pane(window, cx);
        }
        self.is_open(item)
    }

    /// Lead with the pane that has the document `doc` (the entity that draws
    /// it), where the writer has just done something.
    pub(super) fn lead_from(&mut self, doc: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_doc_beside(doc) {
            self.switch_pane(window, cx);
        }
    }

    pub(super) fn is_doc_beside(&self, doc: EntityId) -> bool {
        let beside = self.beside.as_ref().and_then(|pane| pane.open.as_ref());
        beside.is_some_and(|open| open.doc.entity_id() == doc)
    }

    /// The keyboard is in the pane with this handle.
    fn keyboard_in(&mut self, pane: &FocusHandle, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.binder_active) {
            self.select_open_in_binder(cx);
        }
        if self.beside.as_ref().is_some_and(|beside| &beside.focus == pane) {
            self.switch_pane(window, cx);
        }
        self.pane.places.visited();
    }

    /// The other pane leads, if there is one. The keyboard isn't moved.
    pub(super) fn switch_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.aside || self.beside.is_none() {
            return;
        }
        self.refresh_beside(window, cx);
        self.lead_other(cx);
    }

    /// The other pane leads, with its document as it was last brought up to
    /// date.
    pub(super) fn lead_other(&mut self, cx: &mut Context<Self>) {
        if self.beside.is_none() {
            return;
        }
        if !self.flush_typing(cx) { return; }
        self.accept_inspector_draft(cx);
        if !matches!(self.pane.open.as_ref().map(|o| &o.doc), Some(super::Doc::Entity(_))) {
            self.save_now(cx);
        }
        self.swap_panes();
        self.lead_right = !self.lead_right;
        self.lead_changed(cx);
    }

    fn swap_panes(&mut self) {
        if let Some(beside) = self.beside.as_deref_mut() {
            std::mem::swap(&mut self.pane, beside);
        }
    }

    /// Another pane leads: everything that follows it, does.
    fn lead_changed(&mut self, cx: &mut Context<Self>) {
        self.inspector_dirty = true;
        self.sync_focus_mode(cx);
        if let Some(target) = self.pane.target().cloned() {
            self.select_open_in_binder(cx);
            self.remember_item(&target, cx);
        }
        cx.notify();
    }

    /// Run `f` with the other pane in the lead's place, if there is one,
    /// without anything following it: for what has to be done to both.
    pub(super) fn in_other_pane<R>(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Context<Self>) -> R,
    ) -> Option<R> {
        if self.aside || self.beside.is_none() {
            return None;
        }
        // These are about the document that leads.
        let import = self.import.take();
        self.swap_panes();
        self.aside = true;
        let result = f(self, cx);
        self.aside = false;
        self.swap_panes();
        self.import = import;
        Some(result)
    }

    /// Before the window is drawn: a pane with nothing in it closes if there
    /// is another, and the document beside follows the project.
    pub(super) fn sync_panes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_beside(window, cx);
        if self.beside.is_some() && self.pane.open.is_none() {
            self.drop_lead(cx);
        }
    }

    /// Bring the document beside up to date with the project, if something
    /// changed. One that is gone closes its pane.
    pub(super) fn refresh_beside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.beside_dirty) {
            return;
        }
        let Some(open) = self.beside.as_ref().map(|pane| pane.open.as_ref()) else { return };
        let gone = open.is_none_or(|open| open.target != BinderRef::Import && !self.exists(&open.target));
        if let Some(editor) = open.and_then(|open| open.prose(cx))
            && editor.read(cx).has_typed_draft()
        {
            if gone || open.is_some_and(|open| !self.is_current(open, cx)) {
                editor.update(cx, |editor, cx| editor.stale_draft(cx));
            }
            return;
        }
        if gone {
            if self.beside_unsaved() {
                return;
            }
            self.beside = None;
            return;
        }
        let reopen = !self.beside_unsaved() && open.is_some_and(|open| !self.is_current(open, cx));
        self.in_other_pane(cx, |this, cx| {
            if reopen {
                this.reopen(false, window, cx);
            } else {
                this.refresh_open_doc(cx);
            }
        });
    }

    /// The pane that leads goes; the other, if there is one, takes its place.
    fn drop_lead(&mut self, cx: &mut Context<Self>) {
        let Some(beside) = self.beside.take() else { return };
        self.pane = *beside;
        self.lead_right = false;
        self.lead_changed(cx);
    }

    // ---- Opening and closing ----------------------------------------------------

    pub(super) fn split_label(&self) -> &'static str {
        if self.lead_right && self.beside.is_some() { "Open in left pane" } else { "Open in right pane" }
    }

    /// Open `item` in the other pane. Keep the current document in place.
    /// An arrow-key preview in the binder is the exception. In that case
    /// restore the previous document before putting the preview beside it.
    pub(super) fn open_to_side(&mut self, item: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane.open.is_none() || !item.opens() || self.is_beside(&item) {
            return self.open_item(item, true, window, cx);
        }
        if self.is_open(&item) {
            if self.pane.places.is_visited() || !self.can_travel(true, cx) {
                return self.choose_companion(window, cx);
            }
            let again = item.clone();
            if !self.may_open(move |this, window, cx| this.open_to_side(again, window, cx), window, cx) {
                return;
            }
            self.travel(true, false, window, cx);
            if self.is_open(&item) {
                return self.choose_companion(window, cx);
            }
        }
        if !self.flush_typing(cx) { return; }
        let from = self.document_at(cx);
        let splitting = self.beside.is_none();
        if !splitting {
            self.switch_pane(window, cx);
        } else {
            if !matches!(self.pane.open.as_ref().map(|o| &o.doc), Some(super::Doc::Entity(_))) {
                self.save_now(cx);
            }
            let left = std::mem::replace(&mut self.pane, Pane::new(window, cx));
            self.beside = Some(Box::new(left));
            self.lead_right = true;
        }
        self.open_item(item.clone(), true, window, cx);
        if splitting && self.is_open(&item) {
            self.start_pane_motion(true, true, window, cx);
        }
        if self.is_open(&item) && let (Some(document_id), Some(doc)) = (from, self.manuscript()) {
            doc.reveal(&document_id, cx);
            self.pane.story_selection = self.view_selection(cx);
            self.select_open_in_binder(cx);
            self.inspector_dirty = true;
        }
        self.focus_open(window, cx);
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// The binder's selection, beside the open document.
    fn on_open_to_side(&mut self, _: &OpenToSide, window: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx).filter(BinderRef::opens) {
            Some(item) => self.open_to_side(item, window, cx),
            None => self.report("Select something to open in the binder first.".into(), cx),
        }
    }

    fn on_close_pane(&mut self, _: &ClosePane, window: &mut Window, cx: &mut Context<Self>) {
        self.close_pane(window, cx);
    }

    /// Close the pane that leads, keeping its document as the writer left it.
    pub(super) fn close_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.beside.is_none() {
            return self.report("There is only one pane.".into(), cx);
        }
        if !self.may_open(|this, window, cx| this.close_pane(window, cx), window, cx) {
            return;
        }
        let right = self.lead_right;
        let visible = self.shows_both();
        self.view_states = self.current_view_states(cx);
        if let Some(left) = self.pane.open.take() {
            if left.target == BinderRef::Import {
                self.import = None;
            }
            self.keep_left(left, cx);
        }
        self.drop_lead(cx);
        if visible {
            self.start_pane_motion(right, false, window, cx);
        }
        self.focus_open(window, cx);
        self.persist_ui_state(cx);
    }

    fn on_focus_other_pane(&mut self, _: &FocusOtherPane, window: &mut Window, cx: &mut Context<Self>) {
        if self.beside.is_none() {
            return self.report("There is only one pane. Open something to the side first.".into(), cx);
        }
        self.switch_pane(window, cx);
        self.focus_open(window, cx);
    }

    pub(super) fn pane_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        Self::place_actions(div, cx)
            .on_action(cx.listener(|this, _: &SplitPane, window, cx| this.choose_companion(window, cx)))
            .on_action(cx.listener(Self::on_open_to_side))
            .on_action(cx.listener(Self::on_close_pane))
            .on_action(cx.listener(Self::on_focus_other_pane))
    }

    // ---- Between runs -----------------------------------------------------------

    /// The second pane, as it was when the app last ran.
    pub(super) fn restore_panes(&mut self, restored: &UiState, window: &mut Window, cx: &mut Context<Self>) {
        let beside = restored.beside.as_deref().and_then(BinderRef::parse);
        let Some(item) = beside.filter(|item| item.opens() && self.exists(item) && !self.is_open(item)) else { return };
        if self.pane.open.is_none() {
            return;
        }
        self.beside = Some(Box::new(Pane::new(window, cx)));
        self.lead_right = restored.lead_right;
        self.in_other_pane(cx, |this, cx| {
            this.open_item(item, false, window, cx);
            this.pane.places.visited();
        });
        if self.beside.as_ref().is_some_and(|pane| pane.open.is_none()) {
            self.beside = None;
        }
    }

    pub(super) fn save_panes_to(&self, state: &mut UiState) {
        state.beside = self.beside.as_ref().and_then(|pane| pane.target()).map(|item| item.id().to_string());
        state.lead_right = self.lead_right && self.beside.is_some();
    }
}
