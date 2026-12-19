//! The status bar: word counts, save and commit state, and reports to the
//! writer (errors, things done, problems with files and configuration).
//!
//! Its parts open what they count (`docs/design/ui/menus.md`, "Smaller
//! additions"): the word counts open Progress, a problem count the list of
//! problems ([`Workspace::open_problems`]).

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Selectable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{Error, Slug};

use super::{CommitState, Doc, OpenProgress, SaveState, Workspace};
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

    /// Live word counts: open scene or inline child editors' from their editors, the rest as saved.
    pub(super) fn word_counts(&self, cx: &App) -> WordCounts {
        let mut live: HashMap<Slug, usize> = HashMap::new();
        let mut open_scene_words = None;
        if let Some(open) = &self.pane.open {
            match &open.doc {
                Doc::Scene(editor) => {
                    if let Some(id) = open.scene_id() {
                        let words = editor.read(cx).words();
                        live.insert(id.clone(), words);
                        open_scene_words = Some(words);
                    }
                }
                Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(reading)) => {
                    let reading = reading.read(cx);
                    let counts = reading.live_words();
                    if let Some(active) = reading.active_scene() {
                        open_scene_words = counts.get(active).copied();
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
                | Doc::Editorial(_)
                | Doc::Timeline(_)
                | Doc::Knowledge(_)
                | Doc::Findings(_)
                | Doc::Record(_)
                | Doc::Calendar(_)
                | Doc::Manual(_)
                | Doc::Settings(_)
                | Doc::Progress(_)
                | Doc::Import(_) => {}
            }
        }
        self.shown_scene_words.set(open_scene_words);
        let scene = |id: &Slug| live.get(id).copied().unwrap_or_else(|| self.project.scene_word_count(id));
        let sections = &self.project.structure.sections;
        let scene_count = self.project.scenes().count();
        let mut by_item = HashMap::with_capacity(sections.len() + scene_count + 1);
        let mut manuscript = 0;
        let mut placed_count = 0usize;
        let mut totals = vec![0; sections.len()];
        // From the last to the first: what is in a section is counted before
        // it is.
        for (ix, (section, parent)) in sections.iter().zip(self.project.structure.parents()).enumerate().rev() {
            let mut total = totals.get(ix).copied().unwrap_or_default();
            placed_count += section.scenes.len();
            for id in &section.scenes {
                let words = scene(id);
                total += words;
                by_item.insert(BinderRef::Scene(id.clone()).id(), words);
            }
            match parent.and_then(|parent| totals.get_mut(parent)) {
                Some(around) => *around += total,
                None => manuscript += total,
            }
            by_item.insert(BinderRef::Section(section.id.clone()).id(), total);
        }
        if placed_count < scene_count {
            for id in self.project.unplaced_scenes() {
                by_item.insert(BinderRef::Scene(id.clone()).id(), scene(id));
            }
        }
        by_item.insert(crate::binder::MANUSCRIPT.id(), manuscript);
        let open_scene = self.open_scene_id().cloned().or_else(|| {
            self.pane.open.as_ref().and_then(|o| match &o.doc {
                Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(reading)) => {
                    reading.read(cx).active_scene().cloned()
                }
                Doc::Manuscript(
                    crate::manuscript::ManuscriptDoc::Corkboard(_)
                    | crate::manuscript::ManuscriptDoc::Outline(_)
                    | crate::manuscript::ManuscriptDoc::Threads(_),
                )
                | Doc::Scene(_)
                | Doc::Entity(_)
                | Doc::Note(_)
                | Doc::Research(_)
                | Doc::Editorial(_)
                | Doc::Timeline(_)
                | Doc::Knowledge(_)
                | Doc::Findings(_)
                | Doc::Record(_)
                | Doc::Calendar(_)
                | Doc::Manual(_)
                | Doc::Settings(_)
                | Doc::Progress(_)
                | Doc::Import(_) => None,
            })
        });
        let mut label = if self.project.levels().manuscript().is_some() { "Project".to_owned() } else { "Manuscript".to_owned() };
        if let Some(id) = self.open_book() && let Some(book) = self.project.manuscript(id) {
            manuscript = by_item.get(&BinderRef::Section(id.clone()).id()).copied().unwrap_or_default();
            label = if self.pane.target() == Some(&BinderRef::Section(id.clone())) {
                self.project.level_name(book)
            } else {
                book.title.clone()
            };
        }
        WordCounts {
            selection: self.prose_editor(cx).map_or(0, |editor| editor.read(cx).selection_words()),
            scene: open_scene_words,
            chapter: open_scene
                .as_ref()
                .and_then(|id| self.project.scene_parent(id))
                .and_then(|c| {
                    let words = by_item.get(&BinderRef::Section(c.id.clone()).id()).copied()?;
                    Some((self.project.level_name(c), words))
                }),
            manuscript,
            label,
            by_item: Rc::new(by_item),
        }
    }

    pub(super) fn render_status_bar(&self, counts: &WordCounts, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let title = self.pane.open.as_ref().and_then(|open| self.title_of(&open.target));
        let (save_label, save_color) = match &self.pane.save_state {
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
        let undo = self.binder_undo.last().is_some_and(|change| {
            self.info.as_ref().is_some_and(|(message, _)| message == &change.message)
        });
        let config_problems = config_problems(cx).len();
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
            .children(title.map(|t| div().min_w_0().truncate().text_color(theme.foreground).child(t)))
            .when(self.marks.clean_page, |bar| {
                let action = super::marks::ToggleCleanPage;
                bar.child(
                    div().debug_selector(|| "marks-hidden".into()).flex_none().child(
                        Button::new("marks-hidden").ghost().xsmall()
                            .label("Marks hidden")
                            .tooltip(crate::keys::tooltip("Show marks in the prose", &action, cx))
                            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx)),
                    ),
                )
            })
            .child(Self::render_word_counts(counts, cx))
            .children(self.render_session_status(cx))
            .children(self.rule_status(cx).map(|button| div().debug_selector(|| "rule-status".into()).child(button)))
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
            .children(self.render_proposal_count(cx))
            .children(commit.filter(|_| !undo || !matches!(self.commit_state, CommitState::Done(_)))
                .map(|(label, color)| div().max_w(px(320.)).truncate().text_color(color).child(label)))
            .children(self.render_push_status(cx))
            .children(self.render_zoom(cx))
            .child(self.render_layout(cx))
            .child(self.render_bottom_panel_toggle(cx))
            .when(matches!(self.pane.save_state, SaveState::Conflict), |this| {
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

impl Workspace {
    /// Visible button in the status bar to show or hide the bottom panel.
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
                .label("Panel")
                .tooltip(crate::keys::tooltip(tip, &super::ToggleBottomPanel, cx))
                .on_click(|_, window, cx| window.dispatch_action(super::ToggleBottomPanel.boxed_clone(), cx)),
        )
    }

    /// The selection's, scene's, chapter's and manuscript's words; a click
    /// opens Progress.
    fn render_word_counts(counts: &WordCounts, cx: &App) -> impl IntoElement + use<> {
        let hover = cx.theme().accent;
        h_flex()
            .id("word-counts")
            .debug_selector(|| "word-counts".into())
            .gap_4()
            .px_1p5()
            .rounded_sm()
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .when(counts.selection > 0, |this| this.child(format!("Selection: {}", format_count(counts.selection))))
            .children(counts.scene.map(|w| format!("Scene: {}", format_count(w))))
            .children(counts.chapter.as_ref().map(|(level, words)| format!("{level}: {}", format_count(*words))))
            .child(h_flex().gap_1()
                .child(div().max_w(px(146.)).truncate().child(format!("{}:", counts.label)))
                .child(format!("{} words", format_count(counts.manuscript))))
            .tooltip(crate::keys::tip(crate::keys::tooltip("Open progress: goals and words written", &OpenProgress, cx)))
            .on_click(|_, window, cx| window.dispatch_action(OpenProgress.boxed_clone(), cx))
    }

    /// The list of problems the status bar counts: in `config.toml` and the
    /// keymaps, and files in the project that can't be read. It follows
    /// fixes while open (Reload keymaps, a file read again).
    pub(super) fn open_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let files: Vec<(SharedString, SharedString)> = workspace
                .upgrade()
                .map(|ws| {
                    let ws = ws.read(cx);
                    let root = ws.project.root();
                    (ws.project.problems.iter())
                        .map(|p| {
                            let path = p.path.strip_prefix(root).unwrap_or(&p.path);
                            (path.display().to_string().into(), p.message.clone().into())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let config = config_problems(cx);
            let config_file_broken = cx.try_global::<crate::keymap::Keymaps>().is_some_and(|k| k.config_problem.is_some());
            let reload = crate::keys::tooltip("Read config.toml and the keymaps again", &crate::app::ReloadKeymaps, cx);
            let settings = crate::keys::tooltip("Settings show what's wrong, and can start over", &crate::settings::OpenSettings, cx);
            dialog
                .title("Problems")
                .w(px(640.))
                .child(render_problems(&config, &files, cx))
                .footer(
                    DialogFooter::new()
                        .when(files.iter().any(|(path, _)| path.as_ref() == "AGENTS.md"), |this| {
                            this.child(
                                Button::new("problems-agents")
                                    .label("Agent instructions…")
                                    .tooltip("Inspect the markers and retry refresh")
                                    .on_click(|_, window, cx| {
                                        window.close_dialog(cx);
                                        window.dispatch_action(super::editorial::OpenAgentInstructions.boxed_clone(), cx);
                                    }),
                            )
                        })
                        .when(config_file_broken, |this| {
                            this.child(
                                Button::new("problems-settings")
                                    .label("Open Settings")
                                    .tooltip(settings)
                                    .on_click(|_, window, cx| {
                                        window.close_dialog(cx);
                                        window.dispatch_action(crate::settings::OpenSettings.boxed_clone(), cx);
                                    }),
                            )
                        })
                        .when(!config.is_empty(), |this| {
                            this.child(
                                Button::new("problems-reload")
                                    .label("Reload keymaps")
                                    .tooltip(reload)
                                    .on_click(|_, window, cx| {
                                        window.dispatch_action(crate::app::ReloadKeymaps.boxed_clone(), cx);
                                    }),
                            )
                        })
                        .child(DialogClose::new().trigger(|button| button.label("Close"))),
                )
        });
    }
}

/// What is wrong with `config.toml` and the keymap files, as last read:
/// where (the file) and what.
pub(super) fn config_problems(cx: &App) -> Vec<(SharedString, SharedString)> {
    let Some(keymaps) = cx.try_global::<crate::keymap::Keymaps>() else { return Vec::new() };
    // Each reads "file: what".
    (keymaps.config_problem.iter().chain(&keymaps.problems))
        .map(|p| match p.split_once(": ") {
            Some((file, message)) => (file.to_owned().into(), message.to_owned().into()),
            None => (SharedString::from("config"), p.clone().into()),
        })
        .collect()
}

/// The problems dialog's body: a group for configuration, a group for the
/// project's files, each problem with its file.
fn render_problems(
    config: &[(SharedString, SharedString)],
    files: &[(SharedString, SharedString)],
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let group = |title: &'static str, note: &'static str, rows: &[(SharedString, SharedString)]| {
        v_flex()
            .gap_1()
            .child(div().font_semibold().child(title))
            .child(div().text_sm().text_color(muted).child(note))
            .children(rows.iter().map(|(file, message)| {
                v_flex()
                    .py_1()
                    .child(div().text_sm().text_color(muted).child(file.clone()))
                    .child(div().text_sm().child(message.clone()))
            }))
    };
    v_flex()
        .debug_selector(|| "problems-list".into())
        .gap_4()
        .when(config.is_empty() && files.is_empty(), |this| this.child("No problems."))
        .when(!config.is_empty(), |this| {
            this.child(group(
                "Configuration",
                "A problem in config.toml is shown in Settings too. A keymap line that can't be used is skipped; the rest applies.",
                config,
            ))
        })
        .when(!files.is_empty(), |this| {
            this.child(group(
                "Project files",
                "Longhand leaves these files as they are. Fix one with another program and Longhand reads it again.",
                files,
            ))
        })
}

pub(super) struct WordCounts {
    pub(super) selection: usize,
    pub(super) scene: Option<usize>,
    /// What the open scene's section is called, and its words.
    pub(super) chapter: Option<(String, usize)>,
    pub(super) manuscript: usize,
    label: String,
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
