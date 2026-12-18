//! What the binder needs for Notes: which of its folders are expanded, and
//! the line above it.

use std::collections::HashMap;

use gpui_kit::component::h_flex;
use gpui_kit::component::list::ListItem;
use gpui_kit::*;

use super::Workspace;
use crate::binder::{self, BinderRef};

/// Which rows of Notes and Research the writer expanded or collapsed, by id: its folders
/// go to any depth, so that shouldn't be lost whenever the rows are made.
#[derive(Default)]
pub(in crate::workspace) struct ExpandedNotes {
    pub(in crate::workspace) rows: HashMap<SharedString, bool>,
    /// The rows shown are those a filter left.
    pub(in crate::workspace) filtered: bool,
}

impl Workspace {
    /// Remember which rows of Notes and Research are expanded before the binder's rows
    /// are made anew, unless they are a filter's, which are all expanded.
    pub(in crate::workspace) fn keep_expanded_notes(&mut self, filter: &str, cx: &App) {
        let tree = self.binder.read(cx);
        if !self.expanded_notes.filtered {
            for entry in (0..).map_while(|ix| tree.entry(ix)).filter(|entry| entry.is_folder()) {
                let id = &entry.item().id;
                if *id == binder::NOTES.id()
                    || *id == binder::RESEARCH.id()
                    || *id == binder::FACTS.id()
                    || matches!(
                        BinderRef::parse(id),
                        Some(
                            BinderRef::NoteFolder(_)
                                | BinderRef::ResearchFolder(_)
                                | BinderRef::FactType(_)
                                | BinderRef::FactEntity(_)
                                | BinderRef::FactGroup(_)
                        )
                    )
                {
                    self.expanded_notes.rows.insert(id.clone(), entry.is_expanded());
                }
            }
        }
        self.expanded_notes.filtered = !filter.trim().is_empty();
    }
}

/// The line that sets Notes apart from the sections above it, as a row of
/// its own: the tree's rows are all as tall.
pub(in crate::workspace) fn divider(ix: usize, color: Hsla) -> ListItem {
    ListItem::new(ix).disabled(true).py_0p5().child(
        h_flex()
            .debug_selector(|| "binder-notes-divider".into())
            .w_full()
            .h(rems(1.25))
            .child(div().w_full().h(px(1.)).bg(color)),
    )
}
