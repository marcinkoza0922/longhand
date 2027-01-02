//! Navigation in combined Draft uses list coordinates and the visible
//! portions of inline editors. Jumping to a document keeps Draft open.

use super::{ReadingView, Row};
use crate::navigation::{Screen, Scroll, line_height, offset, pixels};
use gpui_kit::*;
use longhand_core::Slug;
use std::{cell::RefCell, collections::BTreeMap, ops::Range, rc::Rc};

/// Only the list items laid out in the current frame. A plain paragraph
/// has uniform lines, while styled paragraphs wrap individual word boxes.
#[derive(Clone, Default)]
pub(super) struct TextRows(Rc<RefCell<BTreeMap<usize, Vec<Range<f64>>>>>);

impl TextRows {
    pub(super) fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    pub(super) fn paragraph(&self, row: usize, bounds: Bounds<Pixels>, line: Pixels) {
        let height = pixels(line);
        if height <= 0. {
            return;
        }
        let mut y = pixels(bounds.top());
        let mut lines = Vec::new();
        while y + height <= pixels(bounds.bottom()) + 0.5 {
            lines.push(y..y + height);
            y += height;
        }
        self.0.borrow_mut().insert(row, lines);
    }

    pub(super) fn words(&self, row: usize, bounds: Vec<Bounds<Pixels>>) {
        let mut lines: Vec<Range<f64>> = Vec::new();
        for word in bounds {
            let top = pixels(word.top());
            let bottom = pixels(word.bottom());
            if let Some(line) = lines.last_mut() && top < line.end {
                line.start = line.start.min(top);
                line.end = line.end.max(bottom);
            } else {
                lines.push(top..bottom);
            }
        }
        self.0.borrow_mut().insert(row, lines);
    }
}

impl ReadingView {
    pub(crate) fn current_document(&self) -> Option<&Slug> {
        self.current_document.as_ref()
    }

    pub(super) fn track_current_document(view: &WeakEntity<Self>, cx: &mut App) {
        let Some(view) = view.upgrade() else { return };
        let draft = view.read(cx);
        let next = draft.document_at_reading_position();
        if next != draft.current_document() {
            let next = next.cloned();
            cx.defer(move |cx| view.update(cx, |draft, cx| {
                draft.current_document = next;
                cx.notify();
            }));
        }
    }

    /// A point a little below the top leads the binder past scene breaks while
    /// the previous document still has a few lines on screen (docs/spec/planning.md#plan-002).
    fn document_at_reading_position(&self) -> Option<&Slug> {
        let viewport = self.list.viewport_bounds();
        let anchor = viewport.top() + viewport.size.height / 3.;
        let mut document = None;
        for (ix, row) in self.rows.iter().enumerate().skip(self.list.logical_scroll_top().item_ix) {
            let Some(bounds) = self.list.bounds_for_item(ix) else { break };
            if bounds.top() >= viewport.bottom() {
                break;
            }
            // A heading introduces the next document. Trailing headings can
            // follow the last visible document without taking its place.
            let upcoming = || self.starts.get(self.starts.partition_point(|(start, _)| *start <= ix)).map(|(_, ix)| *ix);
            document = row.document().or_else(upcoming).or(document);
            if bounds.bottom() > anchor && document.is_some() {
                break;
            }
        }
        self.documents.get(document?).map(|document| &document.id)
    }

    pub(crate) fn screen(&self, cx: &App) -> Screen {
        let height = self.list.viewport_bounds().size.height;
        let max = self.list.max_offset_for_scrollbar().y;
        let last = self.rows.len().checked_sub(1).and_then(|ix| self.list.bounds_for_item(ix));
        let pad = if last.is_some() { self.typewriter_pad.unwrap_or_default() } else { px(0.) };
        Screen {
            top: -pixels(self.list.scroll_px_offset_for_scrollbar().y),
            end: pixels((max - pad).max(px(0.))),
            height: pixels(height),
            line: line_height(cx),
        }
    }

    fn adjacent_start(&self, forward: bool) -> Option<(usize, usize)> {
        let top = self.list.logical_scroll_top().item_ix;
        let ix = self.starts.partition_point(|(row, _)| *row <= top).saturating_sub(1);
        let (_, document) = self.starts.get(ix)?;
        let current = self.documents.get(*document)?;
        let next = if forward { ix + 1 } else { ix.checked_sub(1)? };
        let (row, document) = *self.starts.get(next)?;
        let other = self.documents.get(document)?;
        (current.book == other.book).then_some((row, document))
    }

    pub(crate) fn neighbour(&self, forward: bool) -> Option<&Slug> {
        let (_, document) = self.adjacent_start(forward)?;
        self.documents.get(document).map(|other| &other.id)
    }

    pub(crate) fn jump(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some((row, _)) = self.adjacent_start(forward) else { return };
        self.scroll_visit += 1;
        self.clear_active_document(cx);
        self.scroll_to_row(row, cx);
    }

    pub(crate) fn scroll_screen(&mut self, action: Scroll, window: &mut Window, cx: &mut Context<Self>) {
        let screen = self.screen(cx);
        if !screen.available(action) {
            return;
        }
        self.scroll_visit += 1;
        if matches!(action, Scroll::Bottom) {
            // The list may have measured only the first few paragraphs.
            // Anchor at its end so layout measures backwards from the last.
            self.list.scroll_to_end();
            let visit = self.scroll_visit;
            cx.on_next_frame(window, move |view, _, cx| {
                if view.scroll_visit == visit {
                    let screen = view.screen(cx);
                    view.list.scroll_by(offset(screen.end - screen.top));
                    cx.notify();
                }
            });
            cx.notify();
            return;
        }
        let viewport = self.list.viewport_bounds();
        let top = self.list.logical_scroll_top().item_ix;
        let mut rows = Vec::new();
        for (ix, row) in self.rows.iter().enumerate().skip(top) {
            let Some(bounds) = self.list.bounds_for_item(ix) else { break };
            if bounds.top() >= viewport.bottom() {
                break;
            }
            if let Some(lines) = self.text_rows.0.borrow().get(&ix) {
                let start = screen.top - pixels(viewport.top());
                rows.extend(lines.iter().map(|line| line.start + start..line.end + start));
            } else if let Row::Editor { document } = row
                && let Some(editor) = self.documents.get(*document).and_then(|document| document.editor.as_ref())
            {
                let editor = editor.read(cx);
                let start = pixels(bounds.top() - viewport.top()) + screen.top;
                rows.extend(editor.visible_rows(screen.top - start, screen.height, cx)
                    .map(|row| row.start + start..row.end + start));
            }
        }
        let target = if matches!(action, Scroll::Down) {
            screen.destination(action, rows.into_iter().rev())
        } else {
            screen.destination(action, rows.into_iter())
        };
        self.list.scroll_by(offset(target - screen.top));
        cx.notify();
    }
}
