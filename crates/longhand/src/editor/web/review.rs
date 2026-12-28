//! Confirm the exact serialized destination before handing it to the OS.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::input::{IndentInline, OutdentInline, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::web::WebAddress;

use super::{SceneEditor, WebTarget};

const CHANGED: &str = "The page, selection or address changed. Cancel and review the link again.";

#[derive(Default)]
struct Submission {
    finished: Cell<bool>,
    error: Cell<Option<&'static str>>,
}

impl Submission {
    fn submit(
        &self,
        reviewed: &str,
        supplied: Option<&str>,
        open: impl FnOnce(&str) -> Result<(), &'static str>,
    ) -> bool {
        if self.finished.replace(true) {
            return false;
        }
        let result = supplied
            .and_then(|value| WebAddress::parse(value).ok())
            .filter(|address| address.browser_url() == reviewed)
            .ok_or(CHANGED)
            .and_then(|address| open(address.browser_url()));
        if let Err(message) = result {
            self.error.set(Some(message));
            self.finished.set(false);
            return false;
        }
        true
    }
}

impl SceneEditor {
    pub(crate) fn review_web(
        &self,
        target: &WebTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(address) = self.live_address(target, cx) else {
            return;
        };
        let editor = cx.weak_entity();
        let target = target.clone();
        let submission = Rc::new(Submission::default());
        let copy_focus = cx.focus_handle();
        let cancel_focus = cx.focus_handle();
        let open_focus = cx.focus_handle();
        let browser = cx.new(|cx| {
            TextareaState::new(window, cx)
                .submit_on_enter(true)
                .rows(4)
                .default_value(address.browser_url().to_owned())
        });
        let original = (address.supplied() != address.browser_url()).then(|| {
            cx.new(|cx| {
                TextareaState::new(window, cx)
                    .submit_on_enter(true)
                    .rows(3)
                    .default_value(address.supplied().to_owned())
            })
        });
        window.open_dialog(cx, move |dialog, window, cx| {
            let submit = {
                let (editor, target, submission, address) = (
                    editor.clone(),
                    target.clone(),
                    submission.clone(),
                    address.clone(),
                );
                move |window: &mut Window, cx: &mut App| {
                    let live = editor
                        .upgrade()
                        .and_then(|e| e.read(cx).live_address(&target, cx));
                    let sent = submission.submit(
                        address.browser_url(),
                        live.as_ref().map(WebAddress::supplied),
                        |url| {
                            cx.open_url(url);
                            Ok(())
                        },
                    );
                    window.refresh();
                    sent
                }
            };
            let copy = {
                let (editor, target, submission) =
                    (editor.clone(), target.clone(), submission.clone());
                move |window: &mut Window, cx: &mut App| {
                    if let Some(address) = editor
                        .upgrade()
                        .and_then(|e| e.read(cx).live_address(&target, cx))
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            address.supplied().to_owned(),
                        ));
                    } else {
                        submission.error.set(Some(CHANGED));
                        window.refresh();
                    }
                }
            };
            let first = browser.read(cx).focus_handle(cx);
            let second = original
                .as_ref()
                .map(|state| state.read(cx).focus_handle(cx));
            let copy_button = copy_focus.clone();
            let last = open_focus.clone();
            let previous = first.clone();
            let mut body = v_flex()
                .gap_2()
                .text_sm()
                .capture_action(move |_: &IndentInline, window, cx| {
                    let next = second
                        .as_ref()
                        .filter(|_| first.is_focused(window))
                        .unwrap_or(&copy_button);
                    next.focus(window, cx);
                    cx.stop_propagation();
                })
                .capture_action(move |_: &OutdentInline, window, cx| {
                    let previous = if previous.is_focused(window) {
                        &last
                    } else {
                        &previous
                    };
                    previous.focus(window, cx);
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .font_semibold()
                        .text_lg()
                        .debug_selector(|| "web-host".into())
                        .child(address.ascii_host().to_owned()),
                )
                .child("Browser address")
                .child(
                    Textarea::new(&browser)
                        .readonly(true)
                        .aria_label("Browser address"),
                );
            if let Some(original) = &original {
                body = body.child("Original address").child(
                    Textarea::new(original)
                        .readonly(true)
                        .aria_label("Original address"),
                );
            }
            let confirm = submit.clone();
            let copy_on_enter = copy.clone();
            let copy_key = copy_focus.clone();
            let cancel_key = cancel_focus.clone();
            let closed = submission.clone();
            dialog
                .title("Open in browser?")
                .close_button(false)
                .w(px(560.).min(window.viewport_size().width * 0.9))
                .on_close(move |_, _, _| closed.finished.set(true))
                .on_ok(move |_, window, cx| {
                    if copy_key.is_focused(window) {
                        copy_on_enter(window, cx);
                        return false;
                    }
                    cancel_key.is_focused(window) || confirm(window, cx)
                })
                .child(
                    body.children(
                        submission
                            .error
                            .get()
                            .map(|message| div().text_color(cx.theme().danger).child(message)),
                    ),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            div().debug_selector(|| "web-copy".into()).child(
                                Button::new("web-copy")
                                    .track_focus(&copy_focus)
                                    .outline()
                                    .label("Copy web address")
                                    .on_click(move |_, window, cx| copy(window, cx)),
                            ),
                        )
                        .child(
                            Button::new("web-cancel")
                                .track_focus(&cancel_focus)
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            div().debug_selector(|| "web-open".into()).child(
                                Button::new("web-open")
                                    .track_focus(&open_focus)
                                    .primary()
                                    .label("Open in browser")
                                    .on_click(move |_, window, cx| {
                                        if submit(window, cx) {
                                            window.close_dialog(cx);
                                        }
                                    }),
                            ),
                        ),
                )
        });
    }
}

#[::core::prelude::v1::test]
fn web_submission_requires_exact_review_and_retries_once() {
    let review = Submission::default();
    let calls = Cell::new(0);
    let url = "https://example.test/";
    let open = |actual: &str| {
        assert_eq!(actual, url);
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            Err("Browser unavailable. Try again or copy the address.")
        } else {
            Ok(())
        }
    };
    for value in [
        None,
        Some("https://decoy.test/"),
        Some(&format!("https://example.test:443/{}", "a".repeat(8170))),
        Some(&format!("{url}{}é", "a".repeat(8166))),
    ] {
        assert!(!review.submit(url, value, open));
        assert_eq!(calls.get(), 0);
    }
    let supplied = Some("HTTPS://EXAMPLE.TEST:443");
    assert!(!review.submit(url, supplied, open));
    assert!(review.error.get().is_some());
    assert!(review.submit(url, supplied, open));
    assert!(!review.submit(url, supplied, open));
    assert_eq!(calls.get(), 2);
}
