//! The Progress modal dialog: opens over the current pane and exits quickly
//! with Escape, Close, or clicking outside without displacing the document.

use std::cell::Cell;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::*;

use super::super::{Doc, SaveError, Workspace};
use crate::binder::{BinderRef, StoryView};
use crate::progress::ProgressView;
use crate::progress::revision::{
    ChooseRevisionScope, NextSceneReview, SetRevisionGoal, ToggleFinishProjection, ToggleProgressStreak,
    ToggleRevisionProgress,
};

/// The open Progress modal dialog, kept so live stats refresh it and closing
/// saves edited goals.
pub(in crate::workspace) struct ProgressDialog {
    view: WeakEntity<ProgressView>,
    _subscription: Subscription,
}

impl ProgressDialog {
    pub(in crate::workspace) fn entity_id(&self) -> EntityId {
        self.view.entity_id()
    }
}

impl Workspace {
    /// Open the Progress view as a modal dialog that can be quickly dismissed
    /// with Escape or Close without replacing the active editor pane.
    pub(in crate::workspace) fn open_progress_modal(
        &mut self,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(dialog) = &self.progress_dialog
            && let Some(view) = dialog.view.upgrade()
        {
            self.refresh_progress(cx);
            if focus {
                view.update(cx, |v, cx| v.focus(window, cx));
            }
            return;
        }
        let view = self.new_progress_view(window, cx);
        let subscription = cx.subscribe_in(&view, window, |this, view, event, window, cx| {
            this.on_story_event(view.entity_id(), event, window, cx);
        });
        self.progress_dialog = Some(ProgressDialog { view: view.downgrade(), _subscription: subscription });
        self.review_changed(cx);
        let this = cx.entity().downgrade();
        let first = Cell::new(focus);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                view.update(cx, |v, cx| v.focus(window, cx));
            }
            let size = window.viewport_size();
            let width = px(920.).min((size.width - px(48.)).max(px(640.)));
            let height = (size.height * 0.8).max(px(420.)).min(px(760.));
            let this_close = this.clone();
            let this_toggle_rev = this.clone();
            let this_toggle_streak = this.clone();
            let this_toggle_proj = this.clone();
            let this_next = this.clone();
            let this_scope = this.clone();
            let this_goal = this.clone();
            let body = div()
                .id("progress-modal")
                .h(height)
                .on_action(move |_: &ToggleRevisionProgress, window, cx| {
                    this_toggle_rev
                        .update(cx, |ws, cx| {
                            ws.writing.progress.revision = !ws.writing.progress.revision;
                            ws.progress_settings_changed(cx);
                            ws.open_progress_modal(true, window, cx);
                        })
                        .ok();
                })
                .on_action(move |_: &ToggleProgressStreak, _, cx| {
                    this_toggle_streak
                        .update(cx, |ws, cx| {
                            ws.writing.progress.hide_streak = !ws.writing.progress.hide_streak;
                            ws.progress_settings_changed(cx);
                        })
                        .ok();
                })
                .on_action(move |_: &ToggleFinishProjection, _, cx| {
                    this_toggle_proj
                        .update(cx, |ws, cx| {
                            ws.writing.progress.hide_projection = !ws.writing.progress.hide_projection;
                            ws.progress_settings_changed(cx);
                        })
                        .ok();
                })
                .on_action(move |action: &NextSceneReview, window, cx| {
                    this_next
                        .update(cx, |ws, cx| {
                            ws.close_progress_modal(window, cx);
                            ws.on_next_review(action, window, cx);
                        })
                        .ok();
                })
                .on_action(move |action: &ChooseRevisionScope, window, cx| {
                    this_scope.update(cx, |ws, cx| ws.on_choose_revision_scope(action, window, cx)).ok();
                })
                .on_action(move |action: &SetRevisionGoal, window, cx| {
                    this_goal.update(cx, |ws, cx| ws.on_set_revision_goal(action, window, cx)).ok();
                })
                .child(view.clone());
            dialog
                .title("Progress")
                .w(width)
                .p_0()
                .pb_2()
                .close_button(true)
                .child(body)
                .footer(DialogFooter::new().px_4().child(DialogClose::new().trigger(|button| button.label("Close"))))
                .on_ok(|_, _, cx| {
                    cx.propagate();
                    false
                })
                .on_close(move |_, window, cx| {
                    this_close
                        .update(cx, |ws, cx| {
                            ws.save_progress_dialog(cx);
                            ws.progress_dialog = None;
                            ws.focus_open(window, cx);
                        })
                        .ok();
                })
        });
    }

    /// Close the Progress modal if open.
    pub(in crate::workspace) fn close_progress_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.progress_dialog.is_some() {
            self.save_progress_dialog(cx);
            self.progress_dialog = None;
            self.review_changed(cx);
            window.close_dialog(cx);
        }
    }

    /// Show the Progress view what changed, if it's open (modal or pane).
    pub(in crate::workspace) fn refresh_progress(&mut self, cx: &mut Context<Self>) {
        if self.is_beside(&BinderRef::View(StoryView::Progress)) {
            self.beside_dirty = true;
        }
        let target = self
            .progress_dialog
            .as_ref()
            .and_then(|d| d.view.upgrade())
            .or_else(|| match self.pane.open.as_ref().map(|open| &open.doc) {
                Some(Doc::Progress(view)) => Some(view.clone()),
                _ => None,
            });
        let Some(view) = target else { return };
        let data = self.progress_data(cx);
        let goals = self.project.manifest.goals.clone();
        view.update(cx, |view, cx| view.set_data(data, goals, cx));
    }

    /// Save the goals typed in the Progress modal, if open, reporting any error.
    pub(in crate::workspace) fn save_progress_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.progress_dialog.as_ref().and_then(|d| d.view.upgrade()) else { return };
        if let Err(err) = self.save_goals_from(&view, cx) {
            self.report_error(err, cx);
        }
    }

    /// Save the goals typed in the Progress view, if it's open in the pane:
    /// `None` if the open document is something else. Goals that don't read
    /// yet aren't saved (the view says why).
    pub(in crate::workspace) fn save_progress_doc(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), SaveError>> {
        let Some(Doc::Progress(view)) = self.pane.open.as_ref().map(|open| &open.doc) else { return None };
        let view = view.clone();
        Some(self.save_goals_from(&view, cx).map_err(SaveError::from))
    }

    fn save_goals_from(&mut self, view: &Entity<ProgressView>, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        let Some(goals) = view.read(cx).goals(cx) else { return Ok(()) };
        if goals == self.project.manifest.goals {
            return Ok(());
        }
        self.project.set_goals(goals)?;
        self.refresh_progress(cx);
        Ok(())
    }

    /// Whether the Progress view is open (modal dialog or pane).
    pub(crate) fn progress_view(&self) -> Option<Entity<ProgressView>> {
        if let Some(view) = self.progress_dialog.as_ref().and_then(|d| d.view.upgrade()) {
            return Some(view);
        }
        match &self.pane.open.as_ref()?.doc {
            Doc::Progress(view) => Some(view.clone()),
            Doc::Document(_) | Doc::Entity(_) | Doc::Note(_) | Doc::Research(_) | Doc::Timeline(_) | Doc::Knowledge(_) | Doc::Issues(_) | Doc::Record(_) | Doc::Calendar(_) | Doc::Manual(_) | Doc::History(_) | Doc::Manuscript(_) | Doc::Import(_) => None,
        }
    }
}
