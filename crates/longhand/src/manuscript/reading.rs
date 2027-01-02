//! Combined Draft (`docs/design/ui/views/manuscript.md#reading`) shows a
//! folder or the manuscript root as one page. The workspace supplies one
//! editor per document so edits, undo and saves stay with each file
//! (docs/spec/editor.md#edit-002).

pub mod blocks;
mod draft;
mod edit;
mod render;

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::{Project, Slug};

use self::blocks::Block;
use super::{MoveDown, MoveFirst, MoveLast, MovePageDown, MovePageUp, MoveUp, NextScene, OpenSelected, PreviousScene};
use crate::editor::ProseEditor;
use crate::story::StoryEvent;

pub const CONTEXT: &str = "ReadingPage";

/// How far a line's scroll moves.
const LINE: f32 = 56.;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    /// A heading from the manuscript structure, with its nesting depth.
    Section { title: SharedString, depth: usize, style: Option<longhand_core::draft::Properties> },
    /// A document's title.
    DocumentTitle { document: usize, marker: Option<SharedString> },
    /// A paragraph of a document (used when not mounted as an inline editor).
    Text { document: usize, block: usize },
    /// A live inline `ProseEditor` for editing the child directly on the page.
    Editor { document: usize },
}

impl Row {
    /// The document it is part of, as an index.
    fn document(&self) -> Option<usize> {
        match self {
            Self::Section { .. } => None,
            Self::DocumentTitle { document, .. } | Self::Text { document, .. } | Self::Editor { document } => Some(*document),
        }
    }
}

struct DraftDocument {
    book: Option<Slug>,
    id: Slug,
    title: SharedString,
    prose: String,
    words: usize,
    blocks: Rc<Vec<Block>>,
    /// Subtle title/break shown above this child (omitted when its own section
    /// heading already printed its title, e.g. `Story` in `Anthology › Story`).
    show_title: bool,
    marker: Option<SharedString>,
    /// Optional section heading rows that immediately precede this child.
    headings: Vec<(SharedString, usize, Option<longhand_core::draft::Properties>)>,
    editor: Option<Entity<ProseEditor>>,
    dirty: bool,
    _subs: Vec<Subscription>,
}

pub struct ReadingView {
    focus: FocusHandle,
    highlighter: Entity<bool>,
    /// The current folder, or the manuscript root if absent.
    section: Option<Slug>,
    documents: Vec<DraftDocument>,
    /// Heading rows with no document after them, as in an empty folder.
    trailing_headings: Vec<(SharedString, usize, Option<longhand_core::draft::Properties>)>,
    /// Direct child offered in the header or empty view.
    new_child: Option<(Slug, String)>,
    selection: Option<edit::Selection>,
    styles: longhand_core::draft::Styles,
    rows: Vec<Row>,
    starts: Vec<(usize, usize)>,
    text_rows: navigation::TextRows,
    scroll_visit: u64,
    list: ListState,
    current_document: Option<Slug>,
    focus_mode: bool,
    /// A focus or config change can rewrap paragraphs without resizing the pane.
    column: Pixels,
    prose_metrics: (f32, f32),
    typewriter_pad: Option<Pixels>,
}

impl EventEmitter<StoryEvent> for ReadingView {}

