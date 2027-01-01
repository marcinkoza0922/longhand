//! Vertical space in the prose editor
//! (`docs/design/editor/README.md#gutter-overview-ruler-and-spacing`).
//!
//! The spacer provider handles three kinds of space:
//!
//! - **Document title.** Whole rows above the first
//!   line make room for the heading (`title`). Focus mode leaves them out.
//! - **Paragraph spacing.** A blank line between two paragraphs is drawn
//!   `[prose] paragraph_spacing` rows tall (a [`LineHeight`]; rows of
//!   different heights are a vendored change, `vendor/gpui-base/LONGHAND.md`).
//!   It stays a real row: the cursor stops on it and typing there makes it a
//!   paragraph, a row like any other.
//! - **Scene breaks.** A scene break always has a whole blank row of space
//!   above and below it: the blank lines beside it keep their full height,
//!   and where the Markdown has none (`para\n***\npara`) a spacer adds the
//!   row, which the cursor never stands on.
//!
//! Plain text skips the last two. See `docs/spikes/prose-editor/milestone-4.md` and
//! `docs/spikes/prose-editor/milestone-7.md`.

use std::cell::RefCell;
use std::ops::Range;

use gpui_base::input::LineHeight;
use gpui_kit::component::input::{Spacer, SpacerProvider};
use gpui_kit::*;
use longhand_core::markdown::{ConcealKind, Concealed};
use longhand_core::num::LossyFrom;

/// The spacers and line heights of one editor, recomputed from its text and settings.
#[derive(Default)]
pub(super) struct Spacing {
    spacers: RefCell<Vec<Spacer>>,
    heights: RefCell<Vec<LineHeight>>,
}

impl Spacing {
    /// Replace the spacers and line heights. Returns whether they changed.
    pub(super) fn set(&self, spacers: Vec<Spacer>, heights: Vec<LineHeight>) -> bool {
        let (mut current, mut current_heights) = (self.spacers.borrow_mut(), self.heights.borrow_mut());
        if *current == spacers && *current_heights == heights {
            return false;
        }
        *current = spacers;
        *current_heights = heights;
        true
    }

    #[cfg(test)]
    pub(super) fn get(&self) -> Vec<Spacer> {
        self.spacers.borrow().clone()
    }

    #[cfg(test)]
    pub(super) fn heights(&self) -> Vec<LineHeight> {
        self.heights.borrow().clone()
    }
}

impl SpacerProvider for Spacing {
    fn spacers(&self, lines: Range<usize>, _: &App) -> Vec<Spacer> {
        self.spacers.borrow().iter().filter(|s| lines.contains(&s.line())).cloned().collect()
    }

    fn line_heights(&self, lines: Range<usize>, _: &App) -> Vec<LineHeight> {
        self.heights.borrow().iter().filter(|h| lines.contains(&h.line())).copied().collect()
    }
}

/// The lines of `text` that hold a scene break, in a single forward scan.
fn scene_break_lines(text: &str, concealed: &[Concealed]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut line = 0usize;
    let mut pos = 0usize;
    for c in concealed {
        if c.kind != ConcealKind::SceneBreak {
            continue;
        }
        let target = text.floor_char_boundary(c.range.start);
        if target > pos {
            if let Some(chunk) = text.get(pos..target) {
                line += chunk.as_bytes().iter().filter(|&&b| b == b'\n').count();
            }
            pos = target;
        }
        out.push(line);
    }
    out
}

/// Apply `LineHeight` entries for concealed block image cards (figures, plates, spreads).
/// Multi-line `::: spread` blocks distribute `total_rows` evenly across their lines.
pub(super) fn apply_block_images(heights: &mut Vec<LineHeight>, blocks: &[(usize, usize, f32)]) {
    if blocks.is_empty() {
        return;
    }
    for &(start, end, total_rows) in blocks {
        let count = end.saturating_sub(start).max(1);
        heights.retain(|h| !(start..end).contains(&h.line()));
        let per_line = (total_rows / f32::lossy_from(count)).max(0.25);
        for line in start..end {
            heights.push(LineHeight::new(line, per_line));
        }
    }
    heights.sort_by_key(|h| h.line());
}

