//! The Story document in the workspace
//! (`docs/design/ui/views/story-switcher.md`): one document with five views
//! (the timeline, the knowledge matrix, the threads, the findings and
//! Progress), the dropdown between them, and what the writer left in each.
//!
//! Each view is a document of its own here (`BinderRef::View`), kept by
//! [`Views`].

use gpui_kit::*;
use longhand_core::Slug;

use super::views::Views;
use super::{Doc, OpenDoc, OpenKnowledge, OpenThreads, OpenTimeline, Workspace};
use crate::binder::{self, BinderRef, StoryView};
use crate::manuscript::ManuscriptDoc;
use crate::story::StoryEvent;
use crate::story::findings_view::FindingsView;
use crate::story::knowledge_view::KnowledgeView;
use crate::story::thread_graph::ThreadGraph;
use crate::story::timeline_view::TimelineView;

actions!(
    workspace,
    [
        /// Open the findings: problems found in the story, by agents and by you.
        OpenFindings,
        /// Choose a view of the Story document by name.
        OpenStoryView,
    ]
);

pub(super) struct StoryDoc {
    pub(super) views: Views<StoryView>,
    pub(super) resume_view: Option<(BinderRef, Entity<super::datasets::Browser>)>,
    pub(super) datasets: Option<WeakEntity<super::datasets::Browser>>,
}

impl StoryDoc {
    pub(super) fn new(last: Option<&str>) -> Self {
        Self { views: Views::new(last), datasets: None, resume_view: None }
    }

    /// Tell the dropdowns how many findings are open.
    pub(super) fn set_open_findings(&self, count: usize, cx: &mut App) {
        let count = (count > 0).then(|| (StoryView::Findings, format!("{count} open").into()));
        self.views.set_count(count.as_ref(), cx);
    }
}

