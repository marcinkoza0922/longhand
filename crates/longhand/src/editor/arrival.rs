//! Brief arrival highlight after a jump (Back/Forward, Find in Project,
//! Jump to Reminder, Next Diagnostic, Next Annotation), so the eye locks onto
//! the landing spot without hunting for the thin caret.

use std::ops::Range;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::*;
use longhand_core::motion::{self, Object};

use super::ProseEditor;
use crate::arrival::{OPACITY, fade};

impl ProseEditor {
    pub(crate) fn state(&self) -> &Entity<component::input::EditorState> {
        &self.state
    }

    pub(crate) fn highlight_review(&self, range: Option<Range<usize>>, selected: bool, cx: &mut Context<Self>) {
        let decoration = if selected { &self.review_selection } else { &self.review_hover };
        cx.notify();
        let Some(range) = range.filter(|r| !r.is_empty() && self.text_str().get(r.clone()).is_some()) else {
            decoration.clear(cx);
            return;
        };
        let color = crate::theme::document::theme(cx).primary;
        let style = HighlightStyle { background_color: Some(color.opacity(0.32)), ..Default::default() };
        decoration.set(vec![TextDecoration::new(range, style)], cx);
    }

    #[cfg(test)]
    pub(crate) fn selected_review_ranges(&self, cx: &App) -> Vec<Range<usize>> {
        self.review_selection.get_ranges(cx)
    }

    pub(crate) fn review_highlights(&self, cx: &App) -> Vec<Range<usize>> {
        self.review_hover.get_ranges(cx)
    }

    /// Briefly highlight `range` (or the sentence/paragraph around the cursor
    /// when `None`) to show where a jump landed.
    pub fn flash_arrival(&mut self, range: Option<Range<usize>>, cx: &mut Context<Self>) {
        let Some(range) = self.arrival_range(range, cx) else {
            self.clear_arrival(cx);
            return;
        };
        let color = crate::theme::document::theme(cx).primary;
        let style = HighlightStyle { background_color: Some(color.opacity(OPACITY)), ..Default::default() };
        self.arrival.set(vec![TextDecoration::new(range.clone(), style)], cx);
        self.arrival_active = true;

        self.arrival_task = Some(fade(cx, move |this, opacity, cx| {
            if opacity == 0. {
                this.clear_arrival(cx);
            } else {
                let style = HighlightStyle {
                    background_color: Some(crate::theme::document::theme(cx).primary.opacity(opacity)),
                    ..Default::default()
                };
                this.arrival.set(vec![TextDecoration::new(range.clone(), style)], cx);
            }
        }));
    }

    /// Clear any active arrival highlight immediately (e.g. on text edit).
    pub(super) fn clear_arrival(&mut self, cx: &mut Context<Self>) {
        self.arrival_task = None;
        if std::mem::take(&mut self.arrival_active) {
            self.arrival.set(Vec::new(), cx);
        }
    }

    #[cfg(test)]
    pub(crate) fn has_arrival_highlight(&self) -> bool {
        self.arrival_active
    }

    fn arrival_range(&self, explicit: Option<Range<usize>>, cx: &App) -> Option<Range<usize>> {
        if let Some(range) = explicit
            && !range.is_empty()
            && self.text.get(range.clone()).is_some()
        {
            return Some(range);
        }
        if self.text.is_empty() {
            return None;
        }
        let cursor = self.state.read(cx).selected_range().start.min(self.text.len());
        let text = motion::Text::new(&self.text, &[]);
        motion::around_cursor(&text, cursor, Object::Sentence)
            .or_else(|| motion::around_cursor(&text, cursor, Object::Paragraph))
            .filter(|r| !r.is_empty() && self.text.get(r.clone()).is_some())
            .or_else(|| {
                let at = self.text.floor_char_boundary(cursor);
                let start = self.text.get(..at).and_then(|s| s.rfind('\n')).map_or(0, |i| i + 1);
                let end = self.text.get(at..).and_then(|s| s.find('\n')).map_or(self.text.len(), |i| at + i);
                (start < end).then_some(start..end)
            })
    }
}
