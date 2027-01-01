//! Per-pane, per-folder expansion, visible rows and selection in the Outline.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::Slug;

use super::{ItemRef, Line, Manuscript, OutlineView};

/// A scoped view can be recreated on switching layouts. Its expansion belongs
/// to the pane for the session and is independent of the persisted columns.
#[derive(Clone, Default)]
pub(crate) struct Expansion(Rc<RefCell<BTreeMap<Option<Slug>, BTreeSet<Slug>>>>);

impl Expansion {
    pub(super) fn prune(&self, book: &Manuscript) {
        let mut scopes = self.0.borrow_mut();
        if scopes.is_empty() {
            return;
        }
        let folders: BTreeSet<_> = book.sections.iter().map(|s| &s.id).collect();
        if book.scope_id.is_none() {
            scopes.retain(|scope, _| scope.as_ref().is_none_or(|id| folders.contains(id)));
            for expanded in scopes.values_mut() {
                expanded.retain(|id| folders.contains(id));
            }
        } else if let Some(expanded) = scopes.get_mut(&book.scope_id) {
            expanded.retain(|id| folders.contains(id));
        }
    }
}

impl OutlineView {
    fn change_expansion(&self, change: impl FnOnce(&mut BTreeSet<Slug>)) {
        let mut scopes = self.expansion.0.borrow_mut();
        change(scopes.entry(self.manuscript.scope_id.clone()).or_default());
    }

    pub(super) fn is_collapsed(&self, id: &Slug) -> bool {
        !self.expansion.0.borrow().get(&self.manuscript.scope_id).is_some_and(|ids| ids.contains(id))
    }

    fn can_expand(&self) -> bool {
        !self.unplaced && !self.manuscript.planning.filters.active()
    }

    pub(super) fn foldable(&self) -> Vec<Slug> {
        if !self.can_expand() {
            return Vec::new();
        }
        self.manuscript.sections.iter().filter(|s| s.child_count > 0).map(|s| s.id.clone()).collect()
    }

    pub(super) fn toggle_collapsed(&mut self, id: &Slug, cx: &mut Context<Self>) {
        if !self.can_expand() || self.manuscript.section(id).is_none_or(|s| s.child_count == 0) {
            return;
        }
        self.finish(cx);
        self.change_expansion(|ids| {
            if !ids.remove(id) {
                ids.insert(id.clone());
            }
        });
        self.rebuild(self.selected_row(), false, cx);
    }

    pub(super) fn expand_all(&mut self, cx: &mut Context<Self>) {
        if !self.can_expand() {
            return;
        }
        self.finish(cx);
        self.change_expansion(|ids| ids.extend(self.foldable()));
        self.rebuild(self.selected_row(), false, cx);
    }

    pub(super) fn collapse_all(&mut self, cx: &mut Context<Self>) {
        if !self.can_expand() {
            return;
        }
        self.finish(cx);
        self.change_expansion(BTreeSet::clear);
        self.rebuild(self.selected_row(), false, cx);
    }

    pub(in crate::manuscript) fn reveal_item(&mut self, item: ItemRef, cx: &mut Context<Self>) {
        if !self.item_exists(&item) {
            return;
        }
        self.finish(cx);
        self.unplaced = self.manuscript.is_unplaced(&item);
        if self.can_expand() {
            self.change_expansion(|ids| ids.extend(self.manuscript.ancestors_of(&item)));
        }
        self.relist();
        if self.rows.iter().any(|line| self.item_on(line).as_ref() == Some(&item)) {
            self.select(Some(item), cx);
        }
    }

    pub fn can_show_selected(&self) -> bool {
        let parent = match self.selected.as_ref() {
            Some(ItemRef::Document(id)) => self.manuscript.document(id).filter(|s| s.document.is_some()).map(|s| &s.parent),
            Some(ItemRef::Section(id)) => self.manuscript.section(id).map(|s| &s.parent),
            None => None,
        };
        parent.is_some_and(|parent| {
            self.manuscript.planning.filters.active() || (self.table && self.sort.is_some()) || parent != &self.manuscript.scope_id
        })
    }

    pub(super) fn toggle_unplaced(&mut self, cx: &mut Context<Self>) {
        if self.manuscript.has_unplaced() {
            self.finish(cx);
            self.unplaced = !self.unplaced;
            self.rebuild(None, true, cx);
        }
    }

    pub(super) fn visible_rows(&self) -> Vec<Line> {
        let book = &self.manuscript;
        let editing = self.editing.as_ref().map(|edit| &edit.target);
        let rows = if self.unplaced {
            book.unplaced_lines(editing)
        } else if book.planning.filters.active() {
            book.filtered_outline(editing)
        } else {
            let scopes = self.expansion.0.borrow();
            book.outline_lines(scopes.get(&book.scope_id).unwrap_or(&BTreeSet::new()))
        };
        match self.sort.filter(|_| self.table) {
            Some(sort) => super::columns::sorted(book, rows, sort, editing, &self.rows),
            None => rows,
        }
    }
}
