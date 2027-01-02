//! Manuscript views in the workspace (`docs/design/ui/views/manuscript.md`).
//! Mirror the selected item in the binder without opening it so Rename,
//! Delete and Move up can act on it while the planning view stays open.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::DocumentMeta;

use super::{Doc, OpenDoc, Workspace};
use crate::binder::{BinderRef, ManuscriptView};
use crate::manuscript::{ItemRef, ManuscriptDoc};
use crate::manuscript::corkboard::Corkboard;
use crate::manuscript::model::Filters;
use crate::manuscript::outline::OutlineView;
use crate::manuscript::reading::ReadingView;
use crate::story::thread_graph::ThreadGraph;
use crate::story::{DocumentPicker, StoryEvent};

actions!(
    workspace,
    [
        /// Open the corkboard: a card for each folder or document.
        OpenCorkboard,
        /// Open the outline: a tree of folders and documents.
        OpenOutline,
        /// Read the whole manuscript as one page.
        OpenReading,
    ]
);

impl Workspace {
    /// Open a manuscript view without a folder scope.
    pub(super) fn open_manuscript(
        &mut self,
        view: ManuscriptView,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_manuscript_at(BinderRef::Manuscript(view), focus, None, window, cx);
    }

    /// Open a view scoped to a manuscript folder.
    pub(super) fn open_section(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_manuscript_at(BinderRef::Section(id), focus, None, window, cx);
    }

    /// Open a view of the manuscript, or a section of it.
    fn open_manuscript_at(&mut self, target: BinderRef, focus: bool, requested: Option<ManuscriptView>, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_open(&target, window, cx) {
            if let Some(view) = requested {
                return self.switch_manuscript(view, window, cx);
            }
        } else {
            let again = target.clone();
            let again = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.open_manuscript_at(again, focus, requested, window, cx);
            };
            if !self.may_open(again, window, cx) {
                return;
            }
            let previous = self.manuscript().cloned();
            let from = self.document_at(cx);
            let kept = if let BinderRef::Manuscript(view) = target {
                self.manuscript_doc.last = view;
                self.manuscript_doc.take(view)
            } else {
                self.kept.take(&target)
            };
            let kept = kept.filter(|open| {
                requested.is_none_or(|view| matches!(&open.doc, Doc::Manuscript(doc) if doc.view() == view))
            });
            let open = match kept {
                Some(open) => open,
                None => {
                    let view = if let BinderRef::Manuscript(view) = &target {
                        *view
                    } else {
                        requested.unwrap_or(ManuscriptView::Reading)
                    };
                    self.new_manuscript_view(target, view, window, cx)
                }
            };
            self.set_open(open, cx);
            // A kept view missed what changed since.
            if let Some(ManuscriptDoc::Corkboard(board)) = self.manuscript() {
                board.update(cx, |board, _| board.reset_selection());
            }
            self.refresh_open_view(cx);
            if let Some(ManuscriptDoc::Reading(view)) = self.manuscript().cloned() {
                self.mount_reading_editors(&view, window, cx);
            }
            self.follow_manuscript(previous.as_ref(), from.as_ref(), cx);
            self.pane.story_selection = self.view_selection(cx);
            self.inspector_dirty = true;
            if let Some(section @ BinderRef::Section(_)) = self.pane.target()
                && matches!(self.manuscript(), Some(ManuscriptDoc::Reading(_)))
            {
                self.select_in_current_tab(section, cx);
            } else {
                self.select_open_in_binder(cx);
            }
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    fn follow_manuscript(
        &mut self,
        previous: Option<&ManuscriptDoc>,
        from: Option<&Slug>,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.manuscript().cloned() else { return };
        if let Some(previous) = previous && previous.is_corkboard_or_outline() && doc.is_corkboard_or_outline() {
            doc.follow(previous, cx);
            return;
        }
        if let ManuscriptDoc::Reading(draft) = &doc && previous.is_some() {
            draft.update(cx, |draft, cx| draft.follow_plan(from, cx));
        } else if let Some(document_id) = from {
            doc.reveal(document_id, cx);
        }
    }

    pub(super) fn document_at(&self, cx: &App) -> Option<Slug> {
        self.open_document_id().cloned().or_else(|| self.manuscript()?.place(cx))
    }

    /// Switching views on a container section keeps that section as the pane's
    /// document. The Manuscript tab can open the unscoped views.
    pub(super) fn switch_manuscript(&mut self, view: ManuscriptView, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BinderRef::Section(id)) = self.pane.target() else {
            if view != ManuscriptView::Reading
                && let Some(parent) = self.open_document_id().and_then(|id| self.project.document_parent(id))
            {
                return self.open_manuscript_at(BinderRef::Section(parent.id.clone()), true, Some(view), window, cx);
            }
            return self.open_manuscript(view, true, window, cx);
        };
        let is_container = self
            .project
            .structure
            .section(id)
            .is_some_and(|s| !s.is_file(self.project.levels()));
        if !is_container {
            return self.open_manuscript(view, true, window, cx);
        }
        if self.manuscript().is_some_and(|d| d.view() == view) {
            return self.focus_open(window, cx);
        }
        let target = BinderRef::Section(id.clone());
        if !self.may_open(move |this, window, cx| this.switch_manuscript(view, window, cx), window, cx) {
            return;
        }
        let previous = self.manuscript().cloned();
        let from = self.document_at(cx);
        self.view_states = self.current_view_states(cx);
        let open = self.new_manuscript_view(target, view, window, cx);
        self.pane.open = Some(open);
        self.refresh_open_view(cx);
        self.follow_manuscript(previous.as_ref(), from.as_ref(), cx);
        self.pane.story_selection = self.view_selection(cx);
        self.inspector_dirty = true;
        self.select_open_in_binder(cx);
        self.focus_open(window, cx);
        cx.notify();
    }

