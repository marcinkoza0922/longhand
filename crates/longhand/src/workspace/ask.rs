//! Prompt dialogs: asking the writer for a line or a few lines of text (the
//! text box itself is `prompt`).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Workspace, prompt};

pub(super) type Check = Rc<dyn Fn(&mut Context<Workspace>) -> Task<Result<(), String>>>;
pub(super) type Extra = Rc<dyn Fn(&mut App) -> AnyElement>;

impl Workspace {
    /// Ask for one line of text in a dialog. `submit` returns an error
    /// message to show in the status bar, or `Ok` to close.
    #[expect(
        clippy::too_many_arguments,
        reason = "a dialog's parts, plus GPUI's window and context"
    )]
    pub(super) fn prompt(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        initial: String,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) -> Result<(), String>
        + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        self.ask(
            prompt::PromptBox::Line(input),
            title.into(),
            detail.into(),
            ok,
            Rc::new(submit),
            window,
            cx,
        );
    }

    /// Ask for text that may run to several lines (a comment, a reply): Enter
    /// starts a new line, Ctrl+Enter (or the OK button) submits, Escape
    /// cancels. Otherwise like [`Self::prompt`].
    #[expect(
        clippy::too_many_arguments,
        reason = "a dialog's parts, plus GPUI's window and context"
    )]
    pub(super) fn prompt_text(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        initial: String,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) -> Result<(), String>
        + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            component::input::TextareaState::new(window, cx)
                .auto_grow(4, 12)
                .default_value(initial)
        });
        self.ask(
            prompt::PromptBox::Text(input),
            title.into(),
            detail.into(),
            ok,
            Rc::new(submit),
            window,
            cx,
        );
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "feedback form controls and submission"
    )]
    pub(super) fn ask_feedback(
        &mut self,
        title: &str,
        detail: String,
        initial: String,
        ok: &'static str,
        extra: Extra,
        submit: prompt::Submit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            component::input::TextareaState::new(window, cx)
                .auto_grow(3, 7)
                .default_value(initial)
        });
        self.ask_with(
            prompt::PromptBox::Text(input),
            title.to_owned().into(),
            detail.into(),
            ok,
            submit,
            Some(extra),
            window,
            cx,
        );
    }

    /// The dialog behind [`Self::prompt`] and [`Self::prompt_text`]. The
    /// initial text starts selected, so typing replaces it.
    #[expect(
        clippy::too_many_arguments,
        reason = "a dialog's parts, plus GPUI's window and context"
    )]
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
        self.ask_with(input, title, detail, ok, submit, None, window, cx);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "shared dialog controls and submission"
    )]
    pub(super) fn ask_with(
        &mut self,
        input: prompt::PromptBox,
        title: SharedString,
        detail: SharedString,
        ok: &'static str,
        submit: prompt::Submit,
        extra: Option<Extra>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_after(input, title, detail, ok, submit, extra, None, window, cx);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "shared dialog controls and submission"
    )]
    pub(super) fn ask_after(
        &mut self,
        input: prompt::PromptBox,
        title: SharedString,
        detail: SharedString,
        ok: &'static str,
        submit: prompt::Submit,
        extra: Option<Extra>,
        check: Option<Check>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        input.select_all(cx);
        let retain = extra.is_some();
        let error = Rc::new(std::cell::RefCell::new(None::<String>));
        // Enter can fire both the input event and the dialog's OK. Run and
        // close exactly once, closing the dialog BEFORE running `submit` so
        // any new focus (a new document editor, a card synopsis, or a follow-up
        // dialog) isn't overwritten by dialog close focus restoration.
        let done = Rc::new(Cell::new(false));
        let previous_focus = window.focused(cx);
        let lifetime = Rc::new(Cell::new(true));
        let alive = Rc::downgrade(&lifetime);
        let finish = {
            let error = error.clone();
            let previous_focus = previous_focus.clone();
            let done = done.clone();
            Rc::new(
                move |this: &mut Self,
                      value: String,
                      window: &mut Window,
                      cx: &mut Context<Self>| {
                    if retain {
                        if let Err(message) = submit(this, value.clone(), window, cx) {
                            *error.borrow_mut() = Some(message);
                            done.set(false);
                            window.refresh();
                            return;
                        }
                        this.notice = None;
                    }
                    window.close_dialog(cx);
                    if let Some(focus) = &previous_focus {
                        focus.focus(window, cx);
                    }
                    if retain {
                        return;
                    }
                    match submit(this, value, window, cx) {
                        Ok(()) => this.notice = None,
                        Err(message) => this.report(message.into(), cx),
                    }
                },
            )
        };
        let run = {
            let input = input.clone();
            let error = error.clone();
            Rc::new(
                move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    if done.replace(true) {
                        return;
                    }
                    let value = input.value(cx);
                    let Some(check) = &check else {
                        return finish(this, value, window, cx);
                    };
                    let task = check(cx);
                    let (alive, finish, input, done, error) = (
                        alive.clone(),
                        finish.clone(),
                        input.clone(),
                        done.clone(),
                        error.clone(),
                    );
                    cx.spawn_in(window, async move |this, cx| {
                        let result = task.await;
                        if alive.upgrade().is_none_or(|open| !open.get()) {
                            return;
                        }
                        this.update_in(cx, |this, window, cx| {
                            let message = match result {
                                Err(message) => message,
                                Ok(()) if value != input.value(cx) => {
                                    "The text changed. Save again.".into()
                                }
                                Ok(()) => return finish(this, value, window, cx),
                            };
                            *error.borrow_mut() = Some(message);
                            done.set(false);
                            window.refresh();
                        })
                        .ok();
                    })
                    .detach();
                },
            )
        };
        // Several lines: Enter is a new line, and only Ctrl+Enter submits.
        let multi_line = matches!(input, prompt::PromptBox::Text(_));
        let on_event = {
            let run = run.clone();
            move |this: &mut Self,
                  event: &InputEvent,
                  window: &mut Window,
                  cx: &mut Context<Self>| {
                if let InputEvent::PressEnter { secondary, .. } = event
                    && (*secondary || !multi_line)
                {
                    run(this, window, cx);
                }
            }
        };
        self._dialog_subscription = Some(match &input {
            prompt::PromptBox::Line(line) => {
                cx.subscribe_in(line, window, move |this, _, e, w, cx| {
                    on_event(this, e, w, cx)
                })
            }
            prompt::PromptBox::Text(text) => {
                cx.subscribe_in(text, window, move |this, _, e, w, cx| {
                    on_event(this, e, w, cx)
                })
            }
        });
        let this = cx.entity().downgrade();
        let initial_focus = Cell::new(true);
        let submit_hint = format!(
            "{} to {}",
            if cfg!(target_os = "macos") {
                "⌘↩"
            } else {
                "Ctrl+Enter"
            },
            ok.to_lowercase()
        );
        window.open_dialog(cx, move |dialog, window, cx| {
            let open = lifetime.clone();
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
                        .id("prompt-fields")
                        .max_h(window.viewport_size().height * 0.6)
                        .overflow_y_scrollbar()
                        .gap_2()
                        .child(
                            div()
                                .max_h(px(120.))
                                .pr_3()
                                .text_sm()
                                .text_color(muted)
                                .child(detail.clone())
                                .overflow_y_scrollbar()
                                .id("prompt-detail"),
                        )
                        .child(input.element())
                        .children(extra.as_ref().map(|render| render(cx)))
                        .children(error.borrow().clone().map(|message| {
                            div().text_sm().text_color(cx.theme().danger).child(message)
                        })),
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
                        .child(
                            DialogAction::new().child(
                                Button::new("prompt-ok")
                                    .debug_selector(|| "prompt-ok".into())
                                    .primary()
                                    .label(ok),
                            ),
                        ),
                )
                .on_close(move |_, _, _| open.set(false))
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| run(this, window, cx)).ok();
                    false
                })
        });
    }
}
