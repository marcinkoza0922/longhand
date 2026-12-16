//! Vertical space in the prose editor
//! (`docs/design/editor/README.md#gutter-overview-ruler-and-spacing`).
//!
//! The spacer provider handles three kinds of space:
//!
//! - **Scene title.** In all three views, whole rows above the first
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
//! Source skips the last two. See `docs/spikes/prose-editor/milestone-4.md` and
//! `docs/spikes/prose-editor/milestone-7.md`.

use std::cell::RefCell;
use std::ops::Range;

use gpui_base::input::LineHeight;
use gpui_kit::component::input::{Spacer, SpacerProvider};
use gpui_kit::*;
use longhand_core::markdown::{ConcealKind, Concealed};

/// The spacers and line heights of one editor, recomputed from its text and view.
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

/// The lines of `text` that hold a scene break.
fn scene_break_lines(text: &str, concealed: &[Concealed]) -> Vec<usize> {
    concealed
        .iter()
        .filter(|c| c.kind == ConcealKind::SceneBreak)
        .map(|c| text.get(..text.floor_char_boundary(c.range.start)).unwrap_or_default().matches('\n').count())
        .collect()
}

/// The blank lines live preview and rendered draw `spacing` rows tall: each
/// run of blank lines with a paragraph (any line of text but a scene break)
/// on both sides. Blank lines beside a scene break are its space and stay
/// whole rows, as do those at the start and end of the text. None when
/// `spacing` is one row.
pub(super) fn paragraph_heights(text: &str, concealed: &[Concealed], spacing: f32) -> Vec<LineHeight> {
    #[expect(clippy::float_cmp, reason = "1.0 is the setting's exact default, not a computed value")]
    if spacing == 1. {
        return Vec::new();
    }
    let breaks = scene_break_lines(text, concealed);
    let lines: Vec<&str> = text.split('\n').collect();
    let blank = |line: usize| lines.get(line).is_none_or(|l| l.trim().is_empty());
    let paragraph = |line: usize| !blank(line) && !breaks.contains(&line);
    let mut heights = Vec::new();
    let mut line = 0;
    while line < lines.len() {
        if !blank(line) {
            line += 1;
            continue;
        }
        let start = line;
        while line < lines.len() && blank(line) {
            line += 1;
        }
        if start > 0 && paragraph(start - 1) && line < lines.len() && paragraph(line) {
            heights.extend((start..line).map(|l| LineHeight::new(l, spacing)));
        }
    }
    heights
}

/// The spacers live preview and rendered show for `text`: a blank row above
/// and below each scene break that has no blank line there already.
pub(super) fn spacers(text: &str, concealed: &[Concealed]) -> Vec<Spacer> {
    let lines: Vec<&str> = text.split('\n').collect();
    let blank = |line: Option<&&str>| line.is_none_or(|l| l.trim().is_empty());
    let mut spacers = Vec::new();
    for line in scene_break_lines(text, concealed) {
        if !blank(line.checked_sub(1).and_then(|l| lines.get(l))) {
            spacers.push(Spacer::above(line, 1));
        }
        if !blank(lines.get(line + 1)) {
            spacers.push(Spacer::below(line, 1));
        }
    }
    spacers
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
    }

    #[test]
    fn a_scene_break_gets_space_where_it_has_no_blank_line() {
        assert_eq!(rows("One.\n\n***\n\nTwo.\n"), vec![]);
        assert_eq!(rows("One.\n***\nTwo.\n"), vec![(1, true), (1, false)]);
        assert_eq!(rows("One.\n\n***\nTwo.\n"), vec![(2, false)]);
        assert_eq!(rows("***\n\nTwo.\n"), vec![], "nothing above the first line");
    }
}
