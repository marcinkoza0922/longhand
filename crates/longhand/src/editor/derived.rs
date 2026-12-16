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

use super::{SceneEditor, SceneEditorEvent, ViewMode, spacing};
use super::style::{TOKEN_BREAK, TOKEN_FOOTNOTE, TOKEN_MARKER, TOKEN_QUOTE, paragraph_spacing, style_for};

impl SceneEditor {
    /// Exact edits, before the `Change` they belong to: move whatever is
    /// anchored to the text. `self.text` is still the text before them.
    ///
    /// Each edit is narrowed to what really changed first: an IME commit
    /// arrives as one whole-text replacement, which would orphan everything.
    /// With a revision pass active, the writer's edits are marked (not undo
    /// and redo: `revision`).
    pub(super) fn text_edited(&mut self, event: &InputEditsEvent, cx: &mut Context<Self>) {
        let edits = event.edits();
        let base = self.edit_base.take().filter(|base| edits.first().is_some_and(|(edit, after)| fits(base, edit, after)));
        let mut before = base.unwrap_or_else(|| self.text.clone());
        // Marker-only edits move anchors but add no new prose to a revision pass.
        let formatting = std::mem::take(&mut self.formatting);
        let pass = self.begin_revision_edits(event.is_replay(), cx).filter(|_| !formatting);
        for (ix, (edit, after)) in edits.iter().enumerate() {
            let (range, new_len) = narrow_edit(&before, edit, after);
            match &pass {
                Some(pass) => {
                    let new_text = after.slice(range.start..range.start + new_len).to_string();
                    self.mark_revision_edit(&before, range.clone(), &new_text, pass);
                }
                None => self.follow_edit(range.clone(), new_len),
            }
            self.findings.edited(&range, new_len);
            self.diagnostics.edited(range, new_len);
            if ix + 1 < edits.len() {
                before = after.to_string();
            }
        }
        self.end_revision_edits(event.is_replay());
        self.finish_cut(cx);
    }

    pub(super) fn text_changed(&mut self, cx: &mut Context<Self>) {
        self.text = self.text(cx);
        self.words = word_count(&self.text);
        self.concealed = markdown::concealed(&self.text);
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
        self.diagnostics_text_changed(cx);
        cx.emit(SceneEditorEvent::Changed);
    }

    /// Called whenever the state notifies: cursor moves, selection, focus.
    pub(super) fn state_notified(&mut self, cx: &mut Context<Self>) {
        if self.update_selection(cx) {
            self.hide_card(cx);
            self.modal_selection_changed(cx);
            if self.view == ViewMode::Preview && Some(self.reveal_range()) != self.revealed {
                self.sync_tokens(cx);
            }
            self.sync_dim(cx);
            self.autocorrect_selection_changed();
            self.typewriter_selection_changed(cx);
            cx.emit(SceneEditorEvent::SelectionChanged);
        }
    }

