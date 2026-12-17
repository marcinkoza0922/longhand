//! Find in Project in the workspace (`docs/design/editor/find-replace.md`):
//! the commands, running searches over the project and the open document's
//! unsaved text, and opening a match. Replacing is in `replace`.

use gpui_kit::*;
use longhand_core::note::NotePath;
use longhand_core::search::{Corpus, Doc as SearchDoc, DocRef, Field, Scope};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use crate::search_panel::{SEARCH_DELAY, SearchEvent, SearchPanel};
use crate::story::AnyRecord;
use crate::ui_state::SearchUiState;

actions!(
    workspace,
    [
        /// Search the whole novel: the Search tab, with the selection (or
        /// the word at the cursor) in its field.
        FindInProject,
        /// Search and replace across the whole novel.
        ReplaceInProject,
        /// Go to the next match of the project search.
        NextSearchResult,
        /// Go to the previous match of the project search.
        PreviousSearchResult,
    ]
);

/// The Search tab and the search waiting to run.
pub(super) struct SearchState {
    pub(super) panel: Entity<SearchPanel>,
    scheduled: Option<Task<()>>,
}

impl SearchState {
    pub(super) fn new(restored: &SearchUiState, window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let (options, scope) = (restored.options, restored.scope);
        let panel = cx.new(|cx| SearchPanel::new(options, scope, window, cx));
        Self { panel, scheduled: None }
    }

    /// What the UI state keeps: the options and the scope.
    pub(super) fn ui_state(&self, cx: &App) -> SearchUiState {
        let panel = self.panel.read(cx);
        SearchUiState { options: panel.options(), scope: panel.scope() }
    }
}

