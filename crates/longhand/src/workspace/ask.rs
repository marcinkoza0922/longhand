//! Prompt dialogs: asking the writer for a line or a few lines of text (the
//! text box itself is `prompt`).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Workspace, prompt};

impl Workspace {
    /// Ask for one line of text in a dialog. `submit` returns an error
    /// message to show in the status bar, or `Ok` to close.
    #[expect(clippy::too_many_arguments, reason = "a dialog's parts, plus GPUI's window and context")]
    pub(super) fn prompt(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        initial: String,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) -> Result<(), String> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        self.ask(prompt::PromptBox::Line(input), title.into(), detail.into(), ok, Rc::new(submit), window, cx);
    }

    /// Ask for text that may run to several lines (a comment, a reply): Enter
    /// starts a new line, Ctrl+Enter (or the OK button) submits, Escape
    /// cancels. Otherwise like [`Self::prompt`].
    #[expect(clippy::too_many_arguments, reason = "a dialog's parts, plus GPUI's window and context")]
    pub(super) fn prompt_text(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        initial: String,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) -> Result<(), String> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| component::input::TextareaState::new(window, cx).auto_grow(4, 12).default_value(initial));
        self.ask(prompt::PromptBox::Text(input), title.into(), detail.into(), ok, Rc::new(submit), window, cx);
    }

    /// The dialog behind [`Self::prompt`] and [`Self::prompt_text`]. The
    /// initial text starts selected, so typing replaces it.
    #[expect(clippy::too_many_arguments, reason = "a dialog's parts, plus GPUI's window and context")]
    pub(super) fn ask(
        &mut self,
        input: prompt::PromptBox,
        title: SharedString,
        detail: SharedString,
        ok: &'static str,
        submit: prompt::Submit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        input.select_all(cx);
        // Enter can fire both the input event and the dialog's OK. Only
        // the first may submit and close, or we'd close the picker below.
        let done = Rc::new(Cell::new(false));
        let run = {
            let input = input.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if done.replace(true) {
                    return false;
                }
                match submit(this, input.value(cx), window, cx) {
                    Ok(()) => this.notice = None,
                    Err(message) => this.report(message.into(), cx),
                }
                true
            }
        };
        let run = Rc::new(run);
        // Restore focus immediately on Enter even when the dialog's OK
        // already started closing it. Otherwise the next key is lost
        // while the dialog plays its exit animation.
        // Several lines: Enter is a new line, and only Ctrl+Enter submits.
        let previous_focus = window.focused(cx);
        let multi_line = matches!(input, prompt::PromptBox::Text(_));
        let on_event = {
            let run = run.clone();
            move |this: &mut Self, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>| {
                if let InputEvent::PressEnter { secondary, .. } = event
                    && (*secondary || !multi_line)
                {
                    if run(this, window, cx) {
                        window.close_dialog(cx);
                    }
                    if let Some(focus) = &previous_focus {
                        focus.focus(window, cx);
                    }
                }
            }
        };
        self._dialog_subscription = Some(match &input {
            prompt::PromptBox::Line(line) => cx.subscribe_in(line, window, move |this, _, e, w, cx| on_event(this, e, w, cx)),
            prompt::PromptBox::Text(text) => cx.subscribe_in(text, window, move |this, _, e, w, cx| on_event(this, e, w, cx)),
        });
        let this = cx.entity().downgrade();
        let initial_focus = Cell::new(true);
        let submit_hint = format!("{} to {}", if cfg!(target_os = "macos") { "⌘↩" } else { "Ctrl+Enter" }, ok.to_lowercase());
        window.open_dialog(cx, move |dialog, window, cx| {
            if initial_focus.replace(false) {
                input.focus_handle(cx).focus(window, cx);
            }
            let (this, run) = (this.clone(), run.clone());
            let muted = cx.theme().muted_foreground;
            dialog
                .title(title.clone())
                .w(px(if multi_line { 480. } else { 420. }))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .id("prompt-detail")
                                .max_h(px(120.))
                                .overflow_y_scroll()
                                .text_sm()
                                .text_color(muted)
                                .child(detail.clone()),
                        )
                        .child(input.element()),
                )
                .footer(
                    DialogFooter::new()
                        .when(multi_line, |footer| {
                            footer.child(
                                div()
                                    .debug_selector(|| "prompt-hint".into())
                                    .flex_1()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(submit_hint.clone()),
                            )
                        })
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("prompt-ok").primary().label(ok))),
                )
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| run(this, window, cx)).unwrap_or(true)
                })
        });
    }
}
