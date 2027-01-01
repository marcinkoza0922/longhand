//! The status bar: word counts, save and commit state, and reports to the
//! writer (errors, things done, problems with files and configuration).
//!
//! Its parts open what they count (`docs/design/ui/menus.md`, "Smaller
//! additions"): the word counts open Progress, a problem count the list of
//! problems ([`Workspace::open_problems`]).

use std::collections::HashMap;
#[cfg(test)]
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, StyledExt as _, h_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{Error, Slug};

use super::{CommitState, Doc, OpenProgress, SaveState, Workspace};
use crate::binder::BinderRef;

mod problems;
pub(super) use problems::config_problems;

/// How long routine status confirmations stay before quietly clearing.
pub(crate) const INFO_CLEAR_DELAY: Duration = Duration::from_secs(5);
/// Longer window when the confirmation offers a binder Undo button.
const UNDO_INFO_CLEAR_DELAY: Duration = Duration::from_secs(10);
/// Average reading speed used for estimated reading time in tooltips.
const READING_WPM: usize = 250;

impl Workspace {
    pub(super) fn report_error(&mut self, error: Error, cx: &mut Context<Self>) {
        self.report(error.to_string().into(), cx);
    }

    pub(crate) fn report(&mut self, message: SharedString, cx: &mut Context<Self>) {
        self.notice = Some(message);
        self.info = None;
        self.clear_info = None;
        cx.notify();
    }

    /// Report something done (not an error) in the status bar, with
    /// `detail` in its tooltip. Auto-clears quietly after a few seconds.
    pub(crate) fn report_info(&mut self, message: SharedString, detail: Option<SharedString>, cx: &mut Context<Self>) {
        let has_undo = self.binder_undo.last().is_some_and(|change| change.message == message);
        let delay = if has_undo { UNDO_INFO_CLEAR_DELAY } else { INFO_CLEAR_DELAY };
        self.info = Some((message, detail));
        self.notice = None;
        self.clear_info = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |this, cx| {
                this.info = None;
                this.clear_info = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Count live document text, including inline edits in a combined Draft.
    /// Use saved counts for the remaining documents.
    pub(super) fn word_counts(&self, cx: &App) -> WordCounts {
        let mut live: HashMap<Slug, usize> = HashMap::new();
        let mut active_document_words = None;
        if let Some(open) = &self.pane.open {
            match &open.doc {
                Doc::Document(editor) => {
                    if let Some(id) = open.document_id() {
                        let words = editor.read(cx).words();
                        live.insert(id.clone(), words);
                        active_document_words = Some(words);
                    }
                }
                Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(reading)) => {
                    let reading = reading.read(cx);
                    let counts = reading.live_words();
                    if let Some(active) = reading.active_document() {
                        active_document_words = counts.get(active).copied();
                    }
                    live.extend(counts);
                }
                Doc::Manuscript(
                    crate::manuscript::ManuscriptDoc::Corkboard(_)
                    | crate::manuscript::ManuscriptDoc::Outline(_)
                    | crate::manuscript::ManuscriptDoc::Threads(_),
                )
                | Doc::Entity(_)
                | Doc::Note(_)
                | Doc::Research(_)
                | Doc::Timeline(_)
                | Doc::Knowledge(_)
                | Doc::Issues(_)
                | Doc::Record(_)
                | Doc::Calendar(_)
                | Doc::Manual(_)
                | Doc::Progress(_)
                | Doc::History(_)
                | Doc::Import(_) => {}
            }
        }
        self.shown_document_words.set(active_document_words);
        let document_words = |id: &Slug| live.get(id).copied().unwrap_or_else(|| self.project.document_word_count(id));
        let sections = &self.project.structure.sections;
        let mut manuscript = 0;
        let mut totals = vec![0; sections.len()];
        let excluded = self.project.structure.excluded_mask();
        // Children precede parents in this walk. Keep the totals by section
        // index so a redraw never needs a string key for every document.
        for (ix, (section, parent)) in sections.iter().zip(self.project.structure.parents()).enumerate().rev() {
            if excluded.get(ix) == Some(&true) {
                continue;
            }
            let sum = totals.get_mut(ix).expect("one total per section");
            *sum += section.scenes.iter().map(document_words).sum::<usize>();
            let total = *sum;
            match parent.and_then(|parent| totals.get_mut(parent)) {
                Some(around) => *around += total,
                None => manuscript += total,
            }
        }
        let section_words = |id: &Slug| totals.get(self.project.structure.section_index(id)?).copied();
        #[cfg(test)]
        let by_item = sections.iter().zip(&totals)
            .map(|(s, &words)| (BinderRef::Section(s.id.clone()).id(), words))
            .chain([(crate::binder::MANUSCRIPT.id(), manuscript)])
            .collect();
        let active_document_id = self.open_document_id().cloned().or_else(|| {
            self.pane.open.as_ref().and_then(|o| match &o.doc {
                Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(reading)) => {
                    reading.read(cx).active_document().cloned()
                }
                Doc::Manuscript(
                    crate::manuscript::ManuscriptDoc::Corkboard(_)
                    | crate::manuscript::ManuscriptDoc::Outline(_)
                    | crate::manuscript::ManuscriptDoc::Threads(_),
                )
                | Doc::Document(_)
                | Doc::Entity(_)
                | Doc::Note(_)
                | Doc::Research(_)
                | Doc::Timeline(_)
                | Doc::Knowledge(_)
                | Doc::Issues(_)
                | Doc::Record(_)
                | Doc::Calendar(_)
                | Doc::Manual(_)
                | Doc::Progress(_)
                | Doc::History(_)
                | Doc::Import(_) => None,
            })
        });
        let mut label = if self.project.manuscripts().next().is_some() { "Project".to_owned() } else { "Manuscript".to_owned() };
        if let Some(id) = self.open_book() && let Some(book) = self.project.manuscript(id) {
            manuscript = section_words(id).unwrap_or_default();
            label = if self.pane.target() == Some(&BinderRef::Section(id.clone())) {
                self.project.level_name(book)
            } else {
                book.title.clone()
            };
        }
        // docs/spec/progress.md#progress-002 — inline focus does not change the open folder.
        let shown = match self.pane.target() {
            Some(BinderRef::Section(id)) => section_words(id).unwrap_or_default(),
            _ => active_document_words.unwrap_or(manuscript),
        };
        WordCounts {
            shown,
            selection: self.prose_editor(cx).map_or(0, |editor| editor.read(cx).selection_words()),
            scene: active_document_words,
            chapter: active_document_id
                .as_ref()
                .and_then(|id| self.project.document_parent(id))
                .and_then(|c| {
                    let words = section_words(&c.id)?;
                    Some((self.project.level_name(c), words))
                }),
            manuscript,
            label,
            #[cfg(test)]
            by_item: Rc::new(by_item),
        }
    }

