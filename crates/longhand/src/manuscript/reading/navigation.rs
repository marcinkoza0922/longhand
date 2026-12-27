//! Navigation of the combined draft, using list coordinates and the visible
//! portions of inline editors. A scene jump stays in the reading view.

use super::{ReadingView, Row};
use crate::navigation::{Screen, Scroll, line_height, offset, pixels};
use gpui_kit::*;
use longhand_core::Slug;

impl ReadingView {
    pub(crate) fn screen(&self, cx: &App) -> Screen {
        let height = self.list.viewport_bounds().size.height;
        let max = self.list.max_offset_for_scrollbar().y;
        let pad = self.typewriter_pad.unwrap_or_default();
        Screen {
            top: -pixels(self.list.scroll_px_offset_for_scrollbar().y),
            end: pixels((max - pad).max(px(0.))),
            height: pixels(height),
            line: line_height(cx),
        }
    }

    pub(crate) fn neighbour(&self, forward: bool) -> Option<&Slug> {
        let top = self.list.logical_scroll_top().item_ix;
        let ix = self.starts.partition_point(|(row, _)| *row <= top).saturating_sub(1);
        let (_, scene) = self.starts.get(ix)?;
        let current = self.scenes.get(*scene)?;
        let next = if forward { ix + 1 } else { ix.checked_sub(1)? };
        let (_, scene) = self.starts.get(next)?;
        let other = self.scenes.get(*scene)?;
        (current.book == other.book).then_some(&other.id)
    }

    pub(crate) fn jump(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(id) = self.neighbour(forward) else { return };
        let Some(ix) = self.scenes.iter().position(|scene| &scene.id == id) else { return };
        let Some((row, _)) = self.starts.get(ix).copied() else { return };
        self.scroll_visit += 1;
        self.clear_active_scene(cx);
        self.scroll_to_row(row, cx);
    }

    pub(crate) fn scroll_screen(&mut self, action: Scroll, cx: &mut Context<Self>) {
        let screen = self.screen(cx);
        if !screen.available(action) {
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
            if let Row::Editor { scene } = row
                && let Some(editor) = self.scenes.get(*scene).and_then(|scene| scene.editor.as_ref())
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
        self.scroll_visit += 1;
        self.list.scroll_by(offset(target - screen.top));
        cx.notify();
    }
}