/// Whether each line contains only whitespace and concealed formatting markers.
fn blank_lines(text: &str, concealed: &[Concealed]) -> Vec<bool> {
    let mut out = Vec::new();
    let mut idx = 0usize;
    let mut offset = 0usize;
    for line in text.split('\n') {
        let end = offset + line.len();
        while concealed.get(idx).is_some_and(|c| c.range.end <= offset) {
            idx += 1;
        }
        let mut at = offset;
        let mut is_blank = true;
        let mut j = idx;
        while let Some(c) = concealed.get(j) {
            if c.range.start >= end {
                break;
            }
            if c.kind != ConcealKind::Marker {
                is_blank = false;
                break;
            }
            let before_end = c.range.start.max(at).min(end);
            if text.get(at..before_end).is_some_and(|s| !s.trim().is_empty()) {
                is_blank = false;
                break;
            }
            at = c.range.end.min(end);
            j += 1;
        }
        if is_blank && text.get(at..end).is_some_and(|s| !s.trim().is_empty()) {
            is_blank = false;
        }
        out.push(is_blank);
        offset = end + 1;
    }
    out
}

/// Compute scene-break spacers and blank-line paragraph heights in one pass.
pub(super) fn compute(text: &str, concealed: &[Concealed], spacing: f32) -> (Vec<Spacer>, Vec<LineHeight>) {
    let breaks = scene_break_lines(text, concealed);
    #[expect(clippy::float_cmp, reason = "1.0 is the setting's exact default, not a computed value")]
    if breaks.is_empty() && spacing == 1. {
        return (Vec::new(), Vec::new());
    }
    let blanks = blank_lines(text, concealed);
    let blank = |line: usize| blanks.get(line).copied().unwrap_or(true);

    let mut spacers = Vec::new();
    for &line in &breaks {
        if !line.checked_sub(1).is_some_and(blank) && line > 0 {
            spacers.push(Spacer::above(line, 1));
        }
        if !blank(line + 1) {
            spacers.push(Spacer::below(line, 1));
        }
    }

    #[expect(clippy::float_cmp, reason = "1.0 is the setting's exact default, not a computed value")]
    if spacing == 1. {
        return (spacers, Vec::new());
    }

    let paragraph = |line: usize| !blank(line) && breaks.binary_search(&line).is_err();
    let mut heights = Vec::new();
    let mut line = 0;
    while line < blanks.len() {
        if !blank(line) {
            line += 1;
            continue;
        }
        let start = line;
        while line < blanks.len() && blank(line) {
            line += 1;
        }
        if start > 0 && paragraph(start - 1) && line < blanks.len() && paragraph(line) {
            heights.extend((start..line).map(|l| LineHeight::new(l, spacing)));
        }
    }
    (spacers, heights)
}

#[cfg(test)]
pub(super) fn paragraph_heights(text: &str, concealed: &[Concealed], spacing: f32) -> Vec<LineHeight> {
    compute(text, concealed, spacing).1
}

#[cfg(test)]
pub(super) fn spacers(text: &str, concealed: &[Concealed]) -> Vec<Spacer> {
    compute(text, concealed, 1.).0
}

#[cfg(test)]
mod tests {
    use longhand_core::markdown::concealed;

    use super::{paragraph_heights, spacers};

    fn rows(text: &str) -> Vec<(usize, bool)> {
        spacers(text, &concealed(text)).iter().map(|s| (s.line(), s.is_above())).collect()
    }

    fn short(text: &str) -> Vec<usize> {
        paragraph_heights(text, &concealed(text), 0.5).iter().map(|h| h.line()).collect()
    }

    #[test]
    fn blank_lines_between_paragraphs_are_short() {
        assert_eq!(short("One.\n\nTwo.\n\nThree.\n"), vec![1, 3]);
        assert_eq!(short("# Title\n\nOne.\n"), vec![1], "a heading is a paragraph too");
        assert_eq!(short("One.\n\n\nTwo.\n"), vec![1, 2], "each line of a run");
        assert_eq!(short("\nOne.\n\n"), Vec::<usize>::new(), "not at the start or the end");
        assert_eq!(short("One.\n\n***\n\nTwo.\n"), Vec::<usize>::new(), "the space of a scene break stays whole");
        assert!(short("One.\nTwo.\n").is_empty());
        assert!(paragraph_heights("One.\n\nTwo.", &[], 1.).is_empty(), "nothing to do at one row");
        assert_eq!(paragraph_heights("One.\n\nTwo.", &[], 0.3)[0].height(), 0.3);
        assert_eq!(
            short("One.\n[]{.run font=Carlito}\nTwo.\n"),
            vec![1],
            "an empty formatting span on a blank line keeps paragraph spacing"
        );
    }

    #[test]
    fn a_scene_break_gets_space_where_it_has_no_blank_line() {
        assert_eq!(rows("One.\n\n***\n\nTwo.\n"), vec![]);
        assert_eq!(rows("One.\n***\nTwo.\n"), vec![(1, true), (1, false)]);
        assert_eq!(rows("One.\n\n***\nTwo.\n"), vec![(2, false)]);
        assert_eq!(rows("***\n\nTwo.\n"), vec![], "nothing above the first line");
    }
}
