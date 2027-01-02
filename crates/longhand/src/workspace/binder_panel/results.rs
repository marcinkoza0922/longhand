//! Feedback beneath the binder filter, including recovery from a hidden undo.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, v_flex};
use gpui_kit::*;

use super::Workspace;
use crate::workspace::ClearBinderFilter;

impl Workspace {
    pub(super) fn binder_results(&self, cx: &mut Context<Self>) -> Option<Div> {
        let empty = self.binder.read(cx).entry(0).is_none();
        let name = self.binder_reveal.hidden.as_ref().and_then(|item| self.title_of(item));
        if !empty && name.is_none() {
            return None;
        }
        let label = name.map_or_else(|| "Clear filter".to_owned(), |title| format!("Reveal {title}"));
        let button = Button::new("clear-binder-filter")
            .outline()
            .small()
            .label(label)
            .on_click(cx.listener(|this, _, window, cx| this.on_clear_binder_filter(&ClearBinderFilter, window, cx)));
        Some(
            v_flex()
                .px_2()
                .pb_2()
                .gap_1()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .children(empty.then_some("No matches"))
                .child(div().debug_selector(|| "clear-binder-filter".into()).child(button)),
        )
    }
}