impl Workspace {
    /// Show the Search tab in the bottom panel and follow what it asks.
    pub(super) fn connect_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.search.panel.clone();
        self.bottom_panel.update(cx, |bottom, cx| bottom.set_search(panel.clone(), cx));
        self._subscriptions.push(cx.subscribe_in(&panel, window, Self::on_search_event));
    }

    pub(super) fn search_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(Self::on_find_in_project))
            .on_action(cx.listener(Self::on_replace_in_project))
            .on_action(cx.listener(Self::on_next_search_result))
            .on_action(cx.listener(Self::on_previous_search_result))
    }

    fn on_search_event(
        &mut self,
        _: &Entity<SearchPanel>,
        event: &SearchEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SearchEvent::Changed => {
                self.persist_ui_state(cx);
                self.schedule_search(cx);
            }
            SearchEvent::Activate(index) => self.open_search_hit(*index, true, window, cx),
            SearchEvent::Replace(index) => self.replace_one(*index, window, cx),
            SearchEvent::ReplaceAll => self.confirm_replace_all(window, cx),
        }
    }

    /// The project changed (an edit, a save, a change on disk): search
    /// again, after a pause, if there is anything to search for.
    pub(super) fn search_changed(&mut self, cx: &mut Context<Self>) {
        if !self.search.panel.read(cx).query_text(cx).is_empty() {
            self.schedule_search(cx);
        }
    }

    fn schedule_search(&mut self, cx: &mut Context<Self>) {
        self.search.scheduled = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            this.update(cx, |this, cx| this.run_search(cx)).ok();
        }));
    }

    /// Search now (in the background) with what the Search tab has.
    pub(super) fn run_search(&mut self, cx: &mut Context<Self>) {
        self.search.scheduled = None;
        let panel = self.search.panel.clone();
        let (compiled, scope) = {
            let panel = panel.read(cx);
            (panel.compiled(cx), panel.scope())
        };
        match compiled {
            Ok(Some(query)) => {
                let corpus = self.search_corpus(scope, cx);
                panel.update(cx, |panel, cx| panel.run(corpus, query, cx));
            }
            Ok(None) => panel.update(cx, |panel, cx| panel.clear(None, cx)),
            Err(why) => panel.update(cx, |panel, cx| panel.clear(Some(why), cx)),
        }
    }

    /// The documents in `scope`, with the open one as it is in the editor.
    pub(super) fn search_corpus(&self, scope: Scope, cx: &App) -> Corpus {
        let mut corpus = Corpus::build(&self.project, scope);
        let Some(open) = &self.pane.open else { return corpus };
        match (&open.target, &open.doc) {
            (BinderRef::Scene(id), Doc::Scene(editor)) => {
                corpus.set_text(&DocRef::Scene(id.clone()), &Field::Prose, editor.read(cx).text(cx));
            }
            (_, Doc::Entity(sheet)) => {
                let sheet = sheet.read(cx);
                corpus.replace_doc(SearchDoc::entity(&self.project, &sheet.meta(cx), &sheet.prose(cx)));
            }
            (BinderRef::Note(path), Doc::Note(note)) => {
                let (fields, prose) = note.content(cx);
                corpus.replace_doc(SearchDoc::note(&self.project, path, fields.as_ref(), &prose));
            }
            (_, Doc::Record(sheet)) => corpus.replace_doc(match sheet.read(cx).record(cx) {
                AnyRecord::Event(event) => SearchDoc::event(&event),
                AnyRecord::Fact(fact) => SearchDoc::fact(&fact),
                AnyRecord::Thread(thread) => SearchDoc::thread(&thread),
            }),
            _ => {}
        }
        corpus
    }

    fn on_find_in_project(&mut self, _: &FindInProject, window: &mut Window, cx: &mut Context<Self>) {
        self.open_search(false, window, cx);
    }

    fn on_replace_in_project(&mut self, _: &ReplaceInProject, window: &mut Window, cx: &mut Context<Self>) {
        self.open_search(true, window, cx);
    }

    /// Show the Search tab with the selection (or the word at the cursor)
    /// in its query, and the keyboard in the query field, or in the
    /// replacement field for Replace in Project.
    pub(super) fn open_search(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        let seed = self.search_seed(cx);
        self.show_bottom_panel_at(Tab::Search, window, cx);
        let panel = self.search.panel.clone();
        if let Some(seed) = seed {
            panel.update(cx, |panel, cx| panel.set_query(&seed, window, cx));
            self.run_search(cx);
        }
        panel.update(cx, |panel, cx| {
            if replace && !panel.query_text(cx).is_empty() {
                panel.focus_replace(window, cx);
            } else {
                panel.focus_query(window, cx);
            }
        });
    }

    /// What Find in Project starts with: the selection in the prose editor
    /// if it is on one line, else the word at the cursor.
    fn search_seed(&self, cx: &App) -> Option<String> {
        let editor = self.prose_editor(cx)?;
        let editor = editor.read(cx);
        let text = editor.text(cx);
        let selection = editor.selection(cx);
        if !selection.is_empty() {
            return text.get(selection).filter(|s| !s.contains('\n') && !s.trim().is_empty()).map(str::to_owned);
        }
        word_at(&text, selection.start)
    }

    fn on_next_search_result(&mut self, _: &NextSearchResult, window: &mut Window, cx: &mut Context<Self>) {
        self.step_search(true, window, cx);
    }

    fn on_previous_search_result(&mut self, _: &PreviousSearchResult, window: &mut Window, cx: &mut Context<Self>) {
        self.step_search(false, window, cx);
    }

    /// Whether the last search found anything to step through.
    pub(super) fn has_search_results(&self, cx: &App) -> bool {
        self.search.panel.read(cx).has_results()
    }

    /// Go to the next (or previous) match: open its document at it. The
    /// keyboard stays where it is: in the panel, or in the editor.
    fn step_search(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let in_panel = self.bottom_panel.read(cx).focus_handle(cx).contains_focused(window, cx);
        match self.search.panel.update(cx, |panel, cx| panel.step(forward, cx)) {
            Some(index) => self.open_search_hit(index, in_panel, window, cx),
            None => self.report("No search results: Find in Project first.".into(), cx),
        }
    }

    /// Open the listed match at `index` with it selected (in prose; a
    /// field's match opens its sheet). `keep_panel`: the keyboard stays in
    /// the panel; otherwise it goes to the document.
    pub(super) fn open_search_hit(
        &mut self,
        index: usize,
        keep_panel: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((doc, field, range)) = self
            .search
            .panel
            .read(cx)
            .results()
            .hit(index)
            .map(|(d, h)| (d.doc.clone(), h.field.clone(), h.range.clone()))
        else {
            return;
        };
        let item = match &doc {
            DocRef::Guide(guide) => {
                self.open_guide_match(*guide, range, window, cx);
                if keep_panel && self.is_open(&BinderRef::Editorial(crate::binder::Editorial::Guide(*guide))) {
                    self.bottom_panel.update(cx, |panel, cx| panel.focus(window, cx));
                }
                return;
            }
            DocRef::Scene(id) => BinderRef::Scene(id.clone()),
            DocRef::Section(id) => BinderRef::Section(id.clone()),
            DocRef::Entity(id) => BinderRef::Entity(id.clone()),
            DocRef::Event(id) => BinderRef::Event(id.clone()),
            DocRef::Fact(id) => BinderRef::Fact(id.clone()),
            DocRef::Thread(id) => BinderRef::Thread(id.clone()),
            DocRef::Note(path) => match NotePath::from_project(path) {
                Some(path) => BinderRef::Note(path),
                None => return,
            },
        };
        if !self.exists(&item) {
            self.search_changed(cx);
            return self.report("That document is gone.".into(), cx);
        }
        self.leave_place(cx);
        self.open_item(item.clone(), !keep_panel, window, cx);
        if !self.is_open(&item) {
            // The open document has edits that can't be saved: it asks.
            return;
        }
        if matches!(doc, DocRef::Scene(_) | DocRef::Section(_)) && let Field::Value(key) = &field {
            return self.edit_field(item, key, window, cx);
        }
        if field == Field::Prose
            && let Some(editor) = self.prose_editor(cx)
        {
            editor.update(cx, |editor, cx| {
                editor.select_range(range, window, cx);
                if !keep_panel {
                    editor.focus(window, cx);
                }
            });
        }
        if keep_panel {
            self.bottom_panel.update(cx, |panel, cx| panel.focus(window, cx));
        }
    }
}

/// The word at byte `at` of `text` (letters, digits and inner
/// apostrophes), if the cursor is in or at the edge of one.
fn word_at(text: &str, at: usize) -> Option<String> {
    let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’';
    let before = text.get(..at)?;
    let after = text.get(at..)?;
    let start = before.char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(at, |(i, _)| i);
    let end = after.char_indices().find(|(_, c)| !is_word(*c)).map_or(text.len(), |(i, _)| at + i);
    let word = text.get(start..end)?.trim_matches(|c| c == '\'' || c == '’');
    (!word.is_empty()).then(|| word.to_owned())
}

#[cfg(test)]
mod tests {
    use super::word_at;

    #[test]
    fn the_word_at_the_cursor() {
        let text = "Mara’s ship, the Gull.";
        assert_eq!(word_at(text, 2).as_deref(), Some("Mara’s"));
        assert_eq!(word_at(text, 0).as_deref(), Some("Mara’s"));
        assert_eq!(word_at(text, "Mara’s ship".len()).as_deref(), Some("ship"), "at its end");
        assert_eq!(word_at(text, "Mara’s ship,".len()), None, "between words");
        assert_eq!(word_at("", 0), None);
    }
}
