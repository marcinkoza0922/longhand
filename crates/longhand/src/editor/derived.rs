//! The editor's derived state: what follows from each edit to the text
//! (anchored marks moved, the selection, decorations, paragraph spacing,
//! the inline tokens of hidden markers), and the edit arithmetic it needs.

use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InlineToken, InputContent, InputEditsEvent, Spacer, TextDecoration};
use gpui_kit::*;
use longhand_core::markdown::{self, ConcealKind};
use longhand_core::num::LossyFrom;
use longhand_core::text::word_count;

use super::{SceneEditor, SceneEditorEvent, ProseKind, spacing};
use super::style::{
    TOKEN_BLOCK_IMAGE, TOKEN_BREAK, TOKEN_FOOTNOTE, TOKEN_INLINE_IMAGE, TOKEN_MARKER, TOKEN_QUOTE,
    paragraph_spacing, style_for,
};

impl SceneEditor {
    /// Exact edits, before the `Change` they belong to: move whatever is
    /// anchored to the text. `self.text` is still the text before them.
    ///
    /// Each edit is narrowed to what really changed first: an IME commit
    /// arrives as one whole-text replacement, which would orphan everything.
    pub(super) fn text_edited(&mut self, event: &InputEditsEvent, cx: &mut Context<Self>) {
        self.typewriter.manual_position = None;
        let edits = event.edits();
        let base = self.edit_base.take().filter(|base| edits.first().is_some_and(|(edit, after)| fits(base, edit, after)));
        let mut before = base.unwrap_or_else(|| self.text.clone());
        let formatting = std::mem::take(&mut self.formatting);
        self.begin_revision_edits(event.is_replay(), cx);
        for (ix, (edit, after)) in edits.iter().enumerate() {
            let (range, new_len) = narrow_edit(&before, edit, after);
            if !formatting && self.has_pending_style() {
                let inserted = after.slice(range.start..range.start + new_len).to_string();
                self.pending_style_edited(&range, new_len, &inserted, event.is_replay());
            }
            self.follow_edit(range.clone(), new_len);
            self.findings.edited(&range, new_len);
            self.diagnostics.edited(range, new_len);
            if !self.annotations().ignored().is_empty() {
                self.annotations.annotations.check_ignored(&longhand_core::review::TextSlot::Notes, &after.to_string());
            }
            if ix + 1 < edits.len() {
                before = after.to_string().into();
            }
        }
        self.end_revision_edits(event.is_replay());
        self.finish_cut(cx);
    }

    pub(super) fn text_changed(&mut self, cx: &mut Context<Self>) {
        self.text_changed_inner(true, cx);
    }

    pub(super) fn text_changed_inner(&mut self, read_state: bool, cx: &mut Context<Self>) {
        self.clear_arrival(cx);
        let previous = read_state.then(|| {
            let text = self.text(cx).into();
            std::mem::replace(&mut self.text, text)
        });
        self.annotations.annotations.check_ignored(&longhand_core::review::TextSlot::Notes, &self.text);
        self.resolved_runs.take();
        self.toolbar_state = None;
        cx.notify();
        let input = self.refresh_prose(previous);
        self.scan_web(input, cx);
        self.refresh_images(cx);
        let overrides = self.link_overrides();
        if let Some(links) = &mut self.links {
            links.refresh(&self.text, &overrides);
        }
        self.sync_annotation_marks(cx);
        self.sync_finding_marks(cx);
        self.hide_card(cx);
        self.restyle(cx);
        self.update_selection(cx);
        self.sync_tokens(cx);
        self.sync_spacing(cx);
        self.sync_dim(cx);
        if read_state {
            self.diagnostics_text_changed(cx);
        }
        cx.emit(SceneEditorEvent::Changed);
    }

