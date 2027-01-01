//! A one-line reminder at the cursor. The Inbox keeps a copy even after
//! dismissal. The document owns the live point, so it follows edits and moves.

use std::collections::HashSet;
use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};

use super::{Doc, Workspace};
use crate::editor::ProseEditor;
use crate::editor::annotations::{excerpt, time_label};

actions!(workspace, [NextTime, JumpToReminder, DismissReminder]);

/// The active reminder in the project, wherever it lives.
#[derive(Clone)]
pub(super) struct ActiveReminder {
    pub(super) scene_id: Slug,
    pub(super) scene_title: String,
    pub(super) note: Annotation,
    pub(super) place: Option<Range<usize>>,
}

// A merge can bring more than one reminder into a document. Show each in turn.
fn latest(editor: &ProseEditor) -> Option<&Annotation> {
    editor.annotations().iter().map(|(a, _)| a).filter(|a| a.kind == Kind::NextTime).max_by_key(|a| &a.created)
}

impl Workspace {
    pub(super) fn reminder_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(Self::on_next_time))
            .on_action(cx.listener(Self::on_jump_to_reminder))
            .on_action(cx.listener(Self::on_dismiss_reminder))
    }

    pub(super) fn reminder<'a>(&self, cx: &'a App) -> Option<&'a Annotation> {
        latest(self.annotated_editor(cx)?.read(cx))
    }

    /// Find the most recently created active reminder across the project,
    /// preferring live editor state for any open document.
    pub(super) fn active_reminder(&self, cx: &App) -> Option<ActiveReminder> {
        let mut open_scenes = HashSet::new();
        let mut best: Option<ActiveReminder> = None;
        let mut consider = |scene_id: &Slug, note: &Annotation, place: Option<Range<usize>>| {
            if best.as_ref().is_none_or(|b| note.created > b.note.created) {
                let scene_title = self
                    .project
                    .document(scene_id)
                    .map_or_else(|| scene_id.to_string(), |s| s.meta().title.clone());
                best = Some(ActiveReminder { scene_id: scene_id.clone(), scene_title, note: note.clone(), place });
            }
        };

        for pane in self.panes() {
            if let Some(open) = &pane.open
                && let (Some(scene_id), Doc::Document(editor)) = (open.document_id(), &open.doc)
            {
                open_scenes.insert(scene_id.clone());
                let ed = editor.read(cx);
                if let Some((note, range)) = ed
                    .annotations()
                    .iter()
                    .filter(|(a, _)| a.kind == Kind::NextTime)
                    .max_by_key(|(a, _)| &a.created)
                {
                    consider(scene_id, note, range.cloned());
                }
            }
        }

        for scene_id in self.project.structure.documents() {
            if open_scenes.contains(scene_id) {
                continue;
            }
            let notes = self.project.annotations(scene_id);
            if let Some((note, range)) = notes
                .iter()
                .filter(|(a, _)| a.kind == Kind::NextTime)
                .max_by_key(|(a, _)| &a.created)
            {
                consider(scene_id, note, range.cloned());
            }
        }

        best
    }

    fn on_next_time(&mut self, _: &NextTime, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.annotated_editor(cx) else {
            return self.report("Open a scene to leave a reminder.".into(), cx);
        };
        let at = editor.read(cx).cursor(cx);
        let before = self.reminder(cx).cloned();
        let initial = before.as_ref().map(|note| note.body.clone()).unwrap_or_default();
        let heading = format!("{} — Reminder", self.note_heading(cx));
        self.prompt(
            "Reminder",
            "Leave a reminder here and keep a copy in the Inbox.",
            initial,
            "Save",
            move |this, text, window, cx| {
                let body = text.trim();
                if body.is_empty() || body.contains(['\n', '\r']) {
                    return Err("Write one line for the reminder.".into());
                }
                if this.annotated_editor(cx).as_ref() != Some(&editor)
                    || this.reminder(cx) != before.as_ref()
                    || editor.read(cx).cursor(cx) != at
                {
                    return Err("The scene changed. Choose where to leave the reminder again.".into());
                }
                this.append_inbox(&heading, body, window, cx)?;
                let mut reminder = Annotation::new(Kind::NextTime, AUTHOR_HUMAN);
                reminder.body = body.to_owned();
                editor.update(cx, |editor, cx| {
                    if let Some(previous) = &before {
                        editor.remove_annotation(&previous.id, cx);
                    }
                    editor.add_annotation(reminder, Some(at..at), cx);
                });
                Ok(())
            },
            window,
            cx,
        );
    }

    fn on_jump_to_reminder(&mut self, _: &JumpToReminder, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(editor), Some(note)) = (self.annotated_editor(cx), self.reminder(cx)) else {
            return self.report("This scene has no reminder.".into(), cx);
        };
        let Some(place) = editor.read(cx).annotations().range(&note.id) else {
            return self.report("The reminder lost its place. Save it again at the new cursor position.".into(), cx);
        };
        self.leave_place(cx);
        editor.update(cx, |editor, cx| {
            editor.set_cursor(place.start, window, cx);
            editor.flash_arrival(None, cx);
            editor.focus(window, cx);
        });
    }

    fn on_dismiss_reminder(&mut self, _: &DismissReminder, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(editor), Some(note)) = (self.annotated_editor(cx), self.reminder(cx)) else {
            return self.report("This scene has no reminder.".into(), cx);
        };
        let id = note.id.clone();
        editor.update(cx, |editor, cx| {
            editor.remove_annotation(&id, cx);
            editor.focus(window, cx);
        });
    }

    /// Open the document containing the active reminder, jump to its position,
    /// and display the reminder in a read-only modal.
    pub(super) fn open_active_reminder(&mut self, show_modal: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.active_reminder(cx) else {
            return self.report("There is no active reminder.".into(), cx);
        };
        self.open_document(active.scene_id.clone(), true, window, cx);
        if let Some(place) = &active.place
            && let Some(editor) = self.annotated_editor(cx)
        {
            let start = place.start;
            editor.update(cx, |editor, cx| {
                editor.set_cursor(start, window, cx);
                editor.flash_arrival(None, cx);
            });
        }
        if show_modal {
            self.open_reminder_modal(active, window, cx);
        }
    }

    /// Show the active reminder in a read-only modal with Close (keeps it
    /// active) and Dismiss (removes the annotation).
    pub(super) fn open_reminder_modal(
        &mut self,
        active: ActiveReminder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let body = active.note.body.clone();
        let meta = format!("{} · {}", active.scene_title, time_label(&active.note.created));
        let input = cx.new(|cx| TextareaState::new(window, cx).rows(4).default_value(body));
        let this = cx.entity().downgrade();
        let scene_id = active.scene_id.clone();
        let note_id = active.note.id.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let accent = cx.theme().magenta;
            let muted = cx.theme().muted_foreground;
            let (this, scene_id, note_id) = (this.clone(), scene_id.clone(), note_id.clone());
            let footer = DialogFooter::new()
                .child(DialogClose::new().trigger(|button| button.label("Close")))
                .child(
                    div().debug_selector(|| "modal-dismiss-reminder".into()).child(
                        Button::new("modal-dismiss-reminder")
                            .danger()
                            .label("Dismiss")
                            .tooltip("Keep the copy in the Inbox")
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                this.update(cx, |ws, cx| {
                                    ws.dismiss_reminder_by_id(&scene_id, &note_id, window, cx);
                                })
                                .ok();
                            }),
                    ),
                );
            dialog
                .title("Reminder")
                .w(px(500.))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .text_xs()
                                .text_color(muted)
                                .child(Icon::new(IconName::Bell).xsmall().text_color(accent))
                                .child(meta.clone()),
                        )
                        .child(Textarea::new(&input).readonly(true))
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("Closing keeps the reminder active. Dismissing removes it from the scene (a copy stays in the Inbox)."),
                        ),
                )
                .footer(footer)
        });
    }

    fn dismiss_reminder_by_id(
        &mut self,
        scene_id: &Slug,
        note_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open_document_id() != Some(scene_id) {
            self.open_document(scene_id.clone(), true, window, cx);
        }
        if let Some(editor) = self.annotated_editor(cx) {
            editor.update(cx, |editor, cx| {
                editor.remove_annotation(note_id, cx);
                editor.focus(window, cx);
            });
        }
    }

    /// Prominent colored badge for the bottom status bar whenever an active
    /// reminder exists anywhere in the project.
    pub(super) fn render_reminder_badge(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let active = self.active_reminder(cx)?;
        let theme = cx.theme();
        let accent = theme.magenta;
        let preview = excerpt(&active.note.body, 32);
        let tip = format!("{} — {} (click to open reminder)", active.scene_title, active.note.body);
        Some(
            h_flex()
                .id("status-reminder-badge")
                .debug_selector(|| "status-reminder-badge".into())
                .flex_none()
                .gap_1()
                .px_2()
                .py(px(1.))
                .rounded_sm()
                .border_1()
                .border_color(accent.opacity(0.75))
                .bg(accent.opacity(0.2))
                .text_xs()
                .text_color(accent)
                .cursor_pointer()
                .hover(move |s| s.bg(accent.opacity(0.32)))
                .tooltip(crate::keys::tip(tip))
                .child(Icon::new(IconName::Bell).xsmall())
                .child(div().font_semibold().child("Reminder"))
                .child(div().max_w(px(180.)).truncate().text_color(theme.foreground).child(preview))
                .on_click(cx.listener(|this, _, window, cx| this.open_active_reminder(true, window, cx)))
                .into_any_element(),
        )
    }

    pub(super) fn scene_with_reminder(&self, editor: &Entity<ProseEditor>, cx: &mut Context<Self>) -> AnyElement {
        let Some(text) = latest(editor.read(cx)).map(|note| note.body.clone()) else {
            return editor.clone().into_any_element();
        };
        let theme = cx.theme();
        let accent = theme.magenta;
        let bar = h_flex()
            .flex_none()
            .w_full()
            .gap_2()
            .px_2()
            .py_1()
            .text_sm()
            .bg(theme.sidebar)
            .border_t_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .id("reminder")
                    .debug_selector(|| "reminder".into())
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .items_center()
                    .cursor_pointer()
                    .tooltip(crate::keys::tip(text.clone()))
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1()
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .border_1()
                            .border_color(accent.opacity(0.75))
                            .bg(accent.opacity(0.2))
                            .text_xs()
                            .font_semibold()
                            .text_color(accent)
                            .child(Icon::new(IconName::Bell).xsmall())
                            .child("Reminder"),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(text))
                    .on_click(cx.listener(|this, _, window, cx| this.on_next_time(&NextTime, window, cx))),
            )
            .child(
                Button::new("jump-reminder").ghost().xsmall().label("Jump to").on_click(
                    cx.listener(|this, _, window, cx| this.on_jump_to_reminder(&JumpToReminder, window, cx)),
                ),
            )
            .child(
                Button::new("dismiss-reminder")
                    .ghost()
                    .xsmall()
                    .label("Dismiss")
                    .tooltip("Keep the copy in the Inbox")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.on_dismiss_reminder(&DismissReminder, window, cx)
                    })),
            );
        v_flex().size_full().child(div().flex_1().min_h_0().child(editor.clone())).child(bar).into_any_element()
    }
}
