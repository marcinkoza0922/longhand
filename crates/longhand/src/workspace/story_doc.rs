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
use super::{Doc, OpenDoc, OpenKnowledge, OpenTimeline, Workspace};
use crate::binder::{self, BinderRef, StoryView};
use crate::manuscript::ManuscriptDoc;
use crate::story::StoryEvent;
use crate::story::findings_view::FindingsView;
use crate::story::knowledge_view::KnowledgeView;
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

    /// No-op hook kept for callers that update the open findings count.
    pub(super) fn set_open_findings(&self, _count: usize, _cx: &mut App) {}
}

impl Workspace {
    /// Open the Story document at a view (Progress opens as a modal dialog).
    pub(super) fn open_view(&mut self, view: StoryView, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if view == StoryView::Progress {
            self.open_progress_modal(focus, window, cx);
            return;
        }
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
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (Doc::Timeline(v), s)
            }
            StoryView::Knowledge => {
                let v = cx.new(|cx| {
                    let mut v = KnowledgeView::new(&self.project, window, cx);
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (Doc::Knowledge(v), s)
            }
            StoryView::Findings => {
                let scene = self.last_scene();
                let v = cx.new(|cx| {
                    let mut v = FindingsView::new(&self.project, cx);
                    v.set_open_scene(scene, cx);
                    v.restore_view_state(&state, cx);
                    v
                });
                let s = events(&v, window, cx);
                (Doc::Findings(v), s)
            }
            StoryView::Progress => {
                let v = self.new_progress_view(window, cx);
                let s = events(&v, window, cx);
                (Doc::Progress(v), s)
            }
        };
        OpenDoc { target: BinderRef::View(view), doc, _subscription: subscription }
    }

    /// Give the open document what the project is now, if it's a view.
    pub(super) fn refresh_open_view(&mut self, cx: &mut Context<Self>) {
        let last_scene = self.last_scene();
        let Some(open) = &self.pane.open else { return };
        match &open.doc {
            Doc::Timeline(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
            Doc::Knowledge(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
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
            | Doc::History(_)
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
            Doc::Findings(v) => v.read(cx).selected(),
            Doc::Manuscript(doc) => doc.selected(cx),
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Editorial(_) | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Import(_) => None,
        }
    }

    /// A click on a binder row that opens a document in the last-focused pane,
    /// or in the other pane on `Ctrl+click` / middle-click. Clicking the title
    /// of an already-selected (and, if openable, already-open) renamable row
    /// starts inline rename.
    pub(super) fn click_row_name(
        &mut self,
        row: BinderRef,
        click_count: usize,
        to_side: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.should_rename_on_click(&row, click_count, to_side, window, cx) {
            self.begin_rename_row(row, window, cx);
            return;
        }
        if to_side && row.opens() {
            self.open_to_side(row, window, cx);
            return;
        }
        if row == binder::MANUSCRIPT {
            self.click_manuscript_row(window, cx);
        } else if !row.opens() {
            self.select_in_current_tab(&row, cx);
            self.binder.update(cx, |tree, cx| tree.focus(window, cx));
        } else {
            // Single-clicking a file keeps focus in the binder so arrow keys
            // and hjkl continue moving between items; double-click (like Enter)
            // and clicking a view focus the open pane.
            let focus_pane = click_count >= 2
                || matches!(
                    row,
                    BinderRef::View(_)
                        | BinderRef::Manuscript(_)
                        | BinderRef::Editorial(_)
                        | BinderRef::Manual
                        | BinderRef::Settings
                        | BinderRef::History
                        | BinderRef::Import
                );
            self.open_item(row.clone(), focus_pane, window, cx);
            if self.is_open(&row) {
                self.pane.places.visited();
                if matches!(row, BinderRef::Section(_)) {
                    self.select_in_current_tab(&row, cx);
                } else {
                    self.select_open_in_binder(cx);
                }
                if !focus_pane {
                    self.binder.update(cx, |tree, cx| tree.focus(window, cx));
                }
            }
        }
    }

    /// The selection moved in the open view: keep the binder selection in step
    /// for Manuscript views and matching Codex records.
    pub(super) fn follow_in_binder(&mut self, selection: Option<&BinderRef>, cx: &mut Context<Self>) {
        if self.manuscript().is_some() {
            return self.select_open_in_binder(cx);
        }
        let Some(selection) = selection else { return };
        if matches!(
            (self.pane.target(), selection),
            (Some(BinderRef::View(StoryView::Timeline)), BinderRef::Event(_))
        ) {
            self.select_in_binder(selection, cx);
        }
    }

    /// Open the findings with one selected.
    pub(super) fn open_finding(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_view(StoryView::Findings, focus, window, cx);
        let Some(Doc::Findings(view)) = self.pane.open.as_ref().map(|open| &open.doc) else { return };
        view.update(cx, |view, cx| view.reveal(&id, cx));
        self.pane.story_selection = self.view_selection(cx);
        self.inspector_dirty = true;
        self.select_in_binder(&BinderRef::View(StoryView::Findings), cx);
    }

    // ---- Commands -----------------------------------------------------------

    pub(super) fn story_doc_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(|this, _: &OpenTimeline, window, cx| {
            this.open_view(StoryView::Timeline, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenKnowledge, window, cx| {
            this.open_view(StoryView::Knowledge, true, window, cx);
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

    /// Choose a view (Timeline, Knowledge, Threads, Findings, Progress) from a picker.
    fn on_open_story_view(&mut self, _: &OpenStoryView, window: &mut Window, cx: &mut Context<Self>) {
        use crate::binder::ManuscriptView;
        use crate::picker::{Picker, PickerItem};
        let open_findings = self.project.open_findings();
        let targets = [
            BinderRef::View(StoryView::Timeline),
            BinderRef::View(StoryView::Knowledge),
            BinderRef::Manuscript(ManuscriptView::Threads),
            BinderRef::View(StoryView::Findings),
            BinderRef::View(StoryView::Progress),
        ];
        let items = vec![
            PickerItem::new("Timeline").detail("Codex › Timeline"),
            PickerItem::new("Knowledge Matrix").detail("Codex › Knowledge Matrix"),
            PickerItem::new("Threads").detail("Manuscript › Threads"),
            PickerItem::new("Findings").detail(if open_findings > 0 {
                format!("Editorial · {open_findings} open")
            } else {
                "Editorial".into()
            }),
            PickerItem::new("Progress").detail("View › Progress"),
        ];
        let this = cx.entity().downgrade();
        Picker::open(
            "Choose story view…",
            items,
            move |ix, window, cx| {
                let Some(target) = targets.get(ix).cloned() else { return };
                this.update(cx, |ws, cx| ws.open_item(target, true, window, cx)).ok();
            },
            window,
            cx,
        );
    }
}