impl ReadingView {
    pub fn new(project: &Project, section: Option<Slug>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            highlighter: Self::new_highlighter(cx),
            focus: cx.focus_handle(),
            section,
            documents: Vec::new(),
            trailing_headings: Vec::new(),
            new_child: None,
            selection: None,
            styles: Default::default(),
            rows: Vec::new(),
            starts: Vec::new(),
            text_rows: Default::default(),
            scroll_visit: 0,
            list: ListState::new(0, ListAlignment::Top, px(800.)),
            current_document: None,
            focus_mode: false,
            column: px(0.),
            prose_metrics: (0., 0.),
            typewriter_pad: None,
        };
        this.load(project);
        let view = cx.entity().downgrade();
        this.list.set_scroll_handler(move |_, _, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |_, cx| cx.notify());
            }
        });
        this
    }

    pub fn set_focus_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.focus_mode != on {
            self.focus_mode = on;
            for document in &self.documents {
                if let Some(editor) = &document.editor {
                    editor.update(cx, |ed, cx| ed.set_focus_mode(on, cx));
                }
            }
            cx.notify();
        }
    }

    /// Update the current folder's ID.
    pub fn set_section(&mut self, section: Slug) {
        self.section = Some(section);
    }

    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        // A refresh must not unmount the last copy of unsaved prose (docs/spec/persistence.md#save-019).
        if self.documents.iter().any(|s| s.dirty && project.document(&s.id).is_none()) {
            return;
        }
        let was = self.rows.get(top.item_ix).cloned();
        let document = was.as_ref().and_then(Row::document).and_then(|ix| self.documents.get(ix)).map(|document| document.id.clone());
        let before = std::mem::take(&mut self.rows);
        self.load(project);
        // The same paragraph or editor at the top, if it is still there.
        if before != self.rows {
            let now = document.and_then(|id| self.documents.iter().position(|document| document.id == id));
            let row = match (was, now) {
                (Some(Row::Editor { .. }), Some(document)) => self.row_of_editor(document),
                (Some(Row::Text { block, .. }), Some(document)) => self.row_of(document, Some(block)),
                (Some(Row::DocumentTitle { .. }), Some(document)) => self.row_of(document, None),
                (Some(Row::Section { .. } | Row::Text { .. } | Row::DocumentTitle { .. } | Row::Editor { .. }) | None, _) => None,
            };
            let item_ix = row.unwrap_or_else(|| top.item_ix.min(self.rows.len().saturating_sub(1)));
            self.list.reset(self.rows.len());
            self.list.scroll_to(ListOffset { item_ix, offset_in_item: top.offset_in_item });
        } else {
            self.list.remeasure();
        }
        cx.notify();
    }

    /// The row of a document's paragraph, editor, or title.
    fn row_of(&self, document: usize, block: Option<usize>) -> Option<usize> {
        let title = self.rows.iter().position(|row| matches!(row, Row::DocumentTitle { document: ix, .. } if *ix == document));
        let editor = self.row_of_editor(document);
        let wanted = block.map(|block| Row::Text { document, block });
        wanted.and_then(|wanted| self.rows.iter().position(|row| *row == wanted)).or(title).or(editor)
    }

    /// Scroll to a document, unless some of it is on the page.
    pub fn reveal(&mut self, document: &Slug, cx: &mut Context<Self>) {
        let Some(ix) = self.documents.iter().position(|s| s.id == *document) else { return };
        let page = self.list.viewport_bounds();
        let seen = |row: usize| self.list.bounds_for_item(row).is_some_and(|b| b.intersects(&page));
        let on_page = self.rows.iter().enumerate().any(|(row, r)| r.document() == Some(ix) && seen(row));
        if let Some(row) = self.row_of(ix, None).filter(|_| !on_page) {
            // Include the headings immediately before the document.
            let above = self.rows.iter().take(row).rev().take_while(|r| matches!(r, Row::Section { .. })).count();
            self.scroll_to_row(row - above, cx);
        }
    }

    fn scroll_to_row(&mut self, item_ix: usize, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset { item_ix, offset_in_item: px(0.) });
        cx.notify();
    }

    /// Keep the page still if the edited paragraph is already visible.
    /// A long edit or a jump to the adjoining document may have left it behind.
    pub fn continue_at(&mut self, id: &Slug, cursor: usize, cx: &mut Context<Self>) {
        let Some(ix) = self.documents.iter().position(|s| s.id == *id) else { return };
        let Some(document) = self.documents.get(ix) else { return };
        let block = document.blocks.partition_point(|block| block.start <= cursor).checked_sub(1);
        let Some(row) = self.row_of(ix, block) else { return };
        let page = self.list.viewport_bounds();
        if !self.list.bounds_for_item(row).is_some_and(|b| b.intersects(&page)) {
            self.scroll_to_row(row, cx);
        }
    }

    fn load(&mut self, project: &Project) {
        let mut kept: BTreeMap<Slug, DraftDocument> = self.documents.drain(..).map(|document| (document.id.clone(), document)).collect();
        let styles = longhand_core::draft::effective_styles(&project.manifest.styles);
        if self.styles != styles {
            self.styles = styles;
            for document in kept.values_mut() {
                document.blocks = Rc::new(blocks::formatted(&document.prose, &self.styles));
            }
        }
        let structure = &project.structure;
        let levels = project.levels();
        let range = match &self.section {
            Some(id) => structure.subtree(id).unwrap_or_default(),
            None => 0..structure.sections.len(),
        };
        let read: Vec<_> =
            structure.sections.iter().zip(structure.depths()).skip(range.start).take(range.len()).collect();
        let outermost = read.first().map_or(0, |(_, depth)| *depth);
        // A folder outside all manuscripts is a place to start another
        // work. A loose document there would be excluded from every export.
        use longhand_core::structure::SectionRole;
        let outer = project.parent_role(self.section.as_ref());
        let child = if outer == SectionRole::Plain {
            Some((SectionRole::Manuscript.field_id(false), "manuscript".to_owned()))
        } else {
            outer.additions().find(|(_, file, _)| *file)
                .map(|(role, _, name)| (role.field_id(true), name.to_lowercase()))
        };
        let child = child.map(|(level, mut name)| {
            let immediate = matches!(level.as_str(), "scene" | "document")
                && self.section.as_ref().is_some_and(|id| super::single_scene_template(project, id));
            if !immediate {
                name.push('…');
            }
            (level, name)
        });
        self.new_child = child;
        let mut pending_headings = Vec::new();
        let mut written = false;
        let mut started_scenes = std::collections::HashSet::new();
        let mut scene_folders = std::collections::HashMap::new();
        let mut scene = self.section.as_ref().and_then(|id| structure.ancestors(id)
            .into_iter().rev().find(|s| s.effective_hint(levels) == Some(longhand_core::structure::CollationHint::Scene)));
        let mut active = self.section.as_ref().and_then(|id| structure.ancestors(id)
            .into_iter().rev().find(|s| s.is_chapter(levels))).map(|s| (0, s));
        for (section, depth) in read {
            let hint = section.effective_hint(levels);
            if depth > outermost || self.section.is_none() {
                scene = section.parent.as_ref().and_then(|id| scene_folders.get(id).copied());
            }
            if hint == Some(longhand_core::structure::CollationHint::Scene) && !section.is_file(levels) {
                scene = Some(section);
            }
            if let Some(folder) = scene {
                scene_folders.insert(&section.id, folder);
            }
            if active.is_some_and(|(d, _)| d >= depth) {
                active = None;
                written = false;
            }
            let chapter = section.is_chapter(levels);
            if chapter {
                active = Some((depth, section));
            }
            let heading = section.prints_heading(levels) || section.is_manuscript(levels);
            let leaf_prints_heading = section.is_file(levels) && heading;
            if heading {
                written = false;
                let first = structure
                    .documents_in(&section.id)
                    .find(|id| project.document(id).is_some_and(|s| !s.prose().trim().is_empty()));
                let opening = chapter.then(|| project.chapter_opening(section, first, true)).flatten();
                let title = opening.as_ref().map_or(&section.title, |o| &o.text);
                let style = opening.as_ref().and_then(|o| o.style()).cloned();
                pending_headings.push((title.clone().into(), depth - outermost, style));
            }
            if section.scenes.is_empty() {
                continue;
            }
            let chapter_sec = active.map_or(section, |(_, s)| s);
            let book = project.manuscript_of(&chapter_sec.id).map(|s| &s.id);
            let template = project.chapter_template(chapter_sec);
            for id in &section.scenes {
                let Some(document) = project.document(id) else { continue };
                let old = kept.remove(id);
                let (prose, words, blocks, editor, dirty, subs) = match old {
                    Some(old) if old.dirty => (old.prose, old.words, old.blocks, old.editor, true, old._subs),
                    Some(old) if old.prose == document.prose() => {
                        let w = if old.editor.is_some() { old.words } else { project.document_word_count(id) };
                        (old.prose, w, old.blocks, old.editor, false, old._subs)
                    }
                    // A cached Draft can miss a replacement made elsewhere.
                    // Rebuild the clean editor from the revised document on return
                    // (docs/spec/editor.md#edit-005). Keep dirty editors above.
                    Some(_) | None => {
                        let blocks = Rc::new(blocks::formatted(document.prose(), &self.styles));
                        (document.prose().to_owned(), project.document_word_count(id), blocks, None, false, Vec::new())
                    }
                };
                let first = !blocks.is_empty() && scene.is_some_and(|s| started_scenes.insert(&s.id));
                let continued = hint == Some(longhand_core::structure::CollationHint::Section) && !first;
                let marker = (written && !blocks.is_empty() && !leaf_prints_heading
                    && (!continued || document.meta().visible_break)).then(|| {
                    project
                        .scene_marker(template, book, document.meta())
                        .unwrap_or_else(|| project.project_marker())
                        .to_owned()
                        .into()
                });
                written |= !blocks.is_empty();
                let title = document.meta().title.clone().into();
                self.documents.push(DraftDocument {
                    book: book.cloned(),
                    id: id.clone(),
                    title,
                    prose,
                    words,
                    blocks,
                    show_title: !leaf_prints_heading,
                    marker,
                    headings: std::mem::take(&mut pending_headings),
                    editor,
                    dirty,
                    _subs: subs,
                });
            }
        }
        self.trailing_headings = pending_headings;
        self.rebuild_rows();
        if self.list.item_count() != self.rows.len() {
            self.list.reset(self.rows.len());
        }
    }

    pub(super) fn rebuild_rows(&mut self) {
        self.rows.clear();
        self.starts.clear();
        for (ix, document) in self.documents.iter().enumerate() {
            for (title, depth, style) in &document.headings {
                self.rows.push(Row::Section { title: title.clone(), depth: *depth, style: style.clone() });
            }
            self.starts.push((self.rows.len(), ix));
            if document.show_title {
                self.rows.push(Row::DocumentTitle { document: ix, marker: document.marker.clone() });
            }
            if document.editor.is_some() {
                self.rows.push(Row::Editor { document: ix });
            } else {
                self.rows.extend((0..document.blocks.len()).map(|block| Row::Text { document: ix, block }));
            }
        }
        for (title, depth, style) in &self.trailing_headings {
            self.rows.push(Row::Section { title: title.clone(), depth: *depth, style: style.clone() });
        }
    }

    // ---- Moving through it ------------------------------------------------------------

    fn scroll(&self, by: f32, cx: &mut Context<Self>) {
        self.list.scroll_by(px(by));
        cx.notify();
    }

    /// Most of a page, so that the last lines are still there.
    fn page(&self) -> f32 {
        (self.list.viewport_bounds().size.height.as_f32() * 0.9).max(LINE)
    }

    /// Find document starts in the combined view, including untitled documents.
    fn document_starts(&self) -> impl DoubleEndedIterator<Item = (usize, usize)> + '_ {
        self.rows.iter().enumerate().filter_map(|(row, item)| match item {
            Row::DocumentTitle { document, .. } => Some((row, *document)),
            Row::Editor { document } | Row::Text { document, block: 0 }
                if self.documents.get(*document).is_some_and(|s| !s.show_title) => Some((row, *document)),
            Row::Section { .. } | Row::Text { .. } | Row::Editor { .. } => None,
        })
    }

    /// Stay in the same book even when Draft spans several manuscripts
    /// (docs/spec/editor.md#edit-003).
    fn document_neighbours(&self, id: &Slug) -> (Option<usize>, Option<usize>) {
        let Some(current) = self.documents.iter().find(|s| &s.id == id) else { return (None, None) };
        let mut previous = None;
        let mut starts = self.document_starts().filter(|(_, ix)| self.documents.get(*ix).is_some_and(|s| s.book == current.book));
        while let Some((row, ix)) = starts.next() {
            if self.documents.get(ix).is_some_and(|s| &s.id == id) {
                return (previous, starts.next().map(|(row, _)| row));
            }
            previous = Some(row);
        }
        (None, None)
    }

    /// Move to the next document or back to the current or previous document start.
    fn step_document(&mut self, forward: bool, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        let current = self.document_starts().rfind(|(row, _)| *row <= top.item_ix);
        let at = if let Some((row, ix)) = current && let Some(document) = self.documents.get(ix) {
            if !forward && (row < top.item_ix || top.offset_in_item > px(0.)) {
                Some(row)
            } else {
                let (before, after) = self.document_neighbours(&document.id);
                if forward { after } else { before }
            }
        } else if forward {
            self.document_starts().next().map(|(row, _)| row)
        } else {
            Some(0)
        };
        if let Some(row) = at {
            self.scroll_to_row(row, cx);
        }
    }

    /// Open a document at a place in it.
    fn open(&self, document: usize, at: usize, cx: &mut Context<Self>) {
        if let Some(document) = self.documents.get(document) {
            cx.emit(StoryEvent::OpenDocument { scene: document.id.clone(), at });
        }
    }

    /// Open the document at the top of the page, at the paragraph there.
    fn open_top(&self, cx: &mut Context<Self>) {
        use longhand_core::num::LossyFrom as _;
        let top = self.list.logical_scroll_top();
        let Some(row) = self.rows.iter().skip(top.item_ix).find(|row| row.document().is_some()) else { return };
        match row {
            Row::Text { document, block } => {
                let blocks = self.documents.get(*document).map(|document| document.blocks.clone());
                let at = blocks.and_then(|blocks| blocks.get(*block).map(|block| block.source(0)));
                self.open(*document, at.unwrap_or(0), cx);
            }
            Row::Editor { document } => {
                let at = self.documents.get(*document).map_or(0, |s| {
                    if let Some(editor) = &s.editor
                        && self.active_document() == Some(&s.id)
                    {
                        return editor.read(cx).cursor(cx);
                    }
                    let scrolled = f32::from(top.offset_in_item);
                    let total = self.list.bounds_for_item(top.item_ix).map_or(0., |b| f32::from(b.size.height));
                    if scrolled > 0. && total > 0. && !s.blocks.is_empty() {
                        let frac = (scrolled / total).clamp(0., 1.);
                        let idx = usize::lossy_from(frac * f32::lossy_from(s.blocks.len()))
                            .min(s.blocks.len().saturating_sub(1));
                        s.blocks.get(idx).map_or(0, |b| b.source(0))
                    } else {
                        0
                    }
                });
                self.open(*document, at, cx);
            }
            Row::DocumentTitle { document, .. } => self.open(*document, 0, cx),
            Row::Section { .. } => {}
        }
    }

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &MoveUp, _, cx| this.scroll(-LINE, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.scroll(LINE, cx)))
            .on_action(cx.listener(|this, _: &MovePageUp, _, cx| this.scroll(-this.page(), cx)))
            .on_action(cx.listener(|this, _: &MovePageDown, _, cx| this.scroll(this.page(), cx)))
            .on_action(cx.listener(|this, _: &MoveFirst, _, cx| this.scroll_to_row(0, cx)))
            .on_action(cx.listener(|this, _: &MoveLast, _, cx| {
                this.list.scroll_to_end();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NextScene, _, cx| this.step_document(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousScene, _, cx| this.step_document(false, cx)))
            .on_action(cx.listener(|this, _: &OpenSelected, _, cx| this.open_top(cx)))
    }
}

impl Focusable for ReadingView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

#[cfg(test)]
mod tests;
mod navigation;
