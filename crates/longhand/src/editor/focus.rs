//! Focus mode in the prose editor (`docs/design/editor/writing-aids.md`): the
//! workspace hides the panels; the editor hides its toolbar and dims the
//! text outside the cursor's paragraph or sentence (`[focus] dim`).
//!
//! Dimming is its own decoration collection over the editor's: two ranges,
//! before and after the lit text, that fade whatever color the other
//! layers gave the text (syntax, links, marks), so it never fights them.
//! It is reset only when the lit range moves.

use std::ops::Range;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::*;
use longhand_core::motion::{self, Object};
use longhand_core::num::LossyFrom as _;

use super::SceneEditor;
use crate::config::{Config, FocusDim};

/// How much dimmed text fades: its color keeps 30% of its opacity.
const DIM_FADE: f32 = 0.7;

impl SceneEditor {
    pub fn keep_place_on_reflow(&self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, _| state.keep_place_on_reflow());
    }

    /// Enter or leave focus mode.
    pub fn set_focus_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.focus_mode == on {
            return;
        }
        self.keep_place_on_reflow(cx);
        self.focus_mode = on;
        self.sync_dim(cx);
        cx.notify();
    }

    pub fn focus_mode(&self) -> bool {
        self.focus_mode
    }

    /// The text is about to be drawn `ratio` times its size (zoom): scroll so
    /// that what is at the top stays there.
    pub fn scale_scroll(&mut self, ratio: f64, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let y = f32::lossy_from(state.scroll_y_f64() * ratio);
            state.set_scroll_offset(point(px(0.), px(y)), cx);
        });
    }

    /// The text that stays lit: `None` when nothing is dimmed.
    pub(super) fn lit_range(&self, cx: &App) -> Option<Range<usize>> {
        if !self.focus_mode {
            return None;
        }
        let object = match cx.try_global::<Config>().map_or(FocusDim::Paragraph, |c| c.focus.dim) {
            FocusDim::None => return None,
            FocusDim::Paragraph => Object::Paragraph,
            FocusDim::Sentence => Object::Sentence,
        };
        let text = motion::Text::new(&self.text, &[]);
        let (start, end) = (self.selection.start.min(self.text.len()), self.selection.end.min(self.text.len()));
        let first = motion::around_cursor(&text, start, object).unwrap_or(start..start);
        let last = motion::around_cursor(&text, end, object).unwrap_or(end..end);
        Some(first.start.min(start)..last.end.max(end))
    }

    /// Dim what is outside the lit range, if it or the text changed.
    pub(super) fn sync_dim(&mut self, cx: &mut Context<Self>) {
        let lit = self.lit_range(cx);
        let key = lit.clone().map(|lit| (lit, self.text.len()));
        if key == self.lit {
            return;
        }
        let style = HighlightStyle { fade_out: Some(DIM_FADE), ..Default::default() };
        let decorations = match &lit {
            None => Vec::new(),
            Some(lit) => [0..lit.start, lit.end..self.text.len()]
                .into_iter()
                .filter(|r| !r.is_empty())
                .map(|r| TextDecoration::new(r, style))
                .collect(),
        };
        self.dim.set(decorations, cx);
        self.lit = key;
    }
}

#[cfg(test)]
mod tests;