    fn refresh_prose(&mut self, previous: Option<SharedString>) -> Option<markdown::web::Input> {
        // Reuse the preceding page's derived data on an exact reversal.
        if let (Some(web), Some(text)) = (&mut self.web, previous) {
            let old = web.previous_prose.replace(Prose {
                text,
                words: self.words,
                spans: std::mem::take(&mut self.spans),
                concealed: std::mem::take(&mut self.concealed),
            });
            if let Some(old) = old.filter(|old| old.text == self.text) {
                self.words = old.words;
                self.spans = old.spans;
                self.concealed = old.concealed;
                return None;
            }
        }
        self.words = word_count(&self.text);
        let input = if self.web.is_some() && !self.repairing_page {
            let (spans, input) = markdown::spans_with_web(&self.text, self.web_format());
            self.spans = spans;
            Some(input)
        } else {
            self.spans = markdown::spans(&self.text);
            None
        };
        self.concealed = markdown::concealed_from_spans(&self.text, &self.spans);
        input
    }

    /// Called whenever the state notifies: cursor moves, selection, focus.
    pub(super) fn state_notified(&mut self, cx: &mut Context<Self>) {
        let prev_empty = self.selection.is_empty();
        if self.update_web_window(cx) {
            self.restyle(cx);
        }
        let prev_words = self.selection_words;
        if self.update_selection(cx) {
            self.hide_card(cx);
            self.modal_selection_changed(cx);
            self.sync_dim(cx);
            self.autocorrect_selection_changed();
            self.typewriter_selection_changed(cx);
            if self.selection_words != prev_words || self.selection.is_empty() != prev_empty {
                cx.emit(SceneEditorEvent::SelectionChanged);
            }
        }
        if self.inline && (self.inline_height(cx) - self.inline_height).abs() > 0.5 {
            cx.notify();
        }
    }

