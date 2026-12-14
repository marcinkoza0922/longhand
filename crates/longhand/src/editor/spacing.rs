//! Vertical space in live preview and rendered (`docs/design.md` §5, "Gutter,
//! overview ruler and spacing").
//!
//! The editor's rows are all one height: a spacer is a whole number of blank
//! rows, which the cursor never stands on, and a blank line is a row like
//! any other. So spacers can *add* space but can't make a blank line
//! shorter. What they do here: a scene break always has a blank row's worth
//! of space above and below it, even when the Markdown has no blank line
//! there (`para\n***\npara`). Blank lines between paragraphs stay ordinary
//! rows, so the cursor can still stop on them and type there. Source shows
//! no spacers. See `docs/spikes/prose-editor.md`, "Milestone 4".

use std::cell::RefCell;
use std::ops::Range;

use gpui_kit::component::input::{Spacer, SpacerProvider};
use gpui_kit::*;
use longhand_core::markdown::{ConcealKind, Concealed};

/// The spacers of one editor, recomputed from its text and view.
#[derive(Default)]
pub(super) struct Spacing {
    spacers: RefCell<Vec<Spacer>>,
}

impl Spacing {
    /// Replace the spacers. Returns whether they changed.
    pub(super) fn set(&self, spacers: Vec<Spacer>) -> bool {
        let mut current = self.spacers.borrow_mut();
        if *current == spacers {
            return false;
        }
        *current = spacers;
        true
    }

    #[cfg(test)]
    pub(super) fn get(&self) -> Vec<Spacer> {
        self.spacers.borrow().clone()
    }
}

impl SpacerProvider for Spacing {
    fn spacers(&self, lines: Range<usize>, _: &App) -> Vec<Spacer> {
        self.spacers.borrow().iter().filter(|s| lines.contains(&s.line())).cloned().collect()
    }
}

/// The spacers live preview and rendered show for `text`: a blank row above
/// and below each scene break that has no blank line there already.
pub(super) fn spacers(text: &str, concealed: &[Concealed]) -> Vec<Spacer> {
    let lines: Vec<&str> = text.split('\n').collect();
    let blank = |line: Option<&&str>| line.is_none_or(|l| l.trim().is_empty());
    let mut spacers = Vec::new();
    for c in concealed.iter().filter(|c| c.kind == ConcealKind::SceneBreak) {
        let line = text[..c.range.start].matches('\n').count();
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

    use super::spacers;

    fn rows(text: &str) -> Vec<(usize, bool)> {
        spacers(text, &concealed(text)).iter().map(|s| (s.line(), s.is_above())).collect()
    }

    #[test]
    fn a_scene_break_gets_space_where_it_has_no_blank_line() {
        assert_eq!(rows("One.\n\n***\n\nTwo.\n"), vec![]);
        assert_eq!(rows("One.\n***\nTwo.\n"), vec![(1, true), (1, false)]);
        assert_eq!(rows("One.\n\n***\nTwo.\n"), vec![(2, false)]);
        assert_eq!(rows("***\n\nTwo.\n"), vec![], "nothing above the first line");
    }
}