    pub(super) fn render_status_bar(&self, counts: &WordCounts, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reminder_badge = self.render_reminder_badge(cx);
        let theme = cx.theme();
        let save_status = match &self.pane.save_state {
            SaveState::Saved => None,
            SaveState::Pending => Some((SharedString::from("Unsaved changes"), theme.muted_foreground)),
            SaveState::Conflict if self.pane.missing.is_some() => Some((SharedString::from("File missing"), theme.warning)),
            SaveState::Conflict => Some((SharedString::from("Changed on disk"), theme.warning)),
            SaveState::Failed(e) => Some((SharedString::from(format!("Error: {e}")), theme.danger)),
        };
        let commit = match &self.commit_state {
            CommitState::Idle => None,
            CommitState::Running => Some(("Committing…".into(), theme.muted_foreground)),
            CommitState::Done(summary) => Some((format!("Committed: {summary}"), theme.muted_foreground)),
            CommitState::Failed(e) => Some((format!("Not versioned: {e}"), theme.danger)),
        };
        let problems = self.project.problems.len();
        let undo = self.binder_undo.last().is_some_and(|change| {
            self.info.as_ref().is_some_and(|(message, _)| message == &change.message)
        });
        let config_problems = config_problems(cx).len();
        let held = self.held_back.len();
        let plural = |n: usize| if n == 1 { "" } else { "s" };

        let mode = self.prose_editor(cx).and_then(|editor| editor.read(cx).mode_label(cx));
        h_flex()
            .h(px(26.))
            .pl_3()
            .pr_1()
            .gap_4()
            .flex_none()
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.status_bar_border)
            .text_xs()
            .text_color(theme.muted_foreground)
            .children(mode.map(|m| div().min_w(px(64.)).font_semibold().text_color(theme.foreground).child(m)))
            .child(Self::render_word_counts(counts, cx))
            .children(self.render_session_status(cx))
            .children(reminder_badge)
            .children(self.file_import.as_ref().map(|cancel| {
                let cancel = cancel.clone();
                Button::new("cancel-file-import").ghost().xsmall().label("Cancel import")
                    .on_click(move |_, _, _| cancel.store(true, std::sync::atomic::Ordering::Release))
            }))
            .child(div().flex_1())
            .children(self.notice.clone().map(|n| {
                h_flex()
                    .id("status-notice")
                    .debug_selector(|| "status-notice".into())
                    .gap_1()
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_color(theme.danger)
                    .hover(|s| s.bg(theme.accent))
                    .tooltip(crate::keys::tip("Click to dismiss"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.notice = None;
                        cx.notify();
                    }))
                    .child(div().max_w(px(420.)).truncate().child(n))
                    .child(div().flex_none().opacity(0.7).child("×"))
            }))
            .children(self.info.clone().map(|(message, detail)| {
                div()
                    .id("status-info")
                    .truncate()
                    .text_color(theme.foreground)
                    .child(message)
                    .when_some(detail, |this, detail| this.tooltip(crate::keys::tip(detail)))
            }))
            .when(self.checks.undo.is_some() && self.info.as_ref().is_some_and(|(msg,_)| msg.as_ref()=="Ignored here"), |bar| {
                bar.child(Button::new("undo-ignore").ghost().xsmall().label("Undo")
                    .on_click(cx.listener(|ws, _, _, cx| ws.undo_ignore(cx))))
            })
            .when(undo, |bar| bar.child(div().flex_none().debug_selector(|| "undo-binder".into()).child(
                Button::new("undo-binder").ghost().xsmall().label("Undo")
                    .tooltip(crate::keys::tooltip("Undo binder change", &super::binder_undo::UndoBinder, cx))
                    .on_click(cx.listener(|this, _, window, cx| this.on_undo_binder(&super::binder_undo::UndoBinder, window, cx))),
            )))
            .when(problems > 0, |this| {
                this.child(div().debug_selector(|| "file-problems".into()).child(
                    Button::new("file-problems")
                        .ghost()
                        .xsmall()
                        .text_color(theme.warning)
                        .label(format!("{problems} file problem{}", plural(problems)))
                        .tooltip("Files in the project Longhand can't read: click for the list")
                        .on_click(cx.listener(|this, _, window, cx| this.open_problems(window, cx))),
                ))
            })
            .when(config_problems > 0, |this| {
                this.child(div().debug_selector(|| "config-problems".into()).child(
                    Button::new("config-problems")
                        .ghost()
                        .xsmall()
                        .text_color(theme.warning)
                        .label(format!("{config_problems} config problem{}", plural(config_problems)))
                        .tooltip("Problems in config.toml or keymap.toml: click for the list")
                        .on_click(cx.listener(|this, _, window, cx| this.open_problems(window, cx))),
                ))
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
            .children(commit.filter(|_| !undo || !matches!(self.commit_state, CommitState::Done(_)))
                .map(|(label, color)| div().max_w(px(320.)).truncate().text_color(color).child(label)))
            .when(matches!(self.commit_state, CommitState::Failed(_)), |bar| {
                bar.child(Button::new("retry-history").ghost().xsmall().label("Retry commit")
                    .on_click(cx.listener(|ws, _, _, cx| ws.commit(None,cx))))
            })
            .children(self.render_push_status(cx))
            .children(self.render_zoom(cx))
            .children(self.agent_button(window, cx))
            .when(self.pane.missing.is_some(), |this| {
                this.child(Button::new("recover-edits").ghost().xsmall().label("Recover edits…")
                    .on_click(cx.listener(|this, _, window, cx| this.ask_to_leave(|_, _| {}, window, cx))))
            })
            .when(self.pane.missing.is_none() && matches!(self.pane.save_state, SaveState::Conflict), |this| {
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
            .children(save_status.map(|(label, color)| div().text_color(color).child(label)))
            .child(self.render_history_button(cx))
            .child(self.render_search_button(cx))
            .child(self.render_bottom_panel_toggle(cx))
    }
}

impl Workspace {
    /// Open the full-page History view, or return to the document if it is open.
    fn render_history_button(&self, cx: &App) -> impl IntoElement + use<> {
        let active = self.pane.target() == Some(&BinderRef::History);
        let tip = if active { "Return to document" } else { "Open History" };
        div().debug_selector(|| "history-open".into()).flex_none().child(
            Button::new("history-open")
                .ghost()
                .xsmall()
                .tab_stop(false)
                .selected(active)
                .icon(Icon::empty().path("icons/clock.svg"))
                .label("History")
                .tooltip(crate::keys::tooltip(tip, &super::ShowHistory, cx))
                .on_click(|_, window, cx| window.dispatch_action(super::ShowHistory.boxed_clone(), cx)),
        )
    }

    /// Open the bottom panel directly to the Search tab.
    fn render_search_button(&self, cx: &App) -> impl IntoElement + use<> {
        let active = self.show_bottom_panel && self.bottom_panel.read(cx).tab() == crate::bottom_panel::Tab::Search;
        div().debug_selector(|| "search-open".into()).flex_none().child(
            Button::new("search-open")
                .ghost()
                .xsmall()
                .tab_stop(false)
                .selected(active)
                .icon(Icon::new(IconName::Search))
                .tooltip(crate::keys::tooltip("Find and replace in the whole novel", &super::FindInProject, cx))
                .on_click(|_, window, cx| window.dispatch_action(super::FindInProject.boxed_clone(), cx)),
        )
    }

    /// Visible button in the status bar to show or hide the bottom panel,
    /// aligned with the panel's close button.
    fn render_bottom_panel_toggle(&self, cx: &App) -> impl IntoElement + use<> {
        let shown = self.show_bottom_panel;
        let icon = if shown { "icons/panel-bottom-close.svg" } else { "icons/panel-bottom-open.svg" };
        let tip = if shown { "Hide bottom panel" } else { "Show bottom panel" };
        div().debug_selector(|| "bottom-panel-toggle".into()).flex_none().child(
            Button::new("bottom-panel-toggle")
                .ghost()
                .xsmall()
                .tab_stop(false)
                .selected(shown)
                .icon(Icon::empty().path(icon))
                .tooltip(crate::keys::tooltip(tip, &super::ToggleBottomPanel, cx))
                .on_click(|_, window, cx| window.dispatch_action(super::ToggleBottomPanel.boxed_clone(), cx)),
        )
    }

    /// Current document word count (with selection when highlighted);
    /// full breakdown and reading time live in the tooltip, and clicking opens Progress.
    fn render_word_counts(counts: &WordCounts, cx: &App) -> impl IntoElement + use<> {
        let hover = cx.theme().accent;
        let mut tip_parts = Vec::new();
        if let Some(document_words) = counts.scene {
            tip_parts.push(format!("Scene: {} ({})", format_count(document_words), format_reading_time(document_words)));
        }
        if let Some((level, words)) = &counts.chapter {
            tip_parts.push(format!("{level}: {}", format_count(*words)));
        }
        if counts.manuscript > 0 {
            tip_parts.push(format!(
                "{}: {} ({})",
                counts.label,
                format_count(counts.manuscript),
                format_reading_time(counts.manuscript)
            ));
        }
        let open_tip = crate::keys::tooltip("Open progress: goals and words written", &OpenProgress, cx);
        let tooltip: SharedString = if tip_parts.is_empty() {
            open_tip
        } else {
            format!("{} — {open_tip}", tip_parts.join(" · ")).into()
        };
        let shown = counts.shown;
        let unit = if shown == 1 { "word" } else { "words" };
        let label = if counts.selection > 0 {
            format!("{} selected · {} {unit}", format_count(counts.selection), format_count(shown))
        } else {
            format!("{} {unit}", format_count(shown))
        };
        h_flex()
            .id("word-counts")
            .debug_selector(|| "word-counts".into())
            .px_1p5()
            .rounded_sm()
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(label)
            .tooltip(crate::keys::tip(tooltip))
            .on_click(|_, window, cx| window.dispatch_action(OpenProgress.boxed_clone(), cx))
    }
}

/// Estimated reading time at ~250 words per minute.
pub(crate) fn format_reading_time(words: usize) -> String {
    if words == 0 {
        return "0 min read".to_owned();
    }
    let minutes = words.div_ceil(READING_WPM);
    if minutes < 60 {
        format!("~{minutes} min read")
    } else {
        let hours = minutes / 60;
        let rem = minutes % 60;
        if rem == 0 {
            format!("~{hours} hr read")
        } else {
            format!("~{hours} hr {rem} min read")
        }
    }
}

pub(super) struct WordCounts {
    pub(super) shown: usize,
    pub(super) selection: usize,
    pub(super) scene: Option<usize>,
    /// The active document's parent label and word count.
    pub(super) chapter: Option<(String, usize)>,
    pub(super) manuscript: usize,
    label: String,
    /// By binder item id.
    #[cfg(test)]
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
