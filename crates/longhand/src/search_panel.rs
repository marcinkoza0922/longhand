//! The bottom panel's Search tab: Find and Replace in Project
//! (`docs/design/editor/find-replace.md`).
//!
//! The panel holds the query and replacement fields, the options and the
//! scope, and the results with one selected. The workspace runs the
//! searches (over the files and the open document's unsaved text, off the
//! UI thread: [`SearchPanel::run`]) and acts on the results
//! ([`SearchEvent`]): opening a match, replacing.
//!
//! Keys: the tab has its own key contexts, so typing in its fields never
//! runs the panel's single-key bindings. `Search` is the whole tab;
//! `SearchResults` the list (which has the keyboard when the tab is
//! focused), `SearchQuery` and `SearchReplace` wrap the two fields.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use longhand_core::search::{self, Corpus, DocHits, DocRef, Hit, Options, Query, QueryError, Results, Scope, SearchIn};

use crate::bottom_panel::{Activate, SelectFirst, SelectLast, SelectNext, SelectPrevious};

mod render;
#[cfg(test)]
mod tests;

pub const CONTEXT: &str = "Search";
const RESULTS_CONTEXT: &str = "SearchResults";
const QUERY_CONTEXT: &str = "SearchQuery";
const REPLACE_CONTEXT: &str = "SearchReplace";

/// How long typing must pause before the search runs.
pub const SEARCH_DELAY: Duration = Duration::from_millis(150);

actions!(
    search,
    [
        /// Replace the selected match and go to the next.
        Replace,
        /// Replace every match, after asking.
        ReplaceAll,
        ToggleMatchCase,
        ToggleWholeWord,
        ToggleRegex,
        /// Give replacements the case of what they replace.
        TogglePreserveCase,
        /// Search the manuscript, the Codex, or everything.
        CycleScope,
    ]
);

/// What the panel asks the workspace to do.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchEvent {
    /// The query, an option or the scope changed: search again.
    Changed,
    /// Open the listed match at this index.
    Activate(usize),
    /// Replace the listed match at this index.
    Replace(usize),
    ReplaceAll,
}

pub struct SearchPanel {
    query: Entity<InputState>,
    replace: Entity<InputState>,
    options: Options,
    areas: SearchIn,
    show_replace: bool,
    entire_project: bool,
    results: Rc<Results>,
    /// Why the query can't be searched for (an invalid regular expression).
    error: Option<String>,
    /// A search is running.
    searching: bool,
    selected: usize,
    /// The writer has moved through the results (so "next" moves on from
    /// the selected one rather than to it).
    stepped: bool,
    /// After a replacement: the listed index of the match replaced, and
    /// where it was, to select the next match once the results come back.
    resume: Option<(usize, DocRef, search::Field, usize)>,
    results_focus: FocusHandle,
    field_rows: [FocusHandle; 4],
    fields_scroll: ScrollHandle,
    scroll: ScrollHandle,
    task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SearchEvent> for SearchPanel {}

impl SearchPanel {
    pub fn new(
        options: Options,
        areas: SearchIn,
        show_replace: bool,
        entire_project: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = if entire_project { "Find in project" } else { "Find in file" };
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let replace = cx.new(|cx| InputState::new(window, cx).placeholder("Replace with"));
        let subscriptions = vec![cx.subscribe(&query, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.emit(SearchEvent::Changed);
            }
        })];
        Self {
            field_rows: Self::field_rows(window, cx),
            fields_scroll: ScrollHandle::new(),
            query,
            replace,
            options,
            areas: SearchIn { research: areas.research && !show_replace, ..areas },
            show_replace,
            entire_project,
            results: Rc::default(),
            error: None,
            searching: false,
            selected: 0,
            stepped: false,
            resume: None,
            results_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            task: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn options(&self) -> Options {
        self.options
    }

    pub fn areas(&self) -> SearchIn {
        self.areas
    }

    pub fn show_replace(&self) -> bool {
        self.show_replace
    }

    pub fn entire_project(&self) -> bool {
        self.entire_project
    }

    pub fn query_text(&self, cx: &App) -> String {
        self.query.read(cx).value().to_string()
    }

    pub fn replacement(&self, cx: &App) -> String {
        self.replace.read(cx).value().to_string()
    }

    /// The compiled query; `Ok(None)` when there is nothing to search for.
    pub fn compiled(&self, cx: &App) -> Result<Option<Query>, String> {
        match Query::new(&self.query_text(cx), self.options) {
            Ok(query) => Ok(Some(query)),
            Err(QueryError::Empty) => Ok(None),
            Err(e @ QueryError::Invalid(_)) => Err(e.to_string()),
        }
    }

    pub fn results(&self) -> &Rc<Results> {
        &self.results
    }

    /// Put text in the query field (the selection, when Find in Project
    /// opens), which searches again.
    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.query.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        cx.emit(SearchEvent::Changed);
    }

    #[cfg(test)]
    pub fn set_replacement(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
    }

