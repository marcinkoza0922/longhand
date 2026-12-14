//! The bottom panel, under the editor (`docs/design/ui/README.md#layout`): two
//! tabs, **Review** and **Diagnostics**.
//!
//! Review lists open proposals, with the selected one's diff beside the
//! list, then open comments and suggestions not written by the writer,
//! grouped by scene in reading order, then stale records (derived from
//! scenes that changed since). The workspace builds the items
//! ([`ReviewItem`]) and acts on them ([`BottomPanelEvent`]). Diagnostics
//! lists the open document's spelling and grammar issues, read live from its
//! prose editor.
//!
//! Keyboard: the panel is one focus stop with a selected row. Up and Down
//! (`j`/`k` in the modal keymaps) move, Enter activates, Left and Right
//! (`h`/`l`) switch tabs; the keymaps bind accepting and rejecting.

use gpui_kit::*;

use crate::editor::SceneEditor;

mod diagnostics;
mod diff_view;
mod items;
mod render;
mod review;

pub use items::{BottomPanelEvent, NoteItem, ProposalItem, ReviewItem, StaleItem};
use render::{Colors, empty, group_header, list_row};

pub const CONTEXT: &str = "BottomPanel";

actions!(
    bottom_panel,
    [
        /// Select the next row.
        SelectNext,
        /// Select the previous row.
        SelectPrevious,
        SelectFirst,
        SelectLast,
        /// Open what the selected row is about.
        Activate,
        NextTab,
        PreviousTab,
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Review,
    Diagnostics,
}

impl Tab {
    pub fn key(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Diagnostics => "diagnostics",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Review, Self::Diagnostics].into_iter().find(|t| t.key() == key)
    }
}

pub struct BottomPanel {
    tab: Tab,
    review: Vec<ReviewItem>,
    /// Proposal files that couldn't be read, as messages.
    problems: Vec<String>,
    review_selected: usize,
    /// The writer has moved through Review (so "next" moves on from the
    /// selected row rather than to it).
    stepped: bool,
    /// The prose editor whose diagnostics the Diagnostics tab lists.
    editor: Option<Entity<SceneEditor>>,
    diagnostics_selected: usize,
    focus: FocusHandle,
    list_scroll: ScrollHandle,
    detail_scroll: ScrollHandle,
    _editor_subscription: Option<Subscription>,
}

impl EventEmitter<BottomPanelEvent> for BottomPanel {}

