//! Binder traversal shared by the direct-child board and expandable outline.

use std::collections::BTreeSet;

use longhand_core::Slug;

use super::super::ItemRef;
use super::{Line, Manuscript};

impl Manuscript {
    /// Walk preorder once. A folded folder hides its entire subtree, even
    /// when some of its descendants are still marked expanded.
    pub fn outline_lines(&self, expanded: &BTreeSet<Slug>) -> Vec<Line> {
        let mut visible = Vec::new();
        let mut max_depth = 0;
        for line in &self.lines {
            match line {
                Line::Section(index) => {
                    let Some(folder) = self.sections.get(*index) else { continue };
                    if folder.depth > max_depth {
                        continue;
                    }
                    max_depth = folder.depth + usize::from(expanded.contains(&folder.id));
                }
                Line::Document(index) => {
                    if !self.scenes.get(*index).is_some_and(|row| row.depth <= max_depth) {
                        continue;
                    }
                }
                Line::Unplaced(_) => break,
                Line::Gap(_) => continue,
            }
            visible.push(line.clone());
        }
        visible
    }

    pub fn line_item(&self, line: &Line) -> Option<ItemRef> {
        match line {
            Line::Section(index) => self.sections.get(*index).map(|row| ItemRef::Section(row.id.clone())),
            Line::Document(index) => self.scenes.get(*index).map(|row| ItemRef::Document(row.id().clone())),
            Line::Gap(_) | Line::Unplaced(_) => None,
        }
    }
}
