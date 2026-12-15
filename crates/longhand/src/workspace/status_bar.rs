//! The status bar: word counts, save and commit state, and reports to the
//! writer (errors, things done).

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{Error, Slug};

use super::{CommitState, CycleEditorView, Doc, SaveState, Workspace};
use crate::binder::BinderRef;

impl Workspace {
    pub(super) fn report_error(&mut self, error: Error, cx: &mut Context<Self>) {
        self.report(error.to_string().into(), cx);
    }

    pub(crate) fn report(&mut self, message: SharedString, cx: &mut Context<Self>) {
        self.notice = Some(message);
        self.info = None;
        cx.notify();
    }

    /// Report something done (not an error) in the status bar, with
    /// `detail` in its tooltip.
    pub(crate) fn report_info(&mut self, message: SharedString, detail: Option<SharedString>, cx: &mut Context<Self>) {
        self.info = Some((message, detail));
        self.notice = None;
        cx.notify();
    }

    /// Live word counts: the open scene's from its editor, the rest as saved.
    pub(super) fn word_counts(&self, cx: &App) -> WordCounts {
        let live = self.open.as_ref().and_then(|open| {
            let (id, Doc::Scene(editor)) = (open.scene_id()?, &open.doc) else { return None };
            Some((id.clone(), editor.read(cx).words()))
        });
        let scene = |id: &Slug| match &live {
            Some((open, words)) if open == id => *words,
            _ => self.project.scene_word_count(id),
        };
        let mut by_item = HashMap::new();
        let mut manuscript = 0;
        for chapter in &self.project.structure.chapters {
            let mut total = 0;
            for id in &chapter.scenes {
                let words = scene(id);
                total += words;
                by_item.insert(BinderRef::Scene(id.clone()).id(), words);
            }
            manuscript += total;
            by_item.insert(BinderRef::Chapter(chapter.id.clone()).id(), total);
        }
        for id in self.project.unplaced_scenes() {
            by_item.insert(BinderRef::Scene(id.clone()).id(), scene(id));
        }
        let open_scene = self.open_scene_id();
        WordCounts {
            selection: self.prose_editor(cx).map_or(0, |editor| editor.read(cx).selection_words()),
            scene: live.as_ref().map(|(_, words)| *words),
            chapter: open_scene
                .and_then(|id| self.project.structure.chapter_of(id))
                .and_then(|c| by_item.get(&BinderRef::Chapter(c.id.clone()).id()).copied()),
            manuscript,
            by_item: Rc::new(by_item),
        }
    }

    pub(super) fn render_status_bar(&self, counts: &WordCounts, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let title = self.open.as_ref().and_then(|open| self.title_of(&open.target));
        let (save_label, save_color) = match &self.save_state {
            SaveState::Saved => (SharedString::from("Saved"), theme.muted_foreground),
            SaveState::Pending => ("Unsaved changes".into(), theme.muted_foreground),
            SaveState::Conflict => ("Changed on disk".into(), theme.warning),
            SaveState::Failed(e) => (format!("Error: {e}").into(), theme.danger),
        };
        let commit = match &self.commit_state {
            CommitState::Idle => None,
            CommitState::Running => Some(("Committing…".into(), theme.muted_foreground)),
            CommitState::Done(summary) => Some((format!("Committed: {summary}"), theme.muted_foreground)),
            CommitState::Failed(e) => Some((format!("Not versioned: {e}"), theme.danger)),
        };
        let problems = self.project.problems.len();
        let held = self.held_back.len();
        let plural = |n: usize| if n == 1 { "" } else { "s" };

        let mode = self.prose_editor(cx).and_then(|editor| editor.read(cx).mode_label(cx));
        h_flex()
            .h(px(26.))
            .px_3()
            .gap_4()
            .flex_none()
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.status_bar_border)
            .text_xs()
            .text_color(theme.muted_foreground)
            .children(mode.map(|m| div().min_w(px(64.)).font_semibold().text_color(theme.foreground).child(m)))
            .children(title.map(|t| div().text_color(theme.foreground).child(t)))
            .when(counts.selection > 0, |this| this.child(format!("Selection: {}", format_count(counts.selection))))
            .children(counts.scene.map(|w| format!("Scene: {}", format_count(w))))
            .children(counts.chapter.map(|w| format!("Chapter: {}", format_count(w))))
            .child(format!("Manuscript: {} words", format_count(counts.manuscript)))
            .children(self.render_session_status(cx))
            .children(self.render_revision_status(cx))
            .child(div().flex_1())
            .children(self.notice.clone().map(|n| div().text_color(theme.danger).truncate().child(n)))
            .children(self.info.clone().map(|(message, detail)| {
                div()
                    .id("status-info")
                    .truncate()
                    .text_color(theme.foreground)
                    .child(message)
                    .when_some(detail, |this, detail| this.tooltip(crate::keys::tip(detail)))
            }))
            .when(problems > 0, |this| {
                this.child(
                    div()
                        .text_color(theme.warning)
                        .child(format!("{problems} file problem{} (see terminal)", plural(problems))),
                )
            })
            .when(held > 0, |this| {
                this.child(
                    Button::new("held-back")
                        .ghost()
                        .xsmall()
                        .text_color(theme.warning)
                        .label(format!("{held} large file{} not versioned", plural(held)))
                        .tooltip(crate::keys::tooltip("Choose what to do with files over the size limits", &super::LargeFiles, cx))
                        .on_click(|_, window, cx| window.dispatch_action(super::LargeFiles.boxed_clone(), cx)),
                )
            })
            .children(self.render_diagnostic_count(cx))
            .children(self.render_proposal_count(cx))
            .children(commit.map(|(label, color)| div().max_w(px(320.)).truncate().text_color(color).child(label)))
            .children(self.render_push_status(cx))
            .child(
                Button::new("view-mode")
                    .ghost()
                    .xsmall()
                    .label(self.view_mode.label())
                    .tooltip(crate::keys::tooltip("Switch editor view: source, preview or rendered", &CycleEditorView, cx))
                    .on_click(|_, window, cx| window.dispatch_action(CycleEditorView.boxed_clone(), cx)),
            )
            .when(matches!(self.save_state, SaveState::Conflict), |this| {
                this.child(
                    Button::new("conflict-reload")
                        .ghost()
                        .xsmall()
                        .label("Reload from disk")
                        .tooltip("Discard edits made here since the last save and load the file's version")
                        .on_click(cx.listener(|this, _, window, cx| this.reload_open(window, cx))),
                )
                .child(
                    Button::new("conflict-keep")
                        .ghost()
                        .xsmall()
                        .label("Keep mine")
                        .tooltip("Write this version over the file")
                        .on_click(cx.listener(|this, _, _, cx| this.keep_open(cx))),
                )
            })
            .child(div().text_color(save_color).child(save_label))
    }
}

pub(super) struct WordCounts {
    pub(super) selection: usize,
    pub(super) scene: Option<usize>,
    pub(super) chapter: Option<usize>,
    pub(super) manuscript: usize,
    /// By binder item id.
    pub(super) by_item: Rc<HashMap<SharedString, usize>>,
}

/// `12345` → `12,345`.
pub(crate) fn format_count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
