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

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::diff::Diff;
use longhand_core::language::DiagnosticKind;
use longhand_core::proposal::ProposalState;

use crate::binder::BinderRef;
use crate::editor::SceneEditor;
use crate::inspector::StaleScene;
use crate::workspace::{AcceptProposal, RejectProposal, ShowDiagnostics, ShowReview, ToggleBottomPanel};

mod diff_view;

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

/// An agent's proposed change to a record, as Review lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalItem {
    pub id: String,
    /// The record's name ("Mara Voss"), or its id if it's gone.
    pub record: String,
    /// "Character", "Entity type".
    pub kind: String,
    /// "claude (agent)".
    pub author: String,
    /// `2026-12-14 10:02`.
    pub created: String,
    pub task: Option<String>,
    pub note: String,
    pub state: ProposalState,
    /// An entity type (a TOML file, diffed by line in a fixed-width font).
    pub is_type: bool,
    /// The record, if it still exists.
    pub target: Option<BinderRef>,
    /// What accepting would change, against the record as it is now.
    pub diff: Rc<Diff>,
}

/// An open comment or suggestion by someone other than the writer.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteItem {
    pub scene: Slug,
    pub scene_title: String,
    pub id: String,
    pub suggestion: bool,
    pub author: String,
    pub created: String,
    /// The annotated text, on one line.
    pub quote: String,
    pub body: String,
    /// A suggestion's replacement.
    pub replacement: Option<String>,
    pub replies: usize,
    /// Whether it has a place in the prose (orphans don't).
    pub placed: bool,
}

/// A stale record: derived from scenes that changed (or were deleted) since.
#[derive(Debug, Clone, PartialEq)]
pub struct StaleItem {
    /// The record's binder id (`event:mara-arrives`), which keeps it selected.
    pub key: String,
    pub name: String,
    /// "Event", "Character".
    pub kind: String,
    /// The record, if it still exists.
    pub target: Option<BinderRef>,
    pub scenes: Vec<StaleScene>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReviewItem {
    Proposal(ProposalItem),
    Note(NoteItem),
    Stale(StaleItem),
}

impl ReviewItem {
    /// What keeps a row selected across refreshes.
    fn key(&self) -> (&str, &str) {
        match self {
            Self::Proposal(p) => ("proposal", &p.id),
            Self::Note(n) => (n.scene.as_str(), &n.id),
            Self::Stale(s) => ("@stale", &s.key),
        }
    }

    /// Rows are grouped under a header per group: proposals, each scene's
    /// notes, stale records.
    fn group(&self) -> &str {
        match self {
            Self::Proposal(_) => "",
            Self::Note(n) => n.scene.as_str(),
            Self::Stale(_) => "@stale",
        }
    }
}

/// What the panel asks the workspace to do.
#[derive(Debug, Clone, PartialEq)]
pub enum BottomPanelEvent {
    /// Open what a Review row is about: a note's scene at the note, a
    /// proposal's record.
    Activate(ReviewItem),
    Accept(String),
    Reject(String),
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