    /// Re-read the selection. Returns whether it changed.
    pub(super) fn update_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let selection = self.state.read(cx).selected_range();
        if selection == self.selection {
            return false;
        }
        let old = self.selection.clone();
        self.selection_words = self.text.get(selection.clone()).map(word_count).unwrap_or(0);
        self.selection = selection;
        // Only a waiting style needs to distinguish a caret move from an edit.
        // Comparing the whole rope on every move scales with the page size.
        if self.has_pending_style() {
            let text_unchanged = *self.state.read(cx).text() == self.text.as_ref();
            self.pending_style_selection_changed(text_unchanged);
            self.toolbar_state = None;
        } else if !self.resolved_runs.get().is_some_and(|runs| {
            matches!(runs.as_slice(), [run] if run.range == (0..self.text.len()))
        }) {
            // A single run covering the page has the same formatting at
            // every selection. Edits and style changes invalidate it separately.
            self.toolbar_state = None;
        } else if self.web.as_ref().is_some_and(|web| {
            old.is_empty() && self.selection.is_empty()
                && web.allows_actions(old.start) == web.allows_actions(self.selection.start)
        }) {
            // The input repaints its own caret. On a uniformly formatted
            // page, a caret move within the same command state doesn't
            // change the toolbar or menus.
            return true;
        }
        cx.notify();
        true
    }


    pub(super) fn restyle(&mut self, cx: &mut Context<Self>) {
        let decorations = self.composed_decorations(cx);
        let frames = self.annotations.range_decorations(cx.theme(), self.visibility);
        self.decorations.set(decorations, cx);
        self.frames.set(frames, cx);
    }

    /// The box-frame range decorations applied by `restyle`.
    #[cfg(test)]
    pub(crate) fn frame_decorations(&self, cx: &App) -> Vec<component::input::RangeDecoration> {
        self.annotations.range_decorations(cx.theme(), self.visibility)
    }

    /// The text decorations of every layer, as `restyle` applies them.
    #[cfg(test)]
    pub(crate) fn decorations(&self, cx: &App) -> Vec<TextDecoration> {
        self.composed_decorations(cx)
    }

    fn composed_decorations(&self, cx: &App) -> Vec<TextDecoration> {
        let theme = cx.theme();
        let mut decorations: Vec<_> = self
            .spans
            .iter()
            .filter_map(|span| style_for(span.kind, theme).map(|style| TextDecoration::new(span.range.clone(), style)))
            .collect();
        decorations.extend(self.draft_decorations(cx));
        if self.visibility.links() {
            self.decorate_web(&mut decorations, cx);
            if let Some(links) = &self.links {
                decorations.extend(links.decorations(theme));
            }
        }
        decorations.extend(self.annotations.decorations(theme, self.visibility));
        decorations.extend(self.finding_decorations(cx));
        decorations.extend(self.revision_decorations(cx));
        if self.show_diagnostics() {
            decorations.extend(self.diagnostics.decorations(theme));
        }
        decorations
    }

    /// Room for the heading and the editor's paragraph and scene-break spacing.
    pub(super) fn sync_spacing(&mut self, cx: &mut Context<Self>) {
        self.paragraph_spacing = paragraph_spacing(cx);
        let (mut spacers, mut heights) = match self.kind {
            ProseKind::PlainText => (Vec::new(), Vec::new()),
            ProseKind::Formatted => spacing::compute(&self.text, &self.concealed, self.paragraph_spacing),
        };
        if self.kind == ProseKind::Formatted && !self.images.spans.is_empty() {
            let (size, line_height) = super::style::prose_size(cx);
            let row_px = f32::from(size) * line_height;
            let blocks = self.images.block_heights(560., row_px);
            spacing::apply_block_images(&mut heights, &blocks);
        }
        self.typography(&mut heights, cx);
        self.title_rows = self.title_rows(cx);
        if self.title_rows > 0 {
            spacers.insert(0, Spacer::above(0, self.title_rows));
        }
        if self.spacing.set(spacers, heights) {
            self.state.update(cx, |state, cx| state.refresh_spacers(cx));
        }
    }

    /// Replace formatting markers with inline tokens.
    pub(super) fn sync_tokens(&mut self, cx: &mut Context<Self>) {
        let selection = &self.selection;
        let cuts = |r: &Range<usize>, at: usize| r.start < at && at < r.end;
        {
            let state = self.state.read(cx);
            if *state.text() != self.text.as_ref() {
                return; // A change event is on its way and will call us again.
            }
            if (self.kind == ProseKind::PlainText || (self.concealed.is_empty() && self.images.spans.is_empty()))
                && state.tokens().is_empty()
            {
                self.hidden.clear();
                return;
            }
            // Fast path: when typing ordinary prose, `gpui-base` already shifts
            // existing token ranges with the edit. If every concealed token still
            // matches `state.token_spans()`, skip rebuilding `InputContent` and
            // calling `set_tokens` (which re-verifies the entire Rope).
            if self.kind == ProseKind::Formatted && self.images.spans.is_empty() {
                let existing = state.tokens();
                let mut matched = 0usize;
                let mut all_match = true;
                for concealed in &self.concealed {
                    let r = &concealed.range;
                    if cuts(r, selection.start) || cuts(r, selection.end) {
                        continue;
                    }
                    let Some(raw) = self.text.get(r.clone()) else { continue };
                    let (id, label) = match &concealed.kind {
                        ConcealKind::Marker => (TOKEN_MARKER, raw),
                        ConcealKind::Quote => (TOKEN_QUOTE, "Quote"),
                        ConcealKind::SceneBreak => (TOKEN_BREAK, "Scene break"),
                        ConcealKind::FootnoteRef(label) => (TOKEN_FOOTNOTE, label.as_str()),
                    };
                    let Some(span) = existing.get(matched) else {
                        all_match = false;
                        break;
                    };
                    let tok = span.token();
                    if span.range() != *r
                        || tok.id().as_ref() != id
                        || tok.text().as_ref() != raw
                        || tok.label().as_ref() != label
                    {
                        all_match = false;
                        break;
                    }
                    matched += 1;
                }
                if all_match && matched == existing.len() {
                    self.hidden.clear();
                    self.hidden.extend(existing.iter().map(|s| s.range()));
                    return;
                }
            }
        }
        self.hidden.clear();
        let mut content = InputContent::new(self.text.clone());
        if self.kind == ProseKind::Formatted && (!self.concealed.is_empty() || !self.images.spans.is_empty()) {
            let mut entries: Vec<(Range<usize>, &str, String)> = Vec::new();
            for concealed in &self.concealed {
                let r = &concealed.range;
                if cuts(r, selection.start) || cuts(r, selection.end) {
                    continue;
                }
                let (id, label) = match &concealed.kind {
                    ConcealKind::Marker => (TOKEN_MARKER, String::new()),
                    ConcealKind::Quote => (TOKEN_QUOTE, "Quote".to_owned()),
                    ConcealKind::SceneBreak => (TOKEN_BREAK, "Scene break".to_owned()),
                    ConcealKind::FootnoteRef(label) => (TOKEN_FOOTNOTE, label.clone()),
                };
                entries.push((r.clone(), id, label));
            }
            for span in &self.images.spans {
                if !span.kind.is_block() {
                    if cuts(&span.range, selection.start) || cuts(&span.range, selection.end) {
                        continue;
                    }
                    let label = span.kind.primary_path().unwrap_or("image").to_owned();
                    entries.push((span.range.clone(), TOKEN_INLINE_IMAGE, label));
                }
            }
            for range in self.images.concealed_block_ranges(&self.text) {
                if cuts(&range, selection.start) || cuts(&range, selection.end) {
                    continue;
                }
                entries.push((range, TOKEN_BLOCK_IMAGE, "Image".to_owned()));
            }
            entries.sort_by_key(|(r, _, _)| (r.start, std::cmp::Reverse(r.end)));
            content.reserve_tokens(entries.len());
            let mut last_end = 0usize;
            for (r, id, label) in entries {
                if r.start < last_end || r.start >= r.end {
                    continue;
                }
                let Some(raw) = self.text.get(r.clone()) else { continue };
                let token = if label.is_empty() {
                    InlineToken::new(id, raw)
                } else {
                    InlineToken::new(id, raw).with_label(label)
                };
                if content.try_push_token(r.clone(), token).is_err() {
                    continue;
                }
                last_end = r.end;
                self.hidden.push(r);
            }
        }
        self.state.update(cx, |state, cx| {
            // Fails only if a token would split the selection or during IME
            // composition; the markers then stay visible until the next change.
            state.set_tokens(content, cx).ok();
        });
    }
}

