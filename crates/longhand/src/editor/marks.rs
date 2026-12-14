//! Marks: ranges of the text that the editor flags beside the text, with a
//! gutter icon on the line where each starts and a tick on the overview
//! ruler (`docs/design.md` §5, "Planned: editor-mode features").
//!
//! Marks come in layers, each set whole by its owner (annotations,
//! diagnostics) whenever it changes; the owner keeps them in step with
//! edits. Clicking a gutter icon or a ruler tick puts the cursor at the
//! mark's start.

use std::collections::BTreeMap;
use std::ops::Range;

use gpui_kit::*;

use super::SceneEditor;

/// Who set a group of marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkLayer {
    Annotations,
    Diagnostics,
}

/// What a mark flags; the gutter shows each kind with its own icon and
/// color, never color alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkKind {
    Comment,
    Suggestion,
    /// A comment or suggestion that's resolved, applied or rejected.
    Closed,
    Spelling,
    Grammar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// Byte range in the Markdown source.
    pub range: Range<usize>,
    pub kind: MarkKind,
}

#[derive(Default)]
pub(super) struct Marks {
    pub(super) layers: BTreeMap<MarkLayer, Vec<Mark>>,
}

impl Marks {
    /// Every mark, sorted by start.
    pub(super) fn all(&self) -> Vec<&Mark> {
        let mut all: Vec<&Mark> = self.layers.values().flatten().collect();
        all.sort_by_key(|m| (m.range.start, m.range.end));
        all
    }
}

impl SceneEditor {
    /// Replace one layer of marks.
    pub fn set_marks(&mut self, layer: MarkLayer, marks: Vec<Mark>, cx: &mut Context<Self>) {
        if self.marks.layers.get(&layer) == Some(&marks) {
            return;
        }
        self.marks.layers.insert(layer, marks);
        cx.notify();
    }

    #[cfg(test)]
    pub fn marks(&self) -> Vec<Mark> {
        self.marks.all().into_iter().cloned().collect()
    }
}
