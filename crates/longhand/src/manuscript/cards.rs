//! What the corkboard's cards and the outline's rows draw alike: thread dots,
//! and word counts.

use gpui_kit::component::h_flex;
use gpui_kit::*;
use longhand_core::Slug;

use super::model::ThreadMark;
use crate::inspector::thousands;
use crate::story::colors::thread_color;

/// A dot per thread, in its color, with their names in a tooltip.
pub(super) fn thread_dots(scene: &Slug, threads: &[ThreadMark], cx: &App) -> AnyElement {
    if threads.is_empty() {
        return div().into_any_element();
    }
    let names: Vec<&str> = threads.iter().map(|thread| thread.title.as_str()).collect();
    let dot = |thread: &ThreadMark| {
        let color = thread_color(thread.color.as_deref(), thread.index, cx);
        div().size(px(8.)).rounded_full().bg(color)
    };
    h_flex()
        .id(SharedString::from(format!("threads-{scene}")))
        .flex_none()
        .gap_1()
        .children(threads.iter().map(dot))
        .tooltip(crate::keys::tip(names.join(", ")))
        .into_any_element()
}

/// "1,200 words".
pub(crate) fn words(n: usize) -> String {
    if n == 1 { "1 word".to_owned() } else { format!("{} words", thousands(n)) }
}

pub(super) fn thousands_of(goal: u32) -> String {
    usize::try_from(goal).map_or_else(|_| goal.to_string(), thousands)
}
