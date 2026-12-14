//! Find in the manual's page: the find bar's query, its matches across the
//! chapter's sections, stepping between them and scrolling one into view.

use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::text::RangeHighlight;
use gpui_kit::*;

use super::{CloseFind, Find, FindNext, FindPrevious, LINE, ManualView};

impl ManualView {
    pub(super) fn on_find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = true;
        self.find.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
            input.focus(window, cx);
        });
        self.find_dirty = true;
        cx.notify();
    }

    pub(super) fn on_close_find(&mut self, _: &CloseFind, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        self.matches.clear();
        self.current = None;
        for part in &self.parts {
            part.state.update(cx, |state, cx| state.clear_range_highlights(cx));
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn on_find_next(&mut self, _: &FindNext, _: &mut Window, cx: &mut Context<Self>) {
        self.step_match(true, cx);
    }

    pub(super) fn on_find_previous(&mut self, _: &FindPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.step_match(false, cx);
    }

    pub(super) fn on_find_event(&mut self, _: &Entity<InputState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                self.current = None;
                self.find_dirty = true;
                cx.notify();
            }
            InputEvent::PressEnter { shift, .. } => self.step_match(!*shift, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn step_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.update_matches(cx);
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        self.current = Some(match (self.current, forward) {
            (None, true) => self.first_match_from_top(),
            (None, false) => self.first_match_from_top().checked_sub(1).unwrap_or(count - 1),
            (Some(ix), true) => (ix + 1) % count,
            (Some(ix), false) => ix.checked_sub(1).unwrap_or(count - 1),
        });
        self.show_matches(true, cx);
    }

    /// The first match at or after the section at the top of the page.
    fn first_match_from_top(&self) -> usize {
        let top = self.top_section();
        self.matches.iter().position(|(part, _)| *part >= top).unwrap_or(0)
    }

    /// Find the query in the page again, if it changed or the page did.
    pub(super) fn update_matches(&mut self, cx: &mut Context<Self>) {
        if !self.find_dirty {
            return;
        }
        let query = self.find.read(cx).value().to_string();
        let query = query.trim();
        self.matches.clear();
        let mut parsed = true;
        if self.find_open && !query.is_empty() {
            for (ix, part) in self.parts.iter().enumerate() {
                let text = part.state.read(cx).rendered_text();
                parsed &= text.source() == part.section.text.trim_end();
                self.matches.extend(find_all(text.as_str(), query).into_iter().map(|range| (ix, range)));
            }
        }
        // Until every section has been parsed, its text isn't there to find.
        self.find_dirty = !parsed;
        if self.current.is_some_and(|c| c >= self.matches.len()) {
            self.current = None;
        }
        self.show_matches(false, cx);
    }

    /// Highlight every match, the current one more strongly; with `reveal`,
    /// scroll the current one into view.
    fn show_matches(&mut self, reveal: bool, cx: &mut Context<Self>) {
        let theme = cx.theme();
        let (other, current) = (theme.warning.opacity(0.3), theme.warning.opacity(0.75));
        for (ix, part) in self.parts.iter().enumerate() {
            let highlights: Vec<RangeHighlight> = self
                .matches
                .iter()
                .enumerate()
                .filter(|(_, (p, _))| *p == ix)
                .map(|(m, (_, range))| {
                    RangeHighlight::new(range.clone(), if Some(m) == self.current { current } else { other })
                })
                .collect();
            part.state.update(cx, |state, cx| {
                if highlights.is_empty() {
                    state.clear_range_highlights(cx);
                } else {
                    // The ranges were found in this rendered text; if it has been parsed
                    // again since, the stale set is rejected and the next search redoes it.
                    state.set_range_highlights(highlights, cx).ok();
                }
            });
        }
        if reveal && let Some((part, range)) = self.current.and_then(|c| self.matches.get(c)).cloned() {
            self.pending = None;
            self.anchored = None;
            if let Some(part) = self.parts.get(part) {
                part.state.update(cx, |state, cx| {
                    // Best effort, as with the highlights above.
                    state.reveal_range(range, cx).ok();
                });
            }
        }
        cx.notify();
    }
}

/// Scroll the page so a found line is in view, with some room around it.
pub(super) fn reveal_line(scroll: &ScrollHandle, line: Bounds<Pixels>, window: &mut Window) {
    let view = scroll.bounds();
    let margin = px(LINE);
    let mut offset = scroll.offset();
    if line.top() < view.top() + margin {
        offset.y += view.top() + margin - line.top();
    } else if line.bottom() > view.bottom() - margin {
        offset.y -= line.bottom() - (view.bottom() - margin);
    } else {
        return;
    }
    offset.y = offset.y.clamp(-scroll.max_offset().y, px(0.));
    scroll.set_offset(offset);
    window.refresh();
}

/// Where `query` occurs in `text`, ignoring ASCII case.
fn find_all(text: &str, query: &str) -> Vec<Range<usize>> {
    let len = query.len();
    if len == 0 {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut start = 0;
    while start + len <= text.len() {
        // `get` is `None` unless both ends are char boundaries.
        if text.get(start..start + len).is_some_and(|found| found.eq_ignore_ascii_case(query)) {
            found.push(start..start + len);
            start += len;
        } else {
            start += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::find_all;

    #[test]
    #[expect(clippy::single_range_in_vec_init, reason = "a list of one match")]
    fn finds_ignoring_case() {
        assert_eq!(find_all("Pickers and pickers", "picker"), [0..6, 12..18]);
        assert_eq!(find_all("café Café CAFÉ", "café"), [0..5, 6..11], "ASCII case only");
        assert_eq!(find_all("aaa", "aa"), [0..2]);
        assert!(find_all("text", "").is_empty());
    }
}
