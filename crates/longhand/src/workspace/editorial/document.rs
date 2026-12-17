//! The five Editorial destinations use normal pane navigation. Their
//! previews stay private until an explicit save.

use gpui_kit::*;
use longhand_core::editorial::Guide;
use std::ops::Range;

use super::super::{Doc, OpenDoc, SaveState, Workspace, checks::Checks, rules::Panel};
use super::GuideEditor;
use crate::binder::{BinderRef, Editorial};

/// Report a draft change to the pane that owns it, even after focus moves.
pub(in crate::workspace) struct Dirty(pub bool);

impl EventEmitter<Dirty> for GuideEditor {}
impl EventEmitter<Dirty> for Checks {}
impl EventEmitter<Dirty> for Panel {}

#[derive(Clone)]
pub(in crate::workspace) enum EditorialDoc {
    Guide(Entity<GuideEditor>),
    Checks(Entity<Checks>),
    Rules(Entity<Panel>),
}

impl EditorialDoc {
    pub(in crate::workspace) fn entity_id(&self) -> EntityId {
        match self {
            Self::Guide(v) => v.entity_id(),
            Self::Checks(v) => v.entity_id(),
            Self::Rules(v) => v.entity_id(),
        }
    }

    pub(in crate::workspace) fn element(&self) -> AnyElement {
        let content = match self {
            Self::Guide(v) => v.clone().into_any_element(),
            Self::Checks(v) => v.clone().into_any_element(),
            Self::Rules(v) => v.clone().into_any_element(),
        };
        div().size_full().p_3().child(content).into_any_element()
    }

    pub(in crate::workspace) fn focus(&self, window: &mut Window, cx: &mut App) {
        let focus = match self {
            Self::Guide(v) => v.read(cx).focus_handle(cx),
            Self::Checks(v) => v.read(cx).focus_handle(cx),
            Self::Rules(v) => v.read(cx).focus_handle(cx),
        };
        focus.focus(window, cx);
    }

    pub(in crate::workspace) fn save(&self, window: &mut Window, cx: &mut App) -> bool {
        match self {
            Self::Guide(v) => v.update(cx, GuideEditor::save),
            Self::Checks(v) => v.update(cx, Checks::save),
            Self::Rules(v) => v.update(cx, |p, cx| p.save(window, cx)),
        }
    }
}

impl Workspace {
    pub(in crate::workspace) fn editorial_source(&self, cx: &App) -> Option<longhand_core::Slug> {
        self.scene_at(cx).or_else(|| self.panes().find_map(|p| p.open.as_ref()?.scene_id().cloned()))
    }

    pub(in crate::workspace) fn open_editorial(
        &mut self,
        view: Editorial,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = BinderRef::Editorial(view);
        if !self.show_open(&target, window, cx) {
            if !self.may_open(move |ws, w, cx| ws.open_editorial(view, focus, w, cx), window, cx) {
                return;
            }
            let (doc, subscription) = match view {
                Editorial::Guide(guide) => {
                    let root = self.project.root().to_owned();
                    let workspace = cx.entity().downgrade();
                    let v = cx.new(|cx| {
                        let mut guide = GuideEditor::new(guide, root, workspace, window, cx);
                        guide.source = self.editorial_source(cx);
                        guide
                    });
                    let subscription = cx.subscribe(&v, Self::editorial_draft);
                    (EditorialDoc::Guide(v), subscription)
                }
                Editorial::Checks => {
                    let v = self.checks_view(cx);
                    let subscription = cx.subscribe(&v, Self::editorial_draft);
                    (EditorialDoc::Checks(v), subscription)
                }
                Editorial::Rules => {
                    let v = self.rules_view(window, cx);
                    let subscription = cx.subscribe(&v, Self::editorial_draft);
                    (EditorialDoc::Rules(v), subscription)
                }
            };
            self.set_open(OpenDoc { target, doc: Doc::Editorial(doc), _subscription: subscription }, cx);
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    fn editorial_draft<T: 'static>(&mut self, source: Entity<T>, dirty: &Dirty, cx: &mut Context<Self>) {
        let id = source.entity_id();
        let pane = if self.is_doc_beside(id) { self.beside.as_deref_mut() } else { Some(&mut self.pane) };
        if let Some(pane) = pane
            && pane.open.as_ref().is_some_and(|o| o.doc.entity_id() == id)
        {
            pane.save_state = if dirty.0 { SaveState::Pending } else { SaveState::Saved };
            cx.notify();
        }
    }

    /// Only the saved guidance participates in project search. Never
    /// select unrelated words in an unsaved or externally modified draft.
    pub(in crate::workspace) fn open_guide_match(
        &mut self,
        guide: Guide,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = Editorial::Guide(guide);
        if !self.show_open(&BinderRef::Editorial(view), window, cx) {
            let retry = range.clone();
            if !self.may_open(move |ws, w, cx| ws.open_guide_match(guide, retry, w, cx), window, cx) {
                return;
            }
            self.open_editorial(view, true, window, cx);
        }
        if let Some(Doc::Editorial(EditorialDoc::Guide(v))) = self.pane.open.as_ref().map(|o| &o.doc) {
            v.update(cx, |v, cx| v.select_match(range, window, cx));
        }
    }
}

impl GuideEditor {
    fn select_match(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        if Some(&text) != self.before.as_ref()
            || text.get(range.clone()).is_none()
            || !self.guide.read(&self.root).is_ok_and(|current| current == self.before)
        {
            self.message = "This document changed. Save and search again.".into();
            return cx.notify();
        }
        self.preview = None;
        let fields = [Some(&self.input), self.managed.as_ref(), self.tail.as_ref()];
        let mut start = 0;
        for field in fields.into_iter().flatten() {
            let end = start + field.read(cx).value().len();
            if range.start >= start && range.end <= end {
                field.update(cx, |field, cx| {
                    field.focus_handle(cx).focus(window, cx);
                    field.set_selected_range(range.start - start..range.end - start, cx);
                });
                return cx.notify();
            }
            start = end;
        }
        self.message = "The match spans a generated section.".into();
        cx.notify();
    }
}