    pub(super) fn show_in_folder(&mut self, item: &ItemRef, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.manuscript().filter(|doc| doc.is_corkboard_or_outline()).cloned() else { return };
        let structure = &self.project.structure;
        let section = match item {
            ItemRef::Document(id) => structure.section_of(id),
            ItemRef::Section(id) => structure.section(id),
        };
        let Some(section) = section else { return };
        let parent = section.parent.clone();
        doc.finish_edits(cx);
        if self.planning.filters.active() {
            self.filter_documents(Filters::default(), cx);
        }
        self.scope_manuscript(parent, window, cx);
        match &doc {
            ManuscriptDoc::Corkboard(board) => board.update(cx, |board, cx| board.use_contents(cx)),
            ManuscriptDoc::Outline(outline) => outline.update(cx, |outline, cx| outline.restore_order(cx)),
            ManuscriptDoc::Reading(_) | ManuscriptDoc::Threads(_) => return,
        }
        match item {
            ItemRef::Document(id) => doc.reveal(id, cx),
            ItemRef::Section(id) => doc.reveal_section(id, cx),
        }
        self.pane.story_selection = self.view_selection(cx);
        self.inspector_dirty = true;
        self.select_open_in_binder(cx);
    }

    /// Change the planning scope. `None` means Project root.
    pub(super) fn scope_manuscript(&mut self, section: Option<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.manuscript().filter(|doc| doc.is_corkboard_or_outline()) else { return };
        let view = doc.view();
        if let Some(id) = &section
            && !self
                .project
                .structure
                .section(id)
                .is_some_and(|s| !s.is_file(self.project.levels()))
        {
            return;
        }
        let returning = self.pane.target().and_then(|target| {
            let BinderRef::Section(id) = target else { return None };
            let structure = &self.project.structure;
            structure.ancestors(id).into_iter().chain(structure.section(id))
                .find(|child| child.parent == section)
                .map(|child| child.id.clone())
        });
        let target = match section {
            Some(id) => BinderRef::Section(id),
            None => BinderRef::Manuscript(view),
        };
        if self.pane.target() == Some(&target) {
            return self.focus_open(window, cx);
        }
        doc.finish_edits(cx);
        self.leave_place(cx);
        if let Some(open) = &mut self.pane.open {
            open.target = target;
        }
        self.refresh_open_view(cx);
        if let (Some(id), Some(doc)) = (returning, self.manuscript()) {
            doc.reveal_section(&id, cx);
        }
        self.pane.story_selection = self.view_selection(cx);
        self.inspector_dirty = true;
        self.select_open_in_binder(cx);
        self.focus_open(window, cx);
        cx.notify();
    }