impl Focusable for BottomPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BottomPanel {
    pub fn new(tab: Tab, cx: &mut Context<Self>) -> Self {
        Self {
            tab,
            review: Vec::new(),
            problems: Vec::new(),
            review_selected: 0,
            stepped: false,
            editor: None,
            diagnostics_selected: 0,
            focus: cx.focus_handle(),
            list_scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            _editor_subscription: None,
        }
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            cx.notify();
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    /// Show these Review items, keeping the selected one selected if it's
    /// still there (or the row at its place, if not).
    pub fn set_review(&mut self, items: Vec<ReviewItem>, problems: Vec<String>, cx: &mut Context<Self>) {
        let selected = self.review.get(self.review_selected).map(|item| {
            let (a, b) = item.key();
            (a.to_owned(), b.to_owned())
        });
        let kept = selected.and_then(|(a, b)| items.iter().position(|item| item.key() == (a.as_str(), b.as_str())));
        if kept != Some(self.review_selected) {
            self.detail_scroll.set_offset(point(px(0.), px(0.)));
        }
        self.review_selected = kept.unwrap_or(self.review_selected).min(items.len().saturating_sub(1));
        self.review = items;
        self.problems = problems;
        cx.notify();
    }

    #[cfg(test)]
    pub fn review(&self) -> &[ReviewItem] {
        &self.review
    }

    pub fn selected_review(&self) -> Option<&ReviewItem> {
        self.review.get(self.review_selected)
    }

    /// The number of open proposals listed.
    pub fn proposal_count(&self) -> usize {
        self.review.iter().filter(|item| matches!(item, ReviewItem::Proposal(_))).count()
    }

    /// Select a Review row by index, and show it.
    pub fn select_review(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.review.len() {
            if index != self.review_selected {
                self.detail_scroll.set_offset(point(px(0.), px(0.)));
            }
            self.review_selected = index;
            self.stepped = true;
            self.list_scroll.scroll_to_item(self.list_row(index));
            cx.notify();
        }
    }

    /// Move the Review selection by one, wrapping around; returns the item
    /// now selected.
    pub fn step_review(&mut self, forward: bool, cx: &mut Context<Self>) -> Option<ReviewItem> {
        let len = self.review.len();
        if len == 0 {
            return None;
        }
        let at = self.review_selected.min(len - 1);
        let next = match (self.stepped, forward) {
            (false, _) => at,
            (true, true) => (at + 1) % len,
            (true, false) => (at + len - 1) % len,
        };
        self.select_review(next, cx);
        self.selected_review().cloned()
    }

    /// The prose editor (a scene's, or an entity sheet's body) whose
    /// diagnostics to list.
    pub fn set_editor(&mut self, editor: Option<Entity<SceneEditor>>, cx: &mut Context<Self>) {
        if self.editor.as_ref().map(Entity::entity_id) == editor.as_ref().map(Entity::entity_id) {
            return;
        }
        self.diagnostics_selected = 0;
        self._editor_subscription = editor.as_ref().map(|editor| {
            // Diagnostics arrive from a background check; follow them while
            // they're shown.
            cx.observe(editor, |this: &mut Self, _, cx| {
                if this.tab == Tab::Diagnostics {
                    cx.notify();
                }
            })
        });
        self.editor = editor;
        cx.notify();
    }

    // ---- Actions ----------------------------------------------------------

    fn on_select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|ix, len| (ix + 1).min(len.saturating_sub(1)), cx);
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|ix, _| ix.saturating_sub(1), cx);
    }

    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|_, _| 0, cx);
    }

    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|_, len| len.saturating_sub(1), cx);
    }

    fn move_selection(&mut self, to: impl Fn(usize, usize) -> usize, cx: &mut Context<Self>) {
        match self.tab {
            Tab::Review => self.select_review(to(self.review_selected, self.review.len()), cx),
            Tab::Diagnostics => {
                let len = self.editor.as_ref().map_or(0, |e| e.read(cx).diagnostics().len());
                if len > 0 {
                    self.diagnostics_selected = to(self.diagnostics_selected.min(len - 1), len);
                    self.list_scroll.scroll_to_item(self.diagnostics_selected);
                    cx.notify();
                }
            }
        }
    }

    fn on_activate(&mut self, _: &Activate, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(window, cx);
    }

    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.tab {
            Tab::Review => {
                if let Some(item) = self.selected_review().cloned() {
                    cx.emit(BottomPanelEvent::Activate(item));
                }
            }
            Tab::Diagnostics => {
                let Some(editor) = self.editor.clone() else { return };
                let index = self.diagnostics_selected;
                editor.update(cx, |editor, cx| {
                    if index < editor.diagnostics().len() {
                        editor.focus(window, cx);
                        editor.reveal_diagnostic(index, window, cx);
                    }
                });
            }
        }
    }

    fn on_next_tab(&mut self, _: &NextTab, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(cx);
    }

    fn on_previous_tab(&mut self, _: &PreviousTab, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(cx);
    }

    fn switch_tab(&mut self, cx: &mut Context<Self>) {
        let tab = match self.tab {
            Tab::Review => Tab::Diagnostics,
            Tab::Diagnostics => Tab::Review,
        };
        self.set_tab(tab, cx);
    }

    /// The child index in the list of Review row `index`: headers come
    /// before rows.
    fn list_row(&self, index: usize) -> usize {
        let mut row = 0;
        let mut last_group: Option<&str> = None;
        for (ix, item) in self.review.iter().enumerate() {
            let group = item.group();
            if last_group != Some(group) {
                row += 1;
                last_group = Some(group);
            }
            if ix == index {
                return row;
            }
            row += 1;
        }
        row
    }
}