    /// The open document's diagnostics as rows.
    fn diagnostic_rows(&self, cx: &App) -> Vec<DiagnosticRow> {
        let Some(editor) = &self.editor else { return Vec::new() };
        let editor = editor.read(cx);
        let text = editor.text(cx);
        let mut line = 1;
        let mut counted = 0;
        editor
            .diagnostics()
            .iter()
            .enumerate()
            .map(|(index, d)| {
                let start = d.range.start.min(text.len());
                // Diagnostics are sorted by start, so count on from the last.
                if start >= counted {
                    line += text.get(counted..start).map_or(0, |s| s.matches('\n').count());
                    counted = start;
                }
                let flagged = text.get(d.range.clone()).unwrap_or_default();
                DiagnosticRow {
                    index,
                    line,
                    kind: d.kind,
                    message: d.message.clone(),
                    flagged: crate::editor::annotations::excerpt(flagged, 40),
                }
            })
            .collect()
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

/// A diagnostic as the Diagnostics tab lists it.
struct DiagnosticRow {
    /// Its index among the editor's diagnostics.
    index: usize,
    /// 1-based line in the document's prose.
    line: usize,
    kind: DiagnosticKind,
    message: String,
    flagged: String,
}

fn kind_label(kind: DiagnosticKind) -> &'static str {
    match kind {
        DiagnosticKind::Spelling => "Spelling",
        DiagnosticKind::Grammar => "Grammar",
        DiagnosticKind::Punctuation => "Punctuation",
        DiagnosticKind::Style => "Style",
        DiagnosticKind::Other => "Other",
    }
}

/// Theme colors used while rendering, copied out so `cx` stays free.
#[derive(Clone, Copy)]
pub(crate) struct Colors {
    pub fg: Hsla,
    pub muted: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub selected_border: Hsla,
    pub border: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub added: Hsla,
    pub added_strong: Hsla,
    pub removed: Hsla,
    pub removed_strong: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            hover: theme.list_hover,
            selected: theme.list_active,
            selected_border: theme.list_active_border,
            border: theme.border,
            warning: theme.warning,
            danger: theme.danger,
            added: theme.green.opacity(0.14),
            added_strong: theme.green.opacity(0.38),
            removed: theme.red.opacity(0.14),
            removed_strong: theme.red.opacity(0.38),
        }
    }
}

// ---- Rendering ------------------------------------------------------------

