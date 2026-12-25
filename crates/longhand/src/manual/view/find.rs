//! Search across the entire manual from the header's fuzzy search bar:
//! updating ranked results, stepping between them with the keyboard,
//! opening a result and clearing the search.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use super::super::search;
use super::{CloseFind, Find, FindNext, FindPrevious, ManualView, OpenResult};

impl ManualView {
    /// Whether a search query is active and results replace the chapter page.
    pub(super) fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    pub(super) fn on_find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn on_close_find(&mut self, _: &CloseFind, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_search(window, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_empty() && self.hits.is_empty() {
            return;
        }
        self.search.update(cx, |search, cx| search.set_value(String::new(), window, cx));
        self.query.clear();
        self.hits.clear();
        self.results_scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    pub(super) fn on_search_event(
        &mut self,
        search: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let query = search.read(cx).value().to_string();
                self.query_changed(query, cx);
            }
            InputEvent::PressEnter { .. } => self.open_selected_or_first(window, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        if query == self.query {
            return;
        }
        self.query = query;
        self.update_hits();
        self.results_scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    pub(super) fn update_hits(&mut self) {
        self.hits = search::search(&self.query, &self.entries);
    }

    /// The visible result row that currently holds keyboard focus.
    fn selected_hit(&self, window: &Window, cx: &App) -> Option<usize> {
        self.hits.iter().position(|hit| {
            self.result_rows
                .get(&(hit.chapter, hit.anchor.clone()))
                .is_some_and(|handle| handle.contains_focused(window, cx))
        })
    }

    fn select_hit(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hit) = self.hits.get(ix) else { return };
        let key = (hit.chapter, hit.anchor.clone());
        let handle = self.result_rows.entry(key).or_insert_with(|| cx.focus_handle()).clone();
        handle.focus(window, cx);
        self.results_scroll.scroll_to_item(ix);
        cx.notify();
    }

    pub(super) fn on_find_next(&mut self, _: &FindNext, window: &mut Window, cx: &mut Context<Self>) {
        if !self.searching() || self.hits.is_empty() {
            return;
        }
        let next = self.selected_hit(window, cx).map_or(0, |ix| ix + 1);
        if next < self.hits.len() {
            self.select_hit(next, window, cx);
        }
    }

    pub(super) fn on_find_previous(&mut self, _: &FindPrevious, window: &mut Window, cx: &mut Context<Self>) {
        if !self.searching() {
            return;
        }
        match self.selected_hit(window, cx) {
            Some(0) | None => self.search.focus_handle(cx).focus(window, cx),
            Some(ix) => self.select_hit(ix - 1, window, cx),
        }
    }

    pub(super) fn on_open_result(&mut self, _: &OpenResult, window: &mut Window, cx: &mut Context<Self>) {
        self.open_selected_or_first(window, cx);
    }

    fn open_selected_or_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ix = self.selected_hit(window, cx).unwrap_or(0);
        self.open_hit(ix, window, cx);
    }

    pub(super) fn open_hit(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((chapter, anchor)) = self.hits.get(ix).map(|h| (h.chapter, h.anchor.clone())) else {
            return;
        };
        let anchor = (!anchor.is_empty()).then_some(anchor);
        self.go_to_place(chapter, anchor.as_deref(), true, cx);
        self.clear_search(window, cx);
        self.focus.focus(window, cx);
    }
}