pub(super) struct Prose {
    text: SharedString,
    words: usize,
    spans: Vec<markdown::Span>,
    concealed: Vec<markdown::Concealed>,
}

/// Whether `before` can be the text `edit` applied to: the lengths agree.
fn fits(before: &str, edit: &component::input::InputEdit, after: &component::input::Rope) -> bool {
    before.len() + (edit.new_end_byte - edit.start_byte) == after.len() + (edit.old_end_byte - edit.start_byte)
}

/// An input edit as the range it replaced (bytes, before) and the length of
/// its new text, without the text it left as it was: the common prefix and
/// suffix of the old and new text. `before` is the text the edit applies
/// to; if it doesn't fit the edit (the editor already took the new text),
/// the edit is kept whole.
fn narrow_edit(
    before: &str,
    edit: &component::input::InputEdit,
    after: &component::input::Rope,
) -> (Range<usize>, usize) {
    let range = edit.start_byte..edit.old_end_byte;
    let new_len = edit.new_end_byte - edit.start_byte;
    let fits = before.len() + new_len == after.len() + range.len();
    let (Some(old), true) = (before.get(range.clone()), fits) else { return (range, new_len) };
    if old.is_empty() || new_len == 0 {
        return (range, new_len);
    }
    let new = after.slice(edit.start_byte..edit.new_end_byte).to_string();
    let prefix: usize =
        old.chars().zip(new.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    // `prefix` is a sum of whole chars both texts share: a boundary in each.
    let suffix: usize = old
        .get(prefix..)
        .unwrap_or_default()
        .chars()
        .rev()
        .zip(new.get(prefix..).unwrap_or_default().chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (range.start + prefix..range.end - suffix, new_len - prefix - suffix)
}

/// Line and UTF-16 column of a byte offset, as the editor's cursor API takes them.
pub(super) fn longhand_core_position(text: &str, offset: usize) -> component::input::Position {
    let before = text.get(..text.floor_char_boundary(offset)).unwrap_or(text);
    let line = before.matches('\n').count();
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let character = before.get(line_start..).unwrap_or_default().encode_utf16().count();
    component::input::Position::new(u32::lossy_from(line), u32::lossy_from(character))
}