    fn new_manuscript_view(&mut self, target: BinderRef, view: ManuscriptView, window: &mut Window, cx: &mut Context<Self>) -> OpenDoc {
        let state = self.view_states.get(view.key()).cloned().unwrap_or_default();
        fn events<V: EventEmitter<StoryEvent>>(
            view: &Entity<V>,
            window: &Window,
            cx: &mut Context<Workspace>,
        ) -> Subscription {
            cx.subscribe_in(view, window, |this, view, event, window, cx| {
                this.on_story_event(view.entity_id(), event, window, cx);
            })
        }
        let scope = if let BinderRef::Section(id) = &target { Some(id) } else { None };
        let (doc, subscription) = match view {
            ManuscriptView::Corkboard => {
                let v = cx.new(|cx| Corkboard::new(&self.project, &self.pane.pending_meta, scope, &state, cx));
                let s = events(&v, window, cx);
                (ManuscriptDoc::Corkboard(v), s)
            }
            ManuscriptView::Outline => {
                let v = cx.new(|cx| {
                    let mut v = OutlineView::new(&self.project, &self.pane.pending_meta, scope, self.pane.outline_expansion.clone(), cx);
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (ManuscriptDoc::Outline(v), s)
            }
            ManuscriptView::Threads => {
                let filters = self.planning.filters.clone();
                let v = cx.new(|cx| {
                    ThreadGraph::new_scoped(&self.project, scope.cloned(), filters, &self.pane.pending_meta, &state, cx)
                });
                let s = events(&v, window, cx);
                (ManuscriptDoc::Threads(v), s)
            }
            ManuscriptView::Reading => {
                let section = scope.cloned();
                let v = cx.new(|cx| ReadingView::new(&self.project, section, cx));
                cx.observe(&v, |_, _, cx| cx.notify()).detach();
                let s = events(&v, window, cx);
                self.mount_reading_editors(&v, window, cx);
                (ManuscriptDoc::Reading(v), s)
            }
        };
        OpenDoc { target, doc: Doc::Manuscript(doc), _subscription: subscription }
    }

    pub(super) fn manuscript(&self) -> Option<&ManuscriptDoc> {
        let Doc::Manuscript(doc) = &self.pane.open.as_ref()?.doc else { return None };
        Some(doc)
    }

    pub(super) fn draft_binder_row(&self, cx: &App) -> Option<(EntityId, SharedString)> {
        let ManuscriptDoc::Reading(view) = self.manuscript()? else { return None };
        let id = view.read(cx).current_document()?;
        Some((view.entity_id(), BinderRef::Document(id.clone()).id()))
    }

    /// A kept view picks this up on opening. Both visible views follow now.
    pub(super) fn filter_documents(&mut self, filters: Filters, cx: &mut Context<Self>) {
        self.planning.filters = filters;
        self.refresh_planning(cx);
    }

    pub(super) fn refresh_planning(&self, cx: &mut Context<Self>) {
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            if let Doc::Manuscript(doc) = &open.doc
                && (doc.is_corkboard_or_outline() || matches!(doc, ManuscriptDoc::Threads(_)))
            {
                doc.project_changed(&self.project, &self.pane.pending_meta, &self.planning, &open.target, cx);
            }
        }
    }

    /// Reveal the created or restored document even if a planning filter hides it.
    pub(super) fn reveal_created_document(&mut self, document_id: &Slug, cx: &mut Context<Self>) {
        let Some(doc) = self.manuscript().filter(|doc| doc.is_corkboard_or_outline()).cloned() else { return };
        if self.planning.filters.active() && !doc.shows(document_id, cx) {
            self.filter_documents(Filters::default(), cx);
        }
        doc.reveal(document_id, cx);
    }

    /// Select the active item in the binder.
    pub(super) fn select_open_in_binder(&self, cx: &mut Context<Self>) {
        let Some(target) = self.pane.target() else { return };
        let selection = if self.manuscript().is_some() { self.pane.story_selection.as_ref() } else { None };
        self.select_in_current_tab(selection.unwrap_or(target), cx);
    }

    /// Whether the item is selected in a manuscript view.
    pub(super) fn is_manuscript_selection(&self, item: &BinderRef) -> bool {
        self.manuscript().is_some() && self.pane.story_selection.as_ref() == Some(item)
    }

    /// Focus the new document in the active planning view.
    pub(super) fn show_new_document(&mut self, document_id: &Slug, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.manuscript().filter(|doc| doc.is_corkboard_or_outline()).cloned() else { return false };
        self.reveal_created_document(document_id, cx);
        if !doc.shows(document_id, cx) {
            return false;
        }
        doc.edit_new(window, cx);
        true
    }

    /// Show document metadata edits immediately and save them after a pause.
    pub(super) fn document_meta_edited(&mut self, meta: &DocumentMeta, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.pane.pending_meta.get(&meta.id).or_else(|| self.project.document(&meta.id).map(|s| s.meta()));
        let Some(before) = before else { return };
        // A new time is resolved at once, beside the field.
        let continuity_changed = before.time != meta.time || before.pov != meta.pov;
        self.pane.pending_meta.insert(meta.id.clone(), meta.clone());
        if continuity_changed {
            self.inspector_dirty = true;
        }
        if self.manuscript().is_some() {
            self.refresh_open_view(cx);
        }
        self.schedule_save(window, cx);
    }

    pub(super) fn section_synopsis_edited(&mut self, id: &Slug, synopsis: &str, cx: &mut Context<Self>) {
        if let Err(e) = self.project.set_section_synopsis(id, synopsis) {
            return self.report_error(e, cx);
        }
        self.inspector_dirty = true;
        self.refresh_open_view(cx);
        self.schedule_commit(cx);
    }

    /// Insert a blank document directly in `section` at index `at` (e.g., from
    /// a corkboard ghost card or context menu).
    pub(super) fn insert_scene_at(
        &mut self,
        section: &Slug,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = longhand_core::scene::UNTITLED.to_owned();
        let result = self.project.create_scene_from_template_titled(section, at, &title, None);
        self.created_document(result, window, cx);
    }


    /// Move documents together into `section` starting at `at`, preserving
    /// manuscript order. The first document identifies the move in the preview.
    pub(super) fn place_documents(
        &mut self,
        document_ids: &[Slug],
        section: &Slug,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if document_ids.is_empty() {
            return;
        }
        if let [single] = document_ids {
            let landing = super::binder_panel::Landing::Scene { section: section.clone(), at };
            return self.land(&BinderRef::Document(single.clone()), landing, window, cx);
        }
        self.save_now(cx);
        let proposed = self.project.plan_documents_placement(document_ids, section, at);
        if let Some(first) = document_ids.first() {
            self.preview_move(&BinderRef::Document(first.clone()), proposed, window, cx);
        }
    }

    /// Choose the POV or the threads of the document selected in the outline,
    /// with the inspector's pickers.
    pub(super) fn pick_for_document(&mut self, what: DocumentPicker, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_inspector(window, cx);
        self.inspector.update(cx, |inspector, cx| match what {
            DocumentPicker::Pov => inspector.pick_pov(window, cx),
            DocumentPicker::Threads => inspector.pick_threads(window, cx),
        });
    }

    /// A click on the name of the binder's Manuscript row: the view shown last.
    pub(super) fn click_manuscript_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Already open, beside: whichever view it shows.
        let shown = |target: Option<&BinderRef>| match target {
            Some(BinderRef::Manuscript(view)) => Some(*view),
            _ => None,
        };
        let beside = self.beside.as_ref().and_then(|pane| shown(pane.target()));
        let view = shown(self.pane.target()).or(beside).unwrap_or(self.manuscript_doc.last);
        self.open_manuscript(view, false, window, cx);
        if self.is_open(&BinderRef::Manuscript(view))
            && let Some(ManuscriptDoc::Reading(draft)) = self.manuscript().cloned()
        {
            draft.update(cx, |draft, cx| draft.clear_active_document(cx));
        }
        self.focus_open(window, cx);
        if matches!(self.pane.target(), Some(BinderRef::Manuscript(_))) {
            self.select_in_current_tab(&crate::binder::MANUSCRIPT, cx);
        }
    }

    pub(super) fn manuscript_doc_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(|this, _: &OpenCorkboard, window, cx| {
            this.switch_manuscript(ManuscriptView::Corkboard, window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenOutline, window, cx| {
            this.switch_manuscript(ManuscriptView::Outline, window, cx);
        }))
        .on_action(cx.listener(|this, _: &super::OpenThreads, window, cx| {
            this.switch_manuscript(ManuscriptView::Threads, window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenReading, window, cx| {
            this.switch_manuscript(ManuscriptView::Reading, window, cx);
        }))
    }
}
