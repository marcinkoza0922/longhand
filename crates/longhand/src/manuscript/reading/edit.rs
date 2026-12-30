//! Inline editing inside the combined parent view:
//! mounting per-child `SceneEditor`s, tracking unsaved edits and active
//! selection, and crossing cursor boundaries between adjacent children.

use gpui_kit::*;
use longhand_core::Slug;

use super::{ReadingView, Row};
use crate::binder::BinderRef;
use crate::editor::{SceneEditor, SceneEditorEvent};
use crate::story::StoryEvent;

/// Parent views with up to this many child text files mount every inline
/// editor on open so the writer can click and edit anywhere immediately.
/// Larger views mount inline editors lazily on click.
pub const EAGER_EDITOR_LIMIT: usize = 20;

/// A view switch selects the scene for the inspector without taking keyboard
/// focus from the page (docs/spec/planning.md#plan-005).
pub(super) enum Selection {
    Revealed(Slug),
    Editing(Slug),
}

impl ReadingView {
    pub(crate) fn follow_plan(&mut self, scene: Option<&Slug>, cx: &mut Context<Self>) {
        let scene = scene.filter(|id| self.scenes.iter().any(|s| &s.id == *id));
        if let Some(id) = scene {
            self.reveal(id, cx);
        }
        // A folder or a thread has no single scene to carry over.
        self.selection = scene.or_else(|| self.top_scene()).cloned().map(Selection::Revealed);
    }

    pub(super) fn new_highlighter(cx: &mut Context<Self>) -> Entity<bool> {
        let highlighter = cx.new(|_| false);
        cx.observe(&highlighter, |_, _, cx| cx.notify()).detach();
        highlighter
    }

    /// Whether this view should mount inline editors for all its children up front.
    pub fn should_mount_all(&self) -> bool {
        !self.scenes.is_empty() && self.scenes.len() <= EAGER_EDITOR_LIMIT
    }

    /// IDs of child text files that don't have a mounted inline editor yet.
    pub fn unmounted_scene_ids(&self) -> Vec<Slug> {
        self.scenes.iter().filter(|s| s.editor.is_none()).map(|s| s.id.clone()).collect()
    }

    pub(crate) fn mounted_editors(&self) -> impl Iterator<Item = (&Slug, &Entity<SceneEditor>)> {
        self.scenes.iter().filter_map(|s| Some((&s.id, s.editor.as_ref()?)))
    }

    /// An already mounted scene, including one outside the viewport.
    pub fn mounted_editor(&self, id: &Slug) -> Option<Entity<SceneEditor>> {
        self.scenes.iter().find(|s| &s.id == id)?.editor.clone()
    }

    /// The currently active (focused or last-focused) inline editor, if any.
    pub fn active_editor(&self) -> Option<Entity<SceneEditor>> {
        self.mounted_editor(self.active_scene()?)
    }

    /// Show the toolbar for the selected scene, the top scene or the first
    /// mounted editor.
    pub(crate) fn toolbar_editor(&self) -> Option<Entity<SceneEditor>> {
        let top = self.selected_scene().or_else(|| self.top_scene())?;
        self.scenes
            .iter()
            .find(|s| &s.id == top)
            .and_then(|s| s.editor.clone())
            .or_else(|| self.scenes.iter().find_map(|s| s.editor.clone()))
    }

    pub(crate) fn selected_scene(&self) -> Option<&Slug> {
        match self.selection.as_ref()? {
            Selection::Revealed(id) | Selection::Editing(id) => Some(id),
        }
    }

    /// The scene ID of the currently active inline editor, if any.
    pub fn active_scene(&self) -> Option<&Slug> {
        match self.selection.as_ref()? {
            Selection::Editing(id) => Some(id),
            Selection::Revealed(_) => None,
        }
    }

    /// Live word counts for every mounted inline child editor.
    pub fn live_words(&self) -> std::collections::HashMap<Slug, usize> {
        self.scenes.iter().filter(|s| s.editor.is_some()).map(|s| (s.id.clone(), s.words)).collect()
    }

    /// Mounted editors whose prose or annotations changed since last save.
    pub fn dirty_editors(&self) -> Vec<(Slug, Entity<SceneEditor>)> {
        self.scenes
            .iter()
            .filter(|s| s.dirty)
            .filter_map(|s| s.editor.as_ref().map(|e| (s.id.clone(), e.clone())))
            .collect()
    }

    /// Whether any inline child editor has unsaved edits.
    pub fn has_dirty(&self) -> bool {
        self.scenes.iter().any(|s| s.dirty)
    }

    /// Record that `id` was just saved with `prose`.
    pub fn mark_saved(&mut self, id: &Slug, prose: &str) {
        if let Some(scene) = self.scenes.iter_mut().find(|s| &s.id == id) {
            scene.dirty = false;
            scene.prose = prose.to_owned();
        }
    }