    /// Re-read the selection. Returns whether it changed.
    pub(super) fn update_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let selection = self.state.read(cx).selected_range();
        if selection == self.selection {
            return false;
        }
        self.selection_words = self.text.get(selection.clone()).map(word_count).unwrap_or(0);
        self.selection = selection;
        true
    }

    /// The whole lines the selection touches.
    fn reveal_range(&self) -> Range<usize> {
        let text = &self.text;
        let start = self.selection.start.min(text.len());
        let end = self.selection.end.min(text.len()).max(start);
        let line_start = text.get(..start).and_then(|t| t.rfind('\n')).map_or(0, |i| i + 1);
        let line_end = text.get(end..).and_then(|t| t.find('\n')).map_or(text.len(), |i| end + i);
        line_start..line_end
    }

    pub(super) fn restyle(&mut self, cx: &mut Context<Self>) {
        let decorations = self.composed_decorations(cx);
        self.decorations.set(decorations, cx);
    }

    /// The text decorations of every layer, as `restyle` applies them.
    #[cfg(test)]
    pub(crate) fn decorations(&self, cx: &App) -> Vec<TextDecoration> {
        self.composed_decorations(cx)
    }

    fn composed_decorations(&self, cx: &App) -> Vec<TextDecoration> {
        let theme = cx.theme();
        let mut decorations: Vec<_> = markdown::spans(&self.text)
            .into_iter()
            .filter_map(|span| style_for(span.kind, theme).map(|style| TextDecoration::new(span.range, style)))
            .collect();
        decorations.extend(self.draft_decorations(cx));
        if self.visibility.links() && let Some(links) = &self.links {
            decorations.extend(links.decorations(theme));
        }
        decorations.extend(self.annotations.decorations(theme, self.visibility));
        decorations.extend(self.finding_decorations(cx));
        decorations.extend(self.revision_decorations(cx));
        if self.visibility.diagnostics() {
            decorations.extend(self.diagnostics.decorations(theme));
        }
        decorations
    }

    /// Room for the heading and the view's paragraph and scene-break spacing.
    pub(super) fn sync_spacing(&mut self, cx: &mut Context<Self>) {
        self.paragraph_spacing = paragraph_spacing(cx);
        let (mut spacers, mut heights) = match self.view {
            ViewMode::Source => (Vec::new(), Vec::new()),
            ViewMode::Preview | ViewMode::Rendered => (
                spacing::spacers(&self.text, &self.concealed),
                spacing::paragraph_heights(&self.text, &self.concealed, self.paragraph_spacing),
            ),
        };
        self.typography(&mut heights, cx);
        self.title_rows = self.title_rows(cx);
        if self.title_rows > 0 {
            spacers.insert(0, Spacer::above(0, self.title_rows));
        }
        if self.spacing.set(spacers, heights) {
            self.state.update(cx, |state, cx| state.refresh_spacers(cx));
        }
    }

    /// Hide the markers the current view hides.
    pub(super) fn sync_tokens(&mut self, cx: &mut Context<Self>) {
        let revealed = match self.view {
            ViewMode::Source => None,
            ViewMode::Preview => Some(self.reveal_range()),
            ViewMode::Rendered => Some(usize::MAX..usize::MAX),
        };
        self.revealed = revealed.clone().filter(|_| self.view == ViewMode::Preview);
        let state_text = self.state.read(cx).value();
        if state_text.as_ref() != self.text {
            return; // A change event is on its way and will call us again.
        }
        let mut content = InputContent::new(state_text);
        self.hidden.clear();
        if let Some(revealed) = revealed {
            let selection = &self.selection;
            let cuts = |r: &Range<usize>, at: usize| r.start < at && at < r.end;
            for concealed in &self.concealed {
                let r = &concealed.range;
                let on_cursor_line = r.start <= revealed.end && revealed.start <= r.end;
                if on_cursor_line || cuts(r, selection.start) || cuts(r, selection.end) {
                    continue;
                }
                let Some(raw) = self.text.get(r.clone()) else { continue };
                let token = match &concealed.kind {
                    ConcealKind::Marker => InlineToken::new(TOKEN_MARKER, raw),
                    ConcealKind::Quote => InlineToken::new(TOKEN_QUOTE, raw).with_label("Quote"),
                    ConcealKind::SceneBreak => InlineToken::new(TOKEN_BREAK, raw).with_label("Scene break"),
                    ConcealKind::FootnoteRef(label) => InlineToken::new(TOKEN_FOOTNOTE, raw).with_label(label.as_str()),
                };
                content = match content.clone().with_token(r.clone(), token) {
                    Ok(content) => content,
                    Err(_) => continue,
                };
                self.hidden.push(r.clone());
            }
        }
        self.state.update(cx, |state, cx| {
            // Fails only if a token would split the selection or during IME
            // composition; the markers then stay visible until the next change.
            state.set_tokens(content, cx).ok();
        });
    }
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
