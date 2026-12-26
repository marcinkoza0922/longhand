//! Commands shared by Progress, the Revise menu and the status bar.

use gpui_kit::*;
use longhand_core::stats::{local_date, revision::ReviewState};

use crate::binder::StoryView;
use crate::picker::{Picker, PickerItem};
use crate::progress::revision::{
    ChooseRevisionScope, FinishSceneReview, Metric, NextSceneReview, ReopenSceneReview, SetRevisionGoal,
    ToggleFinishProjection, ToggleProgressStreak, ToggleRevisionProgress,
};
use crate::workspace::{SaveState, Workspace, format_count};

impl Workspace {
    pub(super) fn progress_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(|this, _: &FinishSceneReview, _, cx| this.decide_review(true, cx)))
            .on_action(cx.listener(|this, _: &ReopenSceneReview, _, cx| this.decide_review(false, cx)))
            .on_action(cx.listener(Self::on_next_review))
            .on_action(cx.listener(Self::on_choose_revision_scope))
            .on_action(cx.listener(Self::on_set_revision_goal))
            .on_action(cx.listener(|this, _: &ToggleRevisionProgress, window, cx| {
                this.writing.progress.revision = !this.writing.progress.revision;
                this.progress_settings_changed(cx);
                this.open_view(StoryView::Progress, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleProgressStreak, _, cx| {
                this.writing.progress.hide_streak = !this.writing.progress.hide_streak;
                this.progress_settings_changed(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleFinishProjection, _, cx| {
                this.writing.progress.hide_projection = !this.writing.progress.hide_projection;
                this.progress_settings_changed(cx);
            }))
    }

    pub(in crate::workspace) fn progress_settings_changed(&mut self, cx: &mut Context<Self>) {
        self.persist_ui_state(cx);
        self.refresh_progress(cx);
        cx.notify();
    }

    pub(in crate::workspace) fn revision_goal_status(&self, cx: &App) -> (String, String, bool) {
        let settings = &self.writing.progress;
        let scope = settings.scope(&self.project);
        let today = local_date(self.writing.clock.now(cx), &self.writing.tz);
        let n = settings.metric.count(scope.on_day(today, &self.writing.tz));
        let target = settings.daily.map_or_else(String::new, |g| format!(" / {}", format_count(g)));
        let unit = match settings.metric {
            Metric::Scenes => "reviewed",
            Metric::Findings => "resolved",
        };
        let book = settings.book.as_ref().and_then(|id| self.project.manuscript(id))
            .map_or_else(String::new, |s| format!(" · {}", crate::editor::annotations::excerpt(&s.title, 18)));
        let label = format!("Today · {}{target} {unit}{book}", format_count(n));
        let detail = format!("{} · {} · Click for Progress", settings.scope_title(&self.project), settings.metric.label());
        (label, detail, settings.daily.is_some_and(|goal| n >= goal))
    }

    pub(in crate::workspace) fn review_scene(&self, cx: &App) -> Option<longhand_core::Slug> {
        self.review_mode_active_scene().or_else(|| self.annotated_scene(cx).map(|(id, _)| id))
    }

    pub(in crate::workspace) fn decide_review(&mut self, finish: bool, cx: &mut Context<Self>) {
        let Some(scene) = self.review_scene(cx) else {
            return self.report("Open the scene you want to review.".into(), cx);
        };
        self.save_now(cx);
        if self.in_review_mode() && let Err(message) = self.verify_review_target(&scene, &(0..0), cx) {
            return self.report(message.into(), cx);
        }
        if !matches!(self.pane.save_state, SaveState::Saved) {
            return self.report("Save this scene before recording its review.".into(), cx);
        }
        let now = self.writing.clock.now(cx);
        match self.project.set_scene_review(&scene, finish, now) {
            Ok(changed) => {
                if changed {
                    self.schedule_commit(cx);
                    self.refresh_progress(cx);
                }
                let message = match (finish, changed) {
                    (true, true) => "Scene reviewed",
                    (true, false) => "Scene already reviewed",
                    (false, true) => "Scene review reopened",
                    (false, false) => "Scene review already open",
                };
                let name = self.project.scene(&scene).map(crate::scene_title::label).unwrap_or_default();
                self.inspector_dirty = true;
                self.report_info(format!("{message} · {name}").into(), None, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(in crate::workspace) fn on_next_review(&mut self, _: &NextSceneReview, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_scene(cx).is_some() && matches!(self.pane.save_state, SaveState::Pending) {
            self.save_now(cx);
        }
        let scope = self.writing.progress.scope(&self.project);
        let mut scenes = scope.scenes(&self.writing.tz);
        if let Some((id, editor)) = self.annotated_scene(cx)
            && let Some(row) = scenes.iter_mut().find(|row| row.scene == id)
        {
            row.state = self.project.review_state(&id, editor.read(cx).text_str());
        }
        let current = self.review_scene(cx);
        let current = current.as_ref();
        let start = scenes.iter().position(|s| Some(&s.scene) == current).map_or(0, |i| i + 1);
        let next = scenes.iter().cycle().skip(start).take(scenes.len()).find(|s| s.state != ReviewState::Reviewed);
        match next {
            Some(row) if Some(&row.scene) == current => self.report("Only this scene remains to review.".into(), cx),
            Some(row) => self.open_scene(row.scene.clone(), true, window, cx),
            None => self.report("No scenes left to review in this scope.".into(), cx),
        }
    }

    pub(in crate::workspace) fn on_choose_revision_scope(&mut self, _: &ChooseRevisionScope, window: &mut Window, cx: &mut Context<Self>) {
        let mut items = vec![PickerItem::new("Whole project")];
        let mut ids = vec![None];
        for book in self.project.manuscripts() {
            items.push(PickerItem::new(book.title.clone()).detail(book.id.to_string()));
            ids.push(Some(book.id.clone()));
        }
        let weak = cx.entity().downgrade();
        Picker::open("Review progress for…", items, move |ix, _, cx| {
            let Some(book) = ids.get(ix) else { return };
            // The workspace can close with the picker.
            weak.update(cx, |ws, cx| {
                ws.writing.progress.book.clone_from(book);
                ws.progress_settings_changed(cx);
            }).ok();
        }, window, cx);
    }

    pub(in crate::workspace) fn on_set_revision_goal(&mut self, _: &SetRevisionGoal, window: &mut Window, cx: &mut Context<Self>) {
        let reopen = self.progress_dialog.is_some();
        if reopen {
            self.close_progress_modal(window, cx);
        }
        let metrics = [Metric::Scenes, Metric::Findings];
        let items = metrics.iter().map(|metric| PickerItem::new(metric.label())).collect();
        let weak = cx.entity().downgrade();
        Picker::open("Daily review goal…", items, move |ix, window, cx| {
            let Some(metric) = metrics.get(ix).copied() else { return };
            // The workspace can close with the picker.
            weak.update(cx, |ws, cx| {
                let initial = ws.writing.progress.daily.map(|n| n.to_string()).unwrap_or_default();
                ws.prompt(metric.label(), "How many per day? Leave blank for no target.", initial, "Set goal",
                    move |ws, value, window, cx| {
                        let value = value.trim();
                        let daily = if value.is_empty() {
                            None
                        } else {
                            Some(value.parse::<usize>().ok().filter(|n| *n > 0 && i64::try_from(*n).is_ok())
                                .ok_or("Enter a positive whole number or leave the target blank.")?)
                        };
                        ws.writing.progress.revision = true;
                        ws.writing.progress.metric = metric;
                        ws.writing.progress.daily = daily;
                        ws.progress_settings_changed(cx);
                        if reopen {
                            ws.open_progress_modal(true, window, cx);
                        }
                        Ok(())
                    }, window, cx);
            }).ok();
        }, window, cx);
    }
}
