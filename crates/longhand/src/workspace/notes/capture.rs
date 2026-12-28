//! Capture a plain passage and reveal its verified source snapshot.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{Confirm, DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Enter, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};

use super::bookmark::{Change, Origin};
use super::*;

impl Workspace {
    pub(super) fn on_add_excerpt(
        &mut self,
        _: &AddExcerpt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(origin) = self.bookmark_origin(cx) {
            open(origin, window, cx);
        }
    }
}

impl Origin {
    pub(in crate::workspace) fn capture(&self, window: &mut Window, cx: &mut App) {
        self.owner
            .update(cx, |ws, cx| {
                match ws.check_origin(self, cx.entity_id(), cx) {
                    Ok(_) => open(self.clone(), window, cx),
                    Err(error) => ws.report(error.to_string().into(), cx),
                }
            })
            .ok(); // Window closed.
    }
}

struct Capture {
    origin: Origin,
    passage: Entity<TextareaState>,
    error: Option<String>,
}

impl Render for Capture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let source = self.origin.source();
        let details = [&source.author, &source.publication, &source.accessed]
            .into_iter()
            .filter_map(|value| value.as_deref())
            .collect::<Vec<_>>()
            .join(" · ");
        let body = v_flex()
            .gap_2()
            .child(source.url.clone())
            .child(details)
            .children(
                self.error
                    .as_ref()
                    .map(|error| div().text_color(cx.theme().danger).child(error.clone())),
            )
            .child("Excerpt *")
            .child(
                Textarea::new(&self.passage)
                    .aria_label("Excerpt *")
                    .on_paste(|item, _, _| !matches!(item.entries(), [ClipboardEntry::String(_)])),
            );
        crate::sheet::tab_moves_focus(
            div()
                .id("capture")
                .max_h(window.viewport_size().height * 0.68)
                .pr_3()
                .child(body)
                .overflow_y_scrollbar(),
        )
        .on_action(|enter: &Enter, window, cx| {
            if enter.secondary {
                window.dispatch_action(Box::new(Confirm { secondary: true }), cx);
            } else {
                cx.propagate();
            }
        })
    }
}

fn open(origin: Origin, window: &mut Window, cx: &mut Context<Workspace>) {
    let workspace = cx.weak_entity();
    let passage = cx.new(|cx| TextareaState::new(window, cx).rows(6));
    let form = cx.new(|_| Capture {
        origin,
        passage: passage.clone(),
        error: None,
    });
    let first = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first.replace(false) {
            passage.focus_handle(cx).focus(window, cx);
        }
        let (submit, workspace) = (form.clone(), workspace.clone());
        dialog
            .title("Add excerpt")
            .child(form.clone())
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                    .child(
                        DialogAction::new().child(
                            Button::new("save-excerpt")
                                .debug_selector(|| "save-excerpt".into())
                                .primary()
                                .label("Save"),
                        ),
                    ),
            )
            .on_ok(move |_, window, cx| {
                workspace
                    .update(cx, |ws, cx| {
                        let form = submit.read(cx);
                        let mut origin = form.origin.clone();
                        let change = Change::Add(form.passage.read(cx).value().to_string());
                        match ws.save_bookmark(&mut origin, &change, cx) {
                            Ok(id) => {
                                if let Some(id) = id {
                                    // The dialog restores its previous focus when it closes.
                                    cx.spawn_in(window, async move |ws, cx| {
                                        ws.update_in(cx, |ws, window, cx| {
                                            ws.reveal_capture(&id, window, cx)
                                        })
                                        .ok(); // Window closed.
                                    })
                                    .detach();
                                }
                                true
                            }
                            Err(error) => {
                                submit.update(cx, |form, cx| {
                                    form.error = Some(error.to_string());
                                    form.passage.focus_handle(cx).focus(window, cx);
                                    cx.notify();
                                });
                                false
                            }
                        }
                    })
                    .unwrap_or(true)
            })
    });
}