    /// Install a fully-wired inline `SceneEditor` for `scene_id`.
    /// If `focus_at` is `Some(offset)`, focuses the editor (`usize::MAX` = end).
    pub fn mount_editor(
        &mut self,
        scene_id: &Slug,
        editor: Entity<SceneEditor>,
        ws_sub: Subscription,
        focus_at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.scenes.iter().position(|s| &s.id == scene_id) else { return };
        let id = scene_id.clone();
        let view_sub = cx.subscribe_in(&editor, window, move |this, ed, event: &SceneEditorEvent, window, cx| {
            this.on_child_editor_event(&id, ed.clone(), event, window, cx);
        });
        editor.update(cx, |ed, cx| ed.share_highlighter(self.highlighter.clone(), cx));
        let words = editor.read(cx).words();
        if let Some(scene) = self.scenes.get_mut(ix) {
            scene.editor = Some(editor.clone());
            scene.words = words;
            scene._subs = vec![view_sub, ws_sub];
        }
        self.recompute_words();
        self.rebuild_rows_keeping_scroll();
        if let Some(offset) = focus_at {
            self.selection = Some(Selection::Editing(scene_id.clone()));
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
            cx.emit(StoryEvent::Selected(Some(BinderRef::Scene(scene_id.clone()))));
        }
        cx.notify();
    }

    /// Focus an already-mounted child editor, or ask the workspace to mount it.
    pub(super) fn edit_inline(&mut self, scene_ix: usize, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scene) = self.scenes.get(scene_ix) else { return };
        let id = scene.id.clone();
        if let Some(editor) = scene.editor.clone() {
            self.selection = Some(Selection::Editing(id.clone()));
            editor.update(cx, |ed, cx| {
                if at == usize::MAX {
                    ed.focus_at_end(window, cx);
                } else {
                    ed.focus_at(at, window, cx);
                }
            });
            if let Some(row) = self.row_of_editor(scene_ix) {
                self.list.scroll_to_reveal_item(row);
            }
            cx.emit(StoryEvent::Selected(Some(BinderRef::Scene(id))));
            cx.notify();
        } else {
            cx.emit(StoryEvent::MountEditor { scene: id, at: Some(at) });
        }
    }

    pub(crate) fn clear_active_scene(&mut self, cx: &mut Context<Self>) {
        if self.selection.take().is_some() {
            cx.emit(StoryEvent::Selected(None));
            cx.notify();
        }
    }

    pub(crate) fn activate_scene(&mut self, scene_id: &Slug, cx: &mut Context<Self>) {
        if self.active_scene() != Some(scene_id) {
            self.selection = Some(Selection::Editing(scene_id.clone()));
            cx.emit(StoryEvent::Selected(Some(BinderRef::Scene(scene_id.clone()))));
            cx.notify();
        }
    }

    fn on_child_editor_event(
        &mut self,
        scene_id: &Slug,
        editor: Entity<SceneEditor>,
        event: &SceneEditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SceneEditorEvent::Changed | SceneEditorEvent::AnnotationsChanged => {
                let words = editor.read(cx).words();
                if let Some(scene) = self.scenes.iter_mut().find(|s| &s.id == scene_id) {
                    scene.dirty = true;
                    scene.words = words;
                }
                self.recompute_words();
                cx.emit(StoryEvent::Changed);
                cx.notify();
            }
            SceneEditorEvent::Focused => {
                self.activate_scene(scene_id, cx);
                self.schedule_caret_reveal(window, cx);
                cx.notify();
            }
            SceneEditorEvent::HeightChanged => {
                self.list.remeasure();
                self.schedule_caret_reveal(window, cx);
                cx.notify();
            }
            SceneEditorEvent::SelectionChanged => {
                self.schedule_caret_reveal(window, cx);
                cx.notify();
            }
            SceneEditorEvent::BoundaryUp => {
                if let Some(ix) = self.scenes.iter().position(|s| &s.id == scene_id)
                    && let Some(prev) = ix.checked_sub(1)
                {
                    self.edit_inline(prev, usize::MAX, window, cx);
                }
            }
            SceneEditorEvent::BoundaryDown => {
                if let Some(ix) = self.scenes.iter().position(|s| &s.id == scene_id)
                    && ix + 1 < self.scenes.len()
                {
                    self.edit_inline(ix + 1, 0, window, cx);
                }
            }
            SceneEditorEvent::DiagnosticsChanged | SceneEditorEvent::TitleChanged(_)
            | SceneEditorEvent::OpenEntity { .. }
            | SceneEditorEvent::Create(_)
            | SceneEditorEvent::AddAlias(..)
            | SceneEditorEvent::Review(_)
            | SceneEditorEvent::Finding(_)
            | SceneEditorEvent::AddToDictionary(_)
            | SceneEditorEvent::AddToLanguageLexicon(_)
            | SceneEditorEvent::IgnoreHere { .. } | SceneEditorEvent::IgnoreDiagnostic { .. } => {}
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

    pub(crate) fn words(&self) -> usize {
        self.words
    }

    pub(crate) fn header_child(&self) -> Option<(Slug, String)> {
        self.section.as_ref()?;
        self.new_child.clone()
    }

    pub(super) fn recompute_words(&mut self) {
        self.words = self.scenes.iter().filter(|s| !s.excluded).map(|s| s.words).sum();
    }

    pub(super) fn row_of_editor(&self, scene: usize) -> Option<usize> {
        self.rows.iter().position(|row| matches!(row, Row::Editor { scene: ix } if *ix == scene))
    }

    pub(super) fn rebuild_rows_keeping_scroll(&mut self) {
        let top = self.list.logical_scroll_top();
        let was_scene = self.rows.get(top.item_ix).and_then(Row::scene);
        self.rebuild_rows();
        let item_ix = was_scene
            .and_then(|s| self.row_of_editor(s).or_else(|| self.row_of(s, None)))
            .unwrap_or_else(|| top.item_ix.min(self.rows.len().saturating_sub(1)));
        self.list.reset(self.rows.len());
        self.list.scroll_to(ListOffset { item_ix, offset_in_item: px(0.) });
    }
}