impl Workspace {
    /// Open the Story document at a view.
    pub(super) fn open_view(&mut self, view: StoryView, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.show_open(&BinderRef::View(view), window, cx) {
            if !self.may_open(move |this, window, cx| this.open_view(view, focus, window, cx), window, cx) {
                return;
            }
            self.story_doc.views.last = view;
            let open = match self.story_doc.views.take(view) {
                Some(open) => open,
                None => self.new_view(view, window, cx),
            };
            self.set_open(open, cx);
            // A kept view missed what changed since.
            self.refresh_open_view(cx);
            // The view starts with a row selected: the inspector shows it
            // from the start, not only once the selection moves.
            self.pane.story_selection = self.view_selection(cx);
            self.inspector_dirty = true;
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    fn new_view(&mut self, view: StoryView, window: &mut Window, cx: &mut Context<Self>) -> OpenDoc {
        let state = self.view_states.get(view.key()).cloned().unwrap_or_default();
        let open = |this: &mut Self, view, window: &mut Window, cx: &mut Context<Self>| {
            this.open_view(view, true, window, cx);
        };
        let (switcher, picked) = self.new_switcher(view, BinderRef::View(view), open, window, cx);
        self.story_doc.views.add_switcher(view, switcher.clone());
        self.story_doc.set_open_findings(self.project.open_findings(), cx);
        fn events<V: EventEmitter<StoryEvent>>(
            view: &Entity<V>,
            window: &Window,
            cx: &mut Context<Workspace>,
        ) -> Subscription {
            cx.subscribe_in(view, window, |this, view, event, window, cx| {
                this.on_story_event(view.entity_id(), event, window, cx);
            })
        }
        let (doc, subscription) = match view {
            StoryView::Timeline => {
                let v = cx.new(|cx| {
                    let mut v = TimelineView::new(&self.project, window, cx);
                    v.set_switcher(switcher);
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (Doc::Timeline(v), s)
            }
            StoryView::Knowledge => {
                let v = cx.new(|cx| {
                    let mut v = KnowledgeView::new(&self.project, window, cx);
                    v.set_switcher(switcher);
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (Doc::Knowledge(v), s)
            }
            StoryView::Threads => {
                let v = cx.new(|cx| {
                    let mut v = ThreadGraph::new(&self.project, window, cx);
                    v.set_switcher(switcher);
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (Doc::Threads(v), s)
            }
            StoryView::Findings => {
                let scene = self.last_scene();
                let v = cx.new(|cx| {
                    let mut v = FindingsView::new(&self.project, cx);
                    v.set_switcher(switcher);
                    v.set_open_scene(scene, cx);
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (Doc::Findings(v), s)
            }
            StoryView::Progress => {
                let v = self.new_progress_view(window, cx);
                v.update(cx, |v, _| v.set_switcher(switcher));
                let s = events(&v, window, cx);
                (Doc::Progress(v), s)
            }
        };
        OpenDoc { target: BinderRef::View(view), doc, _subscription: Subscription::join(subscription, picked) }
    }

    /// Give the open document what the project is now, if it's a view.
    pub(super) fn refresh_open_view(&mut self, cx: &mut Context<Self>) {
        let last_scene = self.last_scene();
        let Some(open) = &self.pane.open else { return };
        match &open.doc {
            Doc::Timeline(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
            Doc::Knowledge(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
            Doc::Threads(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
            Doc::Findings(v) => v.update(cx, |v, cx| {
                v.set_open_scene(last_scene, cx);
                v.project_changed(&self.project, cx);
            }),
            Doc::Progress(_) => self.refresh_progress(cx),
            Doc::Manuscript(doc) => {
                // A chapter can have got another id.
                if let (BinderRef::Section(id), ManuscriptDoc::Reading(v)) = (&open.target, doc) {
                    v.update(cx, |v, _| v.set_section(id.clone()));
                }
                doc.project_changed(&self.project, &self.pending_meta, &self.planning, &open.target, cx);
            }
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Editorial(_) | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Import(_) => {}
        }
    }

    /// The scene open last, and its title: the Findings view's "In the open
    /// scene".
    fn last_scene(&self) -> Option<(Slug, String)> {
        self.recent_items.iter().find_map(|id| {
            let Some(BinderRef::Scene(id)) = BinderRef::parse(id) else { return None };
            let title = self.project.scene(&id)?.meta().title.clone();
            Some((id, title))
        })
    }

    /// What the open story view has selected, if a view is open.
    pub(super) fn view_selection(&self, cx: &App) -> Option<BinderRef> {
        match &self.pane.open.as_ref()?.doc {
            Doc::Timeline(v) => v.read(cx).selected(),
            Doc::Knowledge(v) => v.read(cx).selected(),
            Doc::Threads(v) => v.read(cx).selected(),
            Doc::Findings(v) => v.read(cx).selected(),
            Doc::Manuscript(doc) => doc.selected(cx),
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Editorial(_) | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
            | Doc::Import(_) => None,
        }
    }

    /// Open the Story document at the view shown last.
    pub(super) fn open_story(&mut self, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Already open: whichever view it shows.
        if self.beside.as_ref().is_some_and(|pane| matches!(pane.target(), Some(BinderRef::View(_))))
            && !matches!(self.pane.target(), Some(BinderRef::View(_)))
        {
            self.switch_pane(window, cx);
        }
        if let Some(BinderRef::View(_)) = self.pane.target() {
            if focus {
                self.focus_open(window, cx);
            }
            return;
        }
        self.open_view(self.story_doc.views.last, focus, window, cx);
    }

    /// A click on a binder row that opens a document in the last-focused pane.
    pub(super) fn click_row_name(&mut self, row: BinderRef, twice: bool, window: &mut Window, cx: &mut Context<Self>) {
        if row == binder::MANUSCRIPT {
            self.click_manuscript_row(window, cx);
        } else if row.in_story() {
            self.click_story_row(row, twice, window, cx);
        } else {
            self.open_item(row.clone(), true, window, cx);
            if self.is_open(&row) {
                self.select_open_in_binder(cx);
            }
        }
    }

    /// A click on the name of the Story row or a row under it: the view that
    /// shows it, with the record selected in it. `twice` (a double-click)
    /// opens the record's own sheet.
    pub(super) fn click_story_row(&mut self, row: BinderRef, twice: bool, window: &mut Window, cx: &mut Context<Self>) {
        if twice && matches!(row, BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_)) {
            self.open_item(row, true, window, cx);
        } else if let Some(view) = row.story_view() {
            self.open_story_row(row, view, window, cx);
        } else {
            self.open_story(true, window, cx);
        }
    }

    /// Open the `view` of a row under the Story row: a group, or a record,
    /// which is selected in the view.
    pub(super) fn open_story_row(
        &mut self,
        row: BinderRef,
        view: StoryView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let BinderRef::Finding(id) = row {
            return self.open_finding(id, true, window, cx);
        }
        self.open_view(view, true, window, cx);
        // Not if the open document couldn't be left.
        let Some(open) = self.pane.open.as_ref().filter(|open| open.target == BinderRef::View(view)) else { return };
        match (&open.doc, &row) {
            (Doc::Timeline(v), BinderRef::Event(id)) => v.update(cx, |v, cx| v.reveal(id, cx)),
            (Doc::Knowledge(v), BinderRef::Fact(id)) => v.update(cx, |v, cx| v.reveal(id, cx)),
            (Doc::Threads(v), BinderRef::Thread(id)) => v.update(cx, |v, cx| v.reveal_thread(id, cx)),
            _ => {}
        }
        self.pane.story_selection = self.view_selection(cx);
        self.inspector_dirty = true;
        self.select_in_binder(&row, cx);
        cx.notify();
    }

    /// The selection moved in the open view: if the binder has a record
    /// selected, it goes along, so a command there (Rename, Delete) is about
    /// what the view shows. In the Manuscript document it always does.
    pub(super) fn follow_in_binder(&mut self, selection: Option<&BinderRef>, cx: &mut Context<Self>) {
        if self.manuscript().is_some() {
            return self.select_open_in_binder(cx);
        }
        let (Some(selection), Some(target)) = (selection, self.target(cx)) else { return };
        if target.story_view().is_none() || matches!(target, BinderRef::Group(_)) {
            return;
        }
        // Another kind of record, or a scene: the Story row, rather than
        // opening a group the writer didn't, or the scene.
        let same_kind = std::mem::discriminant(selection) == std::mem::discriminant(&target);
        self.select_in_binder(if same_kind { selection } else { &BinderRef::Story }, cx);
    }

    /// Open the findings with one selected.
    pub(super) fn open_finding(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_view(StoryView::Findings, focus, window, cx);
        let Some(Doc::Findings(view)) = self.pane.open.as_ref().map(|open| &open.doc) else { return };
        view.update(cx, |view, cx| view.reveal(&id, cx));
        self.pane.story_selection = self.view_selection(cx);
        self.inspector_dirty = true;
        self.select_in_binder(&BinderRef::Finding(id), cx);
    }

    // ---- Commands -----------------------------------------------------------

    pub(super) fn story_doc_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(|this, _: &OpenTimeline, window, cx| {
            this.open_view(StoryView::Timeline, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenKnowledge, window, cx| {
            this.open_view(StoryView::Knowledge, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenThreads, window, cx| {
            this.open_view(StoryView::Threads, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenFindings, window, cx| {
            this.open_view(StoryView::Findings, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &super::OpenProgress, window, cx| {
            this.open_view(StoryView::Progress, true, window, cx);
        }))
        .on_action(cx.listener(Self::on_datasets))
        .on_action(cx.listener(Self::on_new_view))
        .on_action(cx.listener(Self::on_custom_views))
        .on_action(cx.listener(Self::on_open_story_view))
    }

    /// Drop the dropdown down, in the Story document.
    fn on_open_story_view(&mut self, _: &OpenStoryView, window: &mut Window, cx: &mut Context<Self>) {
        self.open_story(true, window, cx);
        // Not if the open document couldn't be left.
        let Some(BinderRef::View(view)) = self.pane.target() else { return };
        if let Some(switcher) = self.story_doc.views.switcher(*view).cloned() {
            switcher.update(cx, |switcher, cx| switcher.open(window, cx));
        }
    }
}
