//! Edit a single web occurrence, checking the page again after parsing.

use std::{cell::Cell, rc::Rc};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::input::{IndentInline, OutdentInline, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::{
    markdown::web::{self, Form, Format},
    web::WebAddress,
};

use super::{ProseKind, SceneEditor, WebTarget};

const STALE: &str = "The page or selection changed. Copy your address, cancel and try again.";
const AMBIGUOUS: &str = "This address would change how the link is read. Try another address or copy it, cancel and edit the text directly.";

struct Edit {
    editor: WeakEntity<SceneEditor>,
    target: WebTarget,
    field: Entity<TextareaState>,
    error: Cell<Option<&'static str>>,
    busy: Cell<bool>,
    closed: Cell<bool>,
}

impl Edit {
    fn submit(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        if self.closed.get() || self.busy.get() {
            return;
        }
        let Some(editor) = self.editor.upgrade() else {
            self.fail(STALE, window);
            return;
        };
        let page = editor.read(cx);
        let Some(old) = page.live_address(&self.target, cx) else {
            self.fail(STALE, window);
            return;
        };
        let value = self.field.read(cx).value();
        let address = match WebAddress::parse_single(&value) {
            Ok(address) => address,
            Err(error) => {
                self.fail(
                    match error {
                        longhand_core::web::AddressError::Invalid => {
                            "Enter a valid HTTP or HTTPS address without credentials."
                        }
                        longhand_core::web::AddressError::SuppliedTooLong => {
                            "The address exceeds 8,192 bytes."
                        }
                        longhand_core::web::AddressError::BrowserTooLong => {
                            "The browser URL exceeds 8,192 bytes after encoding."
                        }
                    },
                    window,
                );
                return;
            }
        };
        if address == old {
            window.close_dialog(cx);
            return;
        }
        self.busy.set(true);
        self.error.set(None);
        let text = page.text.clone();
        let hit = self.target.occurrence.clone();
        let format = match page.kind {
            ProseKind::Formatted => Format::Markdown,
            ProseKind::PlainText => Format::Literal,
        };
        let task =
            cx.background_spawn(async move { web::replacement(&text, format, &hit, &address) });
        let edit = self.clone();
        window
            .spawn(cx, async move |cx| {
                let result = task.await;
                // A closed window has no dialog left to update.
                cx.update(|window, cx| {
                    if edit.closed.get() {
                        return;
                    }
                    if edit.field.read(cx).value() != value {
                        edit.fail("The address changed. Save again.", window);
                        return;
                    }
                    let Some(new) = result else {
                        edit.fail(AMBIGUOUS, window);
                        return;
                    };
                    let saved = editor.update(cx, |page, cx| {
                        if page.live_address(&edit.target, cx).is_none() {
                            return false;
                        }
                        let range = edit.target.occurrence.range.clone();
                        let Some(found) = page.text.get(range.clone()) else {
                            return false;
                        };
                        page.replace_matches(&[(range, found.to_owned(), new)], window, cx)
                    });
                    if saved {
                        window.close_dialog(cx);
                    } else {
                        edit.fail(STALE, window);
                    }
                })
                .ok();
            })
            .detach();
    }

    fn fail(&self, message: &'static str, window: &mut Window) {
        self.busy.set(false);
        self.error.set(Some(message));
        window.refresh();
    }
}

impl SceneEditor {
    pub(crate) fn edit_web(&self, target: &WebTarget, window: &mut Window, cx: &mut Context<Self>) {
        let Some(address) = self.live_address(target, cx) else {
            return;
        };
        let edit = Rc::new(Edit {
            editor: cx.weak_entity(),
            target: target.clone(),
            field: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(4)
                    .submit_on_enter(true)
                    .default_value(address.supplied().to_owned())
            }),
            error: Cell::new(None),
            busy: Cell::new(false),
            closed: Cell::new(false),
        });
        let cancel = cx.focus_handle();
        let save = cx.focus_handle();
        window.open_dialog(cx, move |dialog, window, cx| {
            let first = edit.field.read(cx).focus_handle(cx);
            let previous = first.clone();
            let next = cancel.clone();
            let last = save.clone();
            let cancel_key = cancel.clone();
            let closed = edit.clone();
            let enter = edit.clone();
            let submit = edit.clone();
            dialog
                .title("Edit web address")
                .close_button(false)
                .w(px(560.).min(window.viewport_size().width * 0.9))
                .on_close(move |_, _, _| closed.closed.set(true))
                .on_ok(move |_, window, cx| {
                    if cancel_key.is_focused(window) {
                        return true;
                    }
                    enter.submit(window, cx);
                    false
                })
                .child(v_flex()
                    .gap_2()
                    .text_sm()
                    .capture_action(move |_: &IndentInline, window, cx| {
                        next.focus(window, cx);
                        cx.stop_propagation();
                    })
                    .capture_action(move |_: &OutdentInline, window, cx| {
                        if first.is_focused(window) { &last } else { &previous }.focus(window, cx);
                        cx.stop_propagation();
                    })
                    .child("Web address *")
                    .child(Textarea::new(&edit.field).aria_label("Web address *"))
                    .when(edit.target.occurrence.form == Form::Reference, |body| {
                        body.child("Save turns this use into an inline link. The definition and other uses stay as they are.")
                    })
                    .children(edit.error.get().map(|message| {
                        div().debug_selector(|| "web-error".into()).text_color(cx.theme().danger).child(message)
                    })))
                .footer(DialogFooter::new()
                    .child(Button::new("web-cancel")
                        .track_focus(&cancel)
                        .label("Cancel")
                        .on_click(|_, window, cx| window.close_dialog(cx)))
                    .child(div().debug_selector(|| "web-save".into()).child(
                        Button::new("web-save")
                            .track_focus(&save)
                            .primary()
                            .label("Save")
                            .on_click(move |_, window, cx| submit.submit(window, cx)))))
        });
    }
}