    pub fn set_options(&mut self, options: Options, cx: &mut Context<Self>) {
        if options != self.options {
            self.options = options;
            cx.emit(SearchEvent::Changed);
            cx.notify();
        }
    }

    pub fn set_areas(&mut self, areas: SearchIn, cx: &mut Context<Self>) {
        if areas != self.areas {
            self.areas = areas;
            cx.emit(SearchEvent::Changed);
            cx.notify();
        }
    }

    pub fn set_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        let areas = match scope {
            Scope::Manuscript | Scope::Planning => SearchIn { manuscript: true, codex: false, notes: false, research: false },
            Scope::Codex => SearchIn { manuscript: false, codex: true, notes: false, research: false },
            Scope::Everything => SearchIn::ALL,
        };
        self.set_areas(areas, cx);
    }

    pub fn set_show_replace(&mut self, show: bool, cx: &mut Context<Self>) {
        if show != self.show_replace {
            self.show_replace = show;
            if show { self.areas.research = false; }
            cx.emit(SearchEvent::Changed);
            cx.notify();
        }
    }

    pub fn set_entire_project(&mut self, entire: bool, window: &mut Window, cx: &mut Context<Self>) {
        if entire != self.entire_project {
            self.entire_project = entire;
            let placeholder = if entire { "Find in project" } else { "Find in file" };
            self.query.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
            cx.emit(SearchEvent::Changed);
            cx.notify();
        }
    }

    pub(super) fn toggle_area(&mut self, flip: fn(&mut SearchIn), cx: &mut Context<Self>) {
        let mut areas = self.areas;
        flip(&mut areas);
        self.set_areas(areas, cx);
    }

    pub fn focus_query(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields_scroll.scroll_to_item(0);
        cx.notify();
        self.query.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    pub fn focus_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.show_replace {
            self.show_replace = true;
            cx.notify();
        }
        self.fields_scroll.scroll_to_item(2 + usize::from(self.entire_project));
        cx.notify();
        self.replace.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    /// Give the list the keyboard (the tab was focused).
    pub fn focus_results(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.results_focus.focus(window, cx);
    }

    /// Search `corpus` for `query` on a background thread, then show what
    /// was found. A newer run replaces one still going.
    pub fn run(&mut self, corpus: Corpus, query: Query, cx: &mut Context<Self>) {
        self.error = None;
        self.searching = true;
        let task = cx.background_spawn(async move { search::search(&corpus, &query) });
        self.task = Some(cx.spawn(async move |this, cx| {
            let results = task.await;
            this.update(cx, |this, cx| this.show(results, cx)).ok();
        }));
        cx.notify();
    }

    /// Show no results: nothing to search for, or why the query is invalid.
    pub fn clear(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.task = None;
        self.searching = false;
        self.error = error;
        self.results = Rc::default();
        self.selected = 0;
        self.stepped = false;
        self.resume = None;
        cx.notify();
    }

    fn show(&mut self, results: Results, cx: &mut Context<Self>) {
        self.searching = false;
        let len = results.listed();
        self.selected = match self.resume.take() {
            // The match replaced is gone, so the next one took its index,
            // unless what replaced it matches too.
            Some((index, doc, field, start)) => {
                let same =
                    results.hit(index).is_some_and(|(d, h)| d.doc == doc && h.field == field && h.range.start == start);
                index + usize::from(same)
            }
            None if self.results.listed() == len => self.selected,
            None => {
                self.stepped = false;
                0
            }
        }
        .min(len.saturating_sub(1));
        self.results = Rc::new(results);
        self.scroll.scroll_to_item(self.row_of(self.selected));
        cx.notify();
    }

    /// After replacing the match at `index`: select the one after it when
    /// the new results arrive.
    pub fn resume_after(&mut self, index: usize) {
        self.resume = self.results.hit(index).map(|(d, h)| (index, d.doc.clone(), h.field.clone(), h.range.start));
        self.stepped = true;
    }

    pub fn selected(&self) -> Option<(usize, &DocHits, &Hit)> {
        self.results.hit(self.selected).map(|(d, h)| (self.selected, d, h))
    }

    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.results.listed() {
            self.selected = index;
            self.stepped = true;
            self.scroll.scroll_to_item(self.row_of(index));
            cx.notify();
        }
    }

    /// Move the selection by one, wrapping around; returns the index now
    /// selected. The first step selects the selected row itself.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) -> Option<usize> {
        let len = self.results.listed();
        if len == 0 {
            return None;
        }
        let at = self.selected.min(len - 1);
        let next = match (self.stepped, forward) {
            (false, _) => at,
            (true, true) => (at + 1) % len,
            (true, false) => (at + len - 1) % len,
        };
        self.select(next, cx);
        Some(next)
    }

    /// Whether there are matches to step through.
    pub fn has_results(&self) -> bool {
        self.results.listed() > 0
    }

    /// "42 matches in 17 scenes", or what the panel is doing.
    pub fn summary(&self, cx: &App) -> String {
        if let Some(error) = &self.error {
            return error.clone();
        }
        if self.query_text(cx).is_empty() {
            return String::new();
        }
        if self.searching && self.results.total == 0 {
            return "Searching…".into();
        }
        summary(&self.results)
    }

    // ---- Actions --------------------------------------------------------

    fn move_selection(&mut self, to: impl Fn(usize, usize) -> usize, cx: &mut Context<Self>) {
        let len = self.results.listed();
        if len > 0 {
            self.select(to(self.selected.min(len - 1), len), cx);
        }
    }

    fn on_select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|ix, len| (ix + 1).min(len - 1), cx);
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|ix, _| ix.saturating_sub(1), cx);
    }

    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|_, _| 0, cx);
    }

    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|_, len| len - 1, cx);
    }

    fn on_activate(&mut self, _: &Activate, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected().is_some() {
            self.stepped = true;
            cx.emit(SearchEvent::Activate(self.selected));
        }
    }

    // Search owns both shortcuts even in Find. A hidden replacement can be
    // empty (delete) or left over from another search. See docs/spec/editor.md#edit-024.
    fn on_replace(&mut self, _: &Replace, _: &mut Window, cx: &mut Context<Self>) {
        if self.show_replace && self.selected().is_some() {
            cx.emit(SearchEvent::Replace(self.selected));
        }
    }

    fn on_replace_all(&mut self, _: &ReplaceAll, _: &mut Window, cx: &mut Context<Self>) {
        if self.show_replace {
            cx.emit(SearchEvent::ReplaceAll);
        }
    }

    fn toggle(&mut self, flip: impl FnOnce(&mut Options), cx: &mut Context<Self>) {
        let mut options = self.options;
        flip(&mut options);
        self.set_options(options, cx);
    }

    fn on_toggle_match_case(&mut self, _: &ToggleMatchCase, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(|o| o.match_case = !o.match_case, cx);
    }

    fn on_toggle_whole_word(&mut self, _: &ToggleWholeWord, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(|o| o.whole_word = !o.whole_word, cx);
    }

    fn on_toggle_regex(&mut self, _: &ToggleRegex, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(|o| o.regex = !o.regex, cx);
    }

    fn on_toggle_preserve_case(&mut self, _: &TogglePreserveCase, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle(|o| o.preserve_case = !o.preserve_case, cx);
    }

    fn on_cycle_scope(&mut self, _: &CycleScope, _: &mut Window, cx: &mut Context<Self>) {
        let next = match (self.areas.manuscript, self.areas.codex, self.areas.notes, self.areas.research) {
            (true, false, false, false) => SearchIn { manuscript: false, codex: true, notes: false, research: false },
            (false, true, false, false) => SearchIn { manuscript: false, codex: false, notes: true, research: false },
            (false, false, true, false) => SearchIn { manuscript: false, codex: false, notes: false, research: true },
            (false, false, false, true) => SearchIn::ALL,
            _ => SearchIn { manuscript: true, codex: false, notes: false, research: false },
        };
        self.set_areas(next, cx);
    }

    /// The list's child index of listed match `index`: each group and each
    /// document has a header row before its matches.
    fn row_of(&self, index: usize) -> usize {
        let mut row = 0;
        let mut seen = 0;
        let mut group: Option<&str> = None;
        for doc in &self.results.docs {
            if group != Some(doc.group.as_str()) {
                row += 1;
                group = Some(&doc.group);
            }
            row += 1;
            if index < seen + doc.hits.len() {
                return row + index - seen;
            }
            seen += doc.hits.len();
            row += doc.hits.len();
        }
        row
    }
}

/// "42 matches in 17 scenes" ("documents" when not all are scenes; "more
/// than 5,000 listed" when the list stops short).
pub fn summary(results: &Results) -> String {
    if results.total == 0 {
        return "No matches".into();
    }
    let scenes = results.docs.iter().all(|d| matches!(d.doc, DocRef::Scene(_)));
    let noun = match (scenes, results.total_docs == 1) {
        (true, true) => "scene",
        (true, false) => "scenes",
        (false, true) => "document",
        (false, false) => "documents",
    };
    let matches = if results.total == 1 { "match" } else { "matches" };
    let mut out =
        format!("{} {matches} in {} {noun}", crate::workspace::format_count(results.total), results.total_docs);
    if results.listed() < results.total {
        out.push_str(&format!(" (the first {} listed)", crate::workspace::format_count(results.listed())));
    }
    out
}

/// A short count for a commit message and the confirmation: "42 in 17
/// scenes".
pub fn short_count(matches: usize, docs: usize, all_scenes: bool) -> String {
    let noun = match (all_scenes, docs == 1) {
        (true, true) => "scene",
        (true, false) => "scenes",
        (false, true) => "document",
        (false, false) => "documents",
    };
    format!("{} in {docs} {noun}", crate::workspace::format_count(matches))
}
