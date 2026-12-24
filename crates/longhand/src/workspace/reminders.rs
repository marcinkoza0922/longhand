//! A one-line reminder at the cursor. The Inbox keeps a copy even after
//! dismissal. The scene owns the live point, so it follows edits and moves.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};

use super::Workspace;
use crate::editor::SceneEditor;

actions!(workspace, [NextTime, JumpToReminder, DismissReminder]);

// A merge can bring more than one reminder into a scene. Show each in turn.
fn latest(editor: &SceneEditor) -> Option<&Annotation> {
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

    fn on_next_time(&mut self, _: &NextTime, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.annotated_editor(cx) else {
            return self.report("Open a scene to leave a reminder.".into(), cx);
        };
        let at = editor.read(cx).cursor(cx);
        let before = self.reminder(cx).cloned();
        let initial = before.as_ref().map(|note| note.body.clone()).unwrap_or_default();
        let heading = format!("{} — Next time", self.note_heading(cx));
        self.prompt(
            "Next time",
            "Leave a reminder here and keep a copy in the Inbox.",
            initial,
            "Save",
            move |this, text, window, cx| {
                let body = text.trim();
                if body.is_empty() || body.contains(['\n', '\r']) {
                    return Err("Write one line for next time.".into());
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

    pub(super) fn scene_with_reminder(&self, editor: &Entity<SceneEditor>, cx: &mut Context<Self>) -> AnyElement {
        let note = latest(editor.read(cx)).map(|note| note.body.clone());
        let cuts = editor.read(cx).annotations().iter().filter(|(a, _)| a.is_cut()).count();
        if note.is_none() && cuts == 0 {
            return editor.clone().into_any_element();
        }
        let theme = cx.theme();
        let bar =
            h_flex()
                .flex_none()
                .w_full()
                .gap_2()
                .px_2()
                .py_1()
                .text_sm()
                .bg(theme.sidebar)
                .border_t_1()
                .border_color(theme.border)
                .when_some(note, |bar, text| {
                    bar.child(
                        div()
                            .id("next-time")
                            .debug_selector(|| "next-time".into())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .tooltip(crate::keys::tip(text.clone()))
                            .child(format!("Next time · {text}"))
                            .on_click(cx.listener(|this, _, window, cx| this.on_next_time(&NextTime, window, cx))),
                    )
                    .child(Button::new("jump-reminder").ghost().xsmall().label("Jump").on_click(
                        cx.listener(|this, _, window, cx| this.on_jump_to_reminder(&JumpToReminder, window, cx)),
                    ))
                    .child(
                        Button::new("dismiss-reminder")
                            .ghost()
                            .xsmall()
                            .label("Dismiss")
                            .tooltip("Keep the copy in the Inbox")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.on_dismiss_reminder(&DismissReminder, window, cx)
                            })),
                    )
                })
                .when(cuts > 0, |bar| {
                    bar.child(
                        Button::new("show-cuts")
                            .ghost()
                            .xsmall()
                            .label(format!("Cuts · {cuts}"))
                            .tooltip("Outside the manuscript and word count")
                            .on_click(cx.listener(|this, _, window, cx| this.show_cuts(window, cx))),
                    )
                });
        v_flex().size_full().child(div().flex_1().min_h_0().child(editor.clone())).child(bar).into_any_element()
    }
}
