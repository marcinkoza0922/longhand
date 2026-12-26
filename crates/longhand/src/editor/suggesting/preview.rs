//! The proposed text sits beside the original passage, within its own focus scope.

use gpui_kit::component::input::{Editor, Input};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use super::SceneEditor;

impl SceneEditor {
    pub(in crate::editor) fn suggestion_preview(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let draft = self.draft()?;
        let bounds = self.state.read(cx).range_to_bounds(&draft.range);
        let position = bounds.map_or_else(|| self.state.read(cx).input_bounds().origin, |b| b.bottom_left());
        let original = draft.base.get(draft.range.clone()).unwrap_or_default();
        let theme = cx.theme();
        let caption = if original.is_empty() { "Insert".to_owned() } else {
            format!("− {}", super::super::annotations::excerpt(original, 60))
        };
        let card = v_flex().id("typing-suggestion").track_focus(&draft.focus)
            .w(rems(20.)).p_2().gap_1().rounded_md().border_1().border_color(theme.border)
            .bg(theme.background).shadow_md()
            .capture_action(cx.listener(|this, _: &gpui_base::input::MoveLeft, window, cx| {
                this.draft_edge(true, false, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &gpui_base::input::MoveRight, window, cx| {
                this.draft_edge(false, false, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &gpui_base::input::Backspace, window, cx| {
                this.draft_edge(true, true, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &gpui_base::input::Delete, window, cx| {
                this.draft_edge(false, true, window, cx);
            }))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.cancel_draft(window, cx);
                }
            }))
            .child(h_flex().gap_2().child(div().flex_1().min_w_0().truncate().child(caption))
                .child(Button::new("reason").small().ghost().label("More").on_click(cx.listener(|this, _, _, cx| {
                    if let Some(draft) = this.draft_mut() {
                        draft.more = !draft.more;
                        cx.notify();
                    }
                }))))
            .child(h_flex().gap_1().child(if draft.input.read(cx).value().is_empty() { "Remove" } else { "+" })
                .child(div().flex_1().min_w_0().child(Editor::new(&draft.input).h(rems(3.)))))
            .when(draft.more, |card| card.child(Input::new(&draft.reason)))
            .when_some(draft.error.clone(), |card, error| card
                .child(div().text_color(theme.danger).child(error))
                .child(h_flex().gap_1()
                    .child(Button::new("copy-draft").small().label("Copy text").on_click(cx.listener(|this, _, _, cx| {
                        if let Some(draft) = this.draft() {
                            cx.write_to_clipboard(ClipboardItem::new_string(draft.input.read(cx).text().to_string()));
                        }
                    })))
                    .child(Button::new("retry-draft").small().label("Review again").on_click(cx.listener(|this, _, _, cx| {
                        this.finish_draft(cx);
                    })))));
        let marker = bounds.filter(|_| original.is_empty()).map(|b| {
            deferred(anchored().position(b.origin).child(div().w(px(2.)).h(b.size.height).bg(theme.primary)))
        });
        Some(div().absolute().children(marker)
            .child(deferred(anchored().position(position).snap_to_window().child(card))).into_any_element())
    }
}