impl BottomPanel {
    fn render_tabs(&self, diagnostics: usize, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let proposals = self.proposal_count();
        let notes = self.review.len() - proposals;
        let tab = |tab: Tab, label: &'static str, count: usize, cx: &mut Context<Self>| {
            let active = self.tab == tab;
            let tooltip = match tab {
                Tab::Review => crate::keys::tooltip("Proposals, agents' notes and stale records", &ShowReview, cx),
                Tab::Diagnostics => crate::keys::tooltip("Spelling and grammar in the open scene", &ShowDiagnostics, cx),
            };
            h_flex()
                .id(tab.key())
                .debug_selector(move || format!("bottom-tab-{}", tab.key()))
                .h_full()
                .px_2()
                .gap_1p5()
                .border_b_2()
                .border_color(if active { c.selected_border } else { transparent_black() })
                .text_color(if active { c.fg } else { c.muted })
                .cursor_pointer()
                .hover(|s| s.text_color(c.fg))
                .child(label)
                .when(count > 0, |this| this.child(div().text_color(c.muted).child(count.to_string())))
                .tooltip(crate::keys::tip(tooltip))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_tab(tab, cx);
                    this.focus(window, cx);
                }))
        };
        h_flex()
            .flex_none()
            .h(px(28.))
            .pl_1()
            .pr_1()
            .gap_1()
            .text_xs()
            .border_b_1()
            .border_color(c.border)
            .child(tab(Tab::Review, "REVIEW", proposals + notes, cx))
            .child(tab(Tab::Diagnostics, "DIAGNOSTICS", diagnostics, cx))
            .child(div().flex_1())
            .child(
                Button::new("bottom-panel-close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip(crate::keys::tooltip("Hide the panel", &ToggleBottomPanel, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ToggleBottomPanel.boxed_clone(), cx)),
            )
            .into_any_element()
    }

    fn render_review(&mut self, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if self.review.is_empty() && self.problems.is_empty() {
            return empty(
                "Nothing to review: no proposals, no open comments or suggestions from agents, and no stale records.",
                c,
            );
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut last_group: Option<String> = None;
        let proposals = self.proposal_count();
        let stale = self.review.iter().filter(|i| matches!(i, ReviewItem::Stale(_))).count();
        for (ix, item) in self.review.iter().enumerate() {
            let group = item.group().to_owned();
            if last_group.as_ref() != Some(&group) {
                let title = match item {
                    ReviewItem::Proposal(_) => format!("Proposals · {proposals}"),
                    ReviewItem::Note(n) => {
                        let count = self.review.iter().filter(|i| matches!(i, ReviewItem::Note(m) if m.scene == n.scene)).count();
                        format!("{} · {count}", n.scene_title)
                    }
                    ReviewItem::Stale(_) => format!("Stale · {stale}"),
                };
                rows.push(group_header(title, c));
                last_group = Some(group);
            }
            let selected = ix == self.review_selected;
            let row = match item {
                ReviewItem::Proposal(p) => proposal_row(p, c),
                ReviewItem::Note(n) => note_row(n, c),
                ReviewItem::Stale(s) => stale_row(s, c),
            };
            let click_item = item.clone();
            rows.push(
                list_row(("review-row", ix), selected, focused, c)
                    .debug_selector(move || format!("review-row-{ix}"))
                    .child(row)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.focus(window, cx);
                        this.select_review(ix, cx);
                        // A note or a stale record opens at once; a proposal
                        // is read here first.
                        if !matches!(click_item, ReviewItem::Proposal(_)) {
                            this.activate(window, cx);
                        }
                    }))
                    .into_any_element(),
            );
        }
        let problems = self.problems.iter().map(|p| {
            h_flex()
                .px_2()
                .py_0p5()
                .gap_1()
                .text_xs()
                .text_color(c.warning)
                .child(Icon::new(IconName::TriangleAlert).xsmall())
                .child(div().flex_1().min_w_0().truncate().child(p.clone()))
                .into_any_element()
        });
        let list = div()
            .id("review-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .pb_2()
            .children(problems.collect::<Vec<_>>())
            .children(rows)
            .vertical_scrollbar(&self.list_scroll);
        let detail = match self.selected_review().cloned() {
            Some(ReviewItem::Proposal(p)) => self.render_proposal(&p, c, cx),
            Some(ReviewItem::Note(n)) => self.render_note(&n, c, cx),
            Some(ReviewItem::Stale(s)) => render_stale(&s, c),
            None => empty("", c),
        };
        h_flex()
            .size_full()
            .items_start()
            .child(div().h_full().w(relative(0.38)).min_w(px(260.)).max_w(px(520.)).border_r_1().border_color(c.border).child(list))
            .child(
                div().h_full().flex_1().min_w_0().child(
                    div()
                        .id("review-detail")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.detail_scroll)
                        .child(detail)
                        .vertical_scrollbar(&self.detail_scroll),
                ),
            )
            .into_any_element()
    }

    fn render_proposal(&self, p: &ProposalItem, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let (accept_id, reject_id) = (p.id.clone(), p.id.clone());
        let mut byline = format!("{} · proposed by {} · {}", p.kind, p.author, p.created);
        if let Some(task) = &p.task {
            byline.push_str(&format!(" · task: {task}"));
        }
        let state = match p.state {
            ProposalState::Current => None,
            ProposalState::TargetChanged => Some((
                c.warning,
                "The record changed since this was proposed. The diff is against the record as it is now; accepting replaces it, and asks first.",
            )),
            ProposalState::TargetMissing => {
                Some((c.danger, "The record no longer exists. This proposal can only be rejected."))
            }
        };
        let header = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().text_sm().font_semibold().truncate().child(p.record.clone()))
                    .child(
                        div().debug_selector(|| "proposal-accept".into()).child(
                            Button::new("proposal-accept")
                                .primary()
                                .xsmall()
                                .label("Accept")
                                .disabled(p.state == ProposalState::TargetMissing)
                                .tooltip(crate::keys::tooltip("Write the proposed version over the record", &AcceptProposal, cx))
                                .on_click(cx.listener(move |_, _, _, cx| cx.emit(BottomPanelEvent::Accept(accept_id.clone())))),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "proposal-reject".into()).child(
                            Button::new("proposal-reject")
                                .outline()
                                .xsmall()
                                .label("Reject")
                                .tooltip(crate::keys::tooltip("Discard the proposal; the record stays as it is", &RejectProposal, cx))
                                .on_click(cx.listener(move |_, _, _, cx| cx.emit(BottomPanelEvent::Reject(reject_id.clone())))),
                        ),
                    ),
            )
            .child(div().text_xs().text_color(c.muted).child(byline))
            .when(!p.note.is_empty(), |this| this.child(div().text_sm().child(p.note.clone())))
            .children(state.map(|(color, message)| {
                h_flex()
                    .gap_1p5()
                    .items_start()
                    .text_xs()
                    .text_color(color)
                    .child(Icon::new(IconName::TriangleAlert).xsmall().mt(px(1.)))
                    .child(div().flex_1().min_w_0().child(message))
            }));
        v_flex()
            .px_3()
            .py_2()
            .gap_2()
            .child(header)
            .child(diff_view::render(&p.diff, p.is_type, c, cx.theme().mono_font_family.clone()))
            .into_any_element()
    }

    fn render_note(&self, n: &NoteItem, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let kind = if n.suggestion { "Suggestion" } else { "Comment" };
        let mut byline = format!("{kind} · {} · {} · in {}", n.author, n.created, n.scene_title);
        match n.replies {
            0 => {}
            1 => byline.push_str(" · 1 reply"),
            r => byline.push_str(&format!(" · {r} replies")),
        }
        let change = n.replacement.as_ref().map(|replacement| {
            v_flex()
                .gap_0p5()
                .child(diff_view::marked_line("−", &n.quote, c.removed, c, &mono))
                .child(diff_view::marked_line("+", replacement, c.added, c, &mono))
        });
        let hint = if n.placed {
            "Enter opens it in the scene, where Apply and Reject work as usual (with undo)."
        } else {
            "Its text is gone: open the scene to place it again or delete it."
        };
        v_flex()
            .px_3()
            .py_2()
            .gap_2()
            .child(div().text_xs().text_color(c.muted).child(byline))
            .when(n.replacement.is_none(), |this| this.child(div().text_sm().italic().child(format!("“{}”", n.quote))))
            .children(change)
            .when(!n.body.trim().is_empty(), |this| {
                this.child(v_flex().text_sm().children(n.body.trim_end().split('\n').map(|line| match line.trim() {
                    "" => div().h(px(6.)),
                    _ => div().child(line.trim_end().to_owned()),
                })))
            })
            .child(div().text_xs().text_color(c.muted).child(hint))
            .into_any_element()
    }

    fn render_diagnostics(&mut self, rows: Vec<DiagnosticRow>, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if self.editor.is_none() {
            return empty("Open a scene or a story-bible entry to see its spelling and grammar issues.", c);
        }
        if rows.is_empty() {
            return empty("No spelling or grammar issues in this document.", c);
        }
        let selected = self.diagnostics_selected.min(rows.len() - 1);
        let items: Vec<AnyElement> = rows
            .into_iter()
            .map(|row| {
                let ix = row.index;
                list_row(("diagnostic-row", ix), ix == selected, focused, c)
                    .debug_selector(move || format!("diagnostic-row-{ix}"))
                    .child(
                        h_flex()
                            .w_full()
                            .gap_3()
                            .text_sm()
                            .child(div().flex_none().w(px(56.)).text_xs().text_color(c.muted).child(format!("Line {}", row.line)))
                            .child(div().flex_none().w(px(76.)).text_xs().text_color(c.muted).child(kind_label(row.kind)))
                            .child(div().flex_1().min_w_0().truncate().child(row.message))
                            .child(div().flex_none().max_w(px(200.)).truncate().text_color(c.muted).child(format!("“{}”", row.flagged))),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.diagnostics_selected = ix;
                        this.activate(window, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        div()
            .id("diagnostics-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .children(items)
            .vertical_scrollbar(&self.list_scroll)
            .into_any_element()
    }
}

fn empty(message: &'static str, c: Colors) -> AnyElement {
    div().px_3().py_2().text_sm().text_color(c.muted).child(message).into_any_element()
}

fn group_header(title: String, c: Colors) -> AnyElement {
    div()
        .px_2()
        .pt_1p5()
        .pb_0p5()
        .text_xs()
        .font_semibold()
        .text_color(c.muted)
        .truncate()
        .child(title)
        .into_any_element()
}

/// A selectable row: highlighted when selected, more so with focus.
fn list_row(id: impl Into<ElementId>, selected: bool, focused: bool, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        .mx_1()
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
        .when(selected, |this| {
            this.bg(c.selected).when(focused, |this| this.border_color(c.selected_border))
        })
}

fn proposal_row(p: &ProposalItem, c: Colors) -> AnyElement {
    let state = match p.state {
        ProposalState::Current => None,
        ProposalState::TargetChanged => Some(("changed since", c.warning)),
        ProposalState::TargetMissing => Some(("record gone", c.danger)),
    };
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_none().max_w(relative(0.6)).truncate().font_medium().child(p.record.clone()))
                .child(div().flex_none().text_xs().text_color(c.muted).child(p.kind.clone()))
                .child(div().flex_1())
                .children(state.map(|(label, color)| div().flex_none().text_xs().text_color(color).child(label))),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(c.muted)
                .truncate()
                .child(if p.note.is_empty() { p.author.clone() } else { format!("{} — {}", p.author, p.note) }),
        )
        .into_any_element()
}

fn stale_row(s: &StaleItem, c: Colors) -> AnyElement {
    let scenes: Vec<String> = (s.scenes.iter())
        .map(|scene| if scene.missing { format!("{} (deleted)", scene.title) } else { scene.title.clone() })
        .collect();
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_none().max_w(relative(0.6)).truncate().font_medium().child(s.name.clone()))
                .child(div().flex_none().text_xs().text_color(c.muted).child(s.kind.clone()))
                .child(div().flex_1())
                .when(s.target.is_none(), |this| {
                    this.child(div().flex_none().text_xs().text_color(c.danger).child("record gone"))
                }),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(c.warning)
                .truncate()
                .child(format!("Changed since: {}", scenes.join(", "))),
        )
        .into_any_element()
}

