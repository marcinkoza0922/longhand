//! Find in Project in the workspace (`docs/design/editor/find-replace.md`):
//! the commands, running searches over the project and the open document's
//! unsaved text, and opening a match. Replacing is in `replace`.

use gpui_kit::*;
use longhand_core::note::NotePath;
use longhand_core::search::{Corpus, Doc as SearchDoc, DocRef, Field, SearchIn};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use crate::search_panel::{SEARCH_DELAY, SearchEvent, SearchPanel};
use crate::story::AnyRecord;
use crate::ui_state::SearchUiState;

actions!(
    workspace,
    [
        /// Search in the current file using the bottom Search tab.
        Find,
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
        let (options, areas, show_replace, entire_project) =
            (restored.options, restored.areas, restored.show_replace, restored.entire_project);
        let panel = cx.new(|cx| SearchPanel::new(options, areas, show_replace, entire_project, window, cx));
        Self { panel, scheduled: None }
    }

    /// What the UI state keeps: the options, areas and toggles.
    pub(super) fn ui_state(&self, cx: &App) -> SearchUiState {
        let panel = self.panel.read(cx);
        SearchUiState {
            options: panel.options(),
            areas: panel.areas(),
            show_replace: panel.show_replace(),
            entire_project: panel.entire_project(),
        }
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
        div.on_action(cx.listener(Self::on_find))
            .on_action(cx.listener(Self::on_find_in_project))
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
        let (compiled, areas, entire_project) = {
            let panel = panel.read(cx);
            (panel.compiled(cx), panel.areas(), panel.entire_project())
        };
        match compiled {
            Ok(Some(query)) => {
                let corpus = self.search_corpus(areas, entire_project, cx);
                panel.update(cx, |panel, cx| panel.run(corpus, query, cx));
            }
            Ok(None) => panel.update(cx, |panel, cx| panel.clear(None, cx)),
            Err(why) => panel.update(cx, |panel, cx| panel.clear(Some(why), cx)),
        }
    }

    /// The open document as a search [`SearchDoc`], reflecting unsaved edits.
    pub(super) fn open_search_doc(&self, cx: &App) -> Option<SearchDoc> {
        let open = self.pane.open.as_ref()?;
        match (&open.target, &open.doc) {
            (BinderRef::Scene(id), Doc::Scene(editor)) => {
                let title = self
                    .project
                    .scene(id)
                    .map(|s| s.meta().title.clone())
                    .unwrap_or_else(|| id.to_string());
                let group = self
                    .project
                    .chapter_places()
                    .get(id)
                    .map(|c| c.section.title.clone())
                    .unwrap_or_else(|| "Unplaced scenes".into());
                Some(SearchDoc {
                    protected_end: 0,
                    target: DocRef::Scene(id.clone()),
                    title: title.clone(),
                    group,
                    fields: vec![(Field::Title, title), (Field::Prose, editor.read(cx).text(cx))],
                })
            }
            (_, Doc::Entity(sheet)) => {
                let sheet = sheet.read(cx);
                Some(SearchDoc::entity(&self.project, &sheet.meta(cx), &sheet.prose(cx)))
            }
            (BinderRef::Note(path), Doc::Note(note)) => {
                let (fields, prose) = note.content(cx);
                let mut doc = SearchDoc::note(&self.project, path, fields.as_ref(), &prose);
                if let super::doc::NoteDoc::Text(editor) = note {
                    let body = editor.read(cx);
                    if body.repairing_page {
                        doc.protected_end = longhand_core::note::web::repair_header_end(&prose);
                    } else {
                        doc = doc.with_bookmark(body.page_base.as_ref().and_then(|base| base.bookmark()));
                    }
                }
                Some(doc)
            }
            (_, Doc::Record(sheet)) => Some(match sheet.read(cx).record(cx) {
                AnyRecord::Event(event) => SearchDoc::event(&event),
                AnyRecord::Fact(fact) => SearchDoc::fact(&fact),
                AnyRecord::Thread(thread) => SearchDoc::thread(&thread),
            }),
            _ => None,
        }
    }

    /// The documents in `areas` (or just the open file if `!entire_project`),
    /// with the open one as it is in the editor.
    pub(super) fn search_corpus(&mut self, areas: SearchIn, entire_project: bool, cx: &mut Context<Self>) -> Corpus {
        if !entire_project {
            return Corpus { docs: self.open_search_doc(cx).into_iter().collect() };
        }
        let mut corpus = Corpus::build_in(&self.project, areas);
        let beside = self.in_other_pane(cx, |ws, cx| ws.open_search_doc(cx)).flatten();
        for doc in self.open_search_doc(cx).into_iter().chain(beside) {
            corpus.replace_doc(doc);
        }
        corpus
    }

    fn on_find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        self.open_search(false, false, window, cx);
    }

    fn on_find_in_project(&mut self, _: &FindInProject, window: &mut Window, cx: &mut Context<Self>) {
        self.open_search(false, true, window, cx);
    }

    fn on_replace_in_project(&mut self, _: &ReplaceInProject, window: &mut Window, cx: &mut Context<Self>) {
        self.open_search(true, true, window, cx);
    }

    /// Show the Search tab with the selection (or the word at the cursor)
    /// in its query, and the keyboard in the query field, or in the
    /// replacement field for Replace in Project.
    pub(super) fn open_search(
        &mut self,
        replace: bool,
        entire_project: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seed = self.search_seed(cx);
        self.show_bottom_panel_at(Tab::Search, window, cx);
        let panel = self.search.panel.clone();
        panel.update(cx, |panel, cx| {
            panel.set_entire_project(entire_project, window, cx);
            panel.set_show_replace(replace, cx);
            if entire_project && !replace && panel.areas() == SearchIn::default() {
                panel.set_areas(SearchIn { research: true, ..panel.areas() }, cx);
            }
        });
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
            None => self.report("No search results: use Find in project first.".into(), cx),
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
        let results = self.search.panel.read(cx).results().clone();
        let Some((document, hit)) = results.hit(index) else {
            return;
        };
        let field = &hit.field;
        let range = hit.range.clone();
        let item = match &document.doc {
            DocRef::Scene(id) => BinderRef::Scene(id.clone()),
            DocRef::Section(id) => BinderRef::Section(id.clone()),
            DocRef::Entity(id) => BinderRef::Entity(id.clone()),
            DocRef::Event(id) => BinderRef::Event(id.clone()),
            DocRef::Fact(id) => BinderRef::Fact(id.clone()),
            DocRef::Thread(id) => BinderRef::Thread(id.clone()),
            DocRef::Note(path) => match NotePath::page_path(path) {
                Some(path) => BinderRef::Note(path),
                None => return,
            },
            DocRef::NoteFolder(path) => {
                if let Some(folder) = NotePath::page_path(path) {
                    self.select_in_binder(&BinderRef::folder(folder), cx);
                }
                if keep_panel {
                    self.bottom_panel.update(cx, |panel, cx| panel.focus(window, cx));
                }
                return;
            }
        };
        if !self.exists(&item) {
            self.search_changed(cx);
            return self.report("That document is gone.".into(), cx);
        }
        if let Field::Web(web) = field {
            let BinderRef::Note(path) = &item else { return };
            if !self.current_web_hit(path, document, hit, cx) {
                self.refresh_from_disk(window, cx);
                self.run_search(cx);
                return self.report("That match changed. Searching again.".into(), cx);
            }
            if !self.is_open(&item) && !self.is_beside(&item) {
                let retry = results.clone();
                if !self.may_open(move |ws, window, cx| {
                    if ws.search.panel.read(cx).results().hit(index) == retry.hit(index) {
                        ws.open_search_hit(index, keep_panel, window, cx);
                    }
                }, window, cx) {
                    return;
                }
            }
            self.open_item(item.clone(), false, window, cx);
            if !self.is_open(&item) || self.reveal_web_match(web, range, &document.web_fields, window, cx).is_none() {
                self.run_search(cx);
                return self.report("That match changed. Searching again.".into(), cx);
            }
            self.pane.places.visited();
            if keep_panel {
                self.search.panel.update(cx, |panel, cx| panel.focus_results(window, cx));
            }
            return;
        }
        self.leave_place(cx);
        self.open_item(item.clone(), !keep_panel, window, cx);
        if !self.is_open(&item) {
            // The open document has edits that can't be saved: it asks.
            return;
        }
        self.clear_source_match(cx);
        if *field == Field::Prose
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

    /// Check the entire saved snapshot before leaving the current draft.
    /// A matching string at the same offset alone cannot identify a capture.
    fn current_web_hit(
        &self,
        path: &NotePath,
        document: &longhand_core::search::DocHits,
        hit: &longhand_core::search::Hit,
        cx: &App,
    ) -> bool {
        let panel = self.search.panel.read(cx);
        let in_scope = if panel.entire_project() {
            match path.section() {
                longhand_core::items::Section::Notes => panel.areas().notes,
                longhand_core::items::Section::Research => panel.areas().research,
            }
        } else {
            self.open_note_path() == Some(path)
        };
        if !in_scope {
            return false;
        }
        let Some(note) = self.project.note(path) else { return false };
        let saved = SearchDoc::note(&self.project, path, None, "").with_bookmark(note.bookmark());
        if !saved.web_fields().eq(&document.web_fields) || self.project.check_note_on_disk(path).is_err() {
            return false;
        }
        let Ok(Some(query)) = panel.compiled(cx) else { return false };
        saved.text(&hit.field).is_some_and(|value| hit.field.matches(&query, value).contains(&hit.range))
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