fn render_stale(s: &StaleItem, c: Colors) -> AnyElement {
    let scenes = s.scenes.iter().map(|scene| {
        let what = if scene.missing { "deleted" } else { "changed" };
        h_flex()
            .gap_2()
            .text_sm()
            .child(div().child(scene.title.clone()))
            .child(div().text_xs().text_color(c.muted).child(what))
    });
    v_flex()
        .px_3()
        .py_2()
        .gap_2()
        .child(div().text_sm().font_semibold().child(s.name.clone()))
        .child(div().text_xs().text_color(c.muted).child(format!("{} · stale", s.kind)))
        .child(div().text_sm().child("It was derived from these scenes, which changed since:"))
        .child(v_flex().gap_0p5().children(scenes))
        .child(div().text_xs().text_color(c.muted).child(
            "Enter opens it. Once it's checked against the scenes (or an agent has updated it), \
             Mark up to date clears this.",
        ))
        .into_any_element()
}

fn note_row(n: &NoteItem, c: Colors) -> AnyElement {
    let summary = match &n.replacement {
        Some(r) if r.is_empty() => "→ (delete)".to_owned(),
        Some(r) => format!("→ {r}"),
        None => n.body.lines().next().unwrap_or_default().to_owned(),
    };
    let kind = if n.suggestion { "Suggestion" } else { "Comment" };
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_1().min_w_0().truncate().child(format!("“{}”", n.quote)))
                .when(!n.placed, |this| this.child(div().flex_none().text_xs().text_color(c.warning).child("orphaned"))),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(c.muted)
                .truncate()
                .child(format!("{kind} · {} — {summary}", n.author)),
        )
        .into_any_element()
}

impl Render for BottomPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::new(cx);
        let focused = self.focus.contains_focused(window, cx);
        let diagnostics = self.diagnostic_rows(cx);
        let tabs = self.render_tabs(diagnostics.len(), c, cx);
        let body = match self.tab {
            Tab::Review => self.render_review(focused, c, cx),
            Tab::Diagnostics => self.render_diagnostics(diagnostics, focused, c, cx),
        };
        let theme = cx.theme();
        v_flex()
            .id("bottom-panel")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_previous_tab))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .border_t_1()
            .border_color(theme.border)
            .child(tabs)
            .child(div().flex_1().min_h_0().child(body))
    }
}
