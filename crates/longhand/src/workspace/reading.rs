//! Each document in a combined Draft has its own editor, annotations,
//! undo history and saves. Opening a document separately preserves
//! the return position in Draft (docs/spec/editor.md#edit-003).

use gpui_kit::component::button::Button;
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::text::scene_edge;

use super::Workspace;
use super::pane::Pane;
use crate::binder::BinderRef;
use crate::editor::{TEXT_PADDING, prose_column_width, prose_font, prose_size};
use crate::manuscript::ManuscriptDoc;
use crate::manuscript::reading::blocks::{self, BlockKind};
use crate::story::toolbar::header;

actions!(workspace, [ContinueReading, EditPreviousScene, EditNextScene]);

impl Workspace {
    pub(super) fn reading_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(Self::on_continue_reading))
            .on_action(cx.listener(Self::on_reading_mode))
            .on_action(cx.listener(|this, _: &EditPreviousScene, window, cx| this.edit_adjacent(false, window, cx)))
            .on_action(cx.listener(|this, _: &EditNextScene, window, cx| this.edit_adjacent(true, window, cx)))
    }

    /// Mount inline editors for every child in `view` when it's small
    /// enough to keep all children immediately editable on open.
    pub(super) fn mount_reading_editors(
        &mut self,
        view: &Entity<crate::manuscript::reading::ReadingView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !view.read(cx).should_mount_all() {
            return;
        }
        let ids = view.read(cx).unmounted_scene_ids();
        for id in ids {
            self.mount_inline_editor(view, &id, None, window, cx);
        }
    }

    /// Mount the document's editor inside Draft, optionally focusing it at `focus_at`.
    pub(super) fn mount_inline_editor(
        &mut self,
        view: &Entity<crate::manuscript::reading::ReadingView>,
        document_id: &Slug,
        focus_at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use std::rc::Rc;
        use crate::editor::{ProseKind, ProseEditor, ProseEditorEvent};

        let Some(document) = self.project.document(document_id) else { return };
        let links = self.links(None);
        let annotations = self.project.annotations(document_id);
        let checker = self.scene_checker(document_id);
        let has_languages = self.language_field().is_some();
        let passages = self.project.document_passages(document_id);
        let issue_cards = Rc::new(self.issue_cards(&passages));
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
        let workspace = cx.weak_entity();
        let editor = cx.new(|cx| {
            ProseEditor::new_with(document.prose(), ProseKind::Formatted, window, cx, |editor, window, cx| {
                editor.set_inline(true);
                editor.drafting = Some((workspace, cx.entity_id()));
                editor.set_placeholder("Write…", window, cx);
                editor.share_palette(self.palette.clone(), cx);
                editor.set_styles(&styles, cx);
                editor.set_project_root(Some(self.project.root().to_owned()), cx);
                editor.set_links(Some(links), cx);
                editor.set_annotations(annotations, cx);
                editor.set_issues(passages, issue_cards, cx);
                editor.set_has_languages(has_languages);
                editor.set_checker(checker, cx);
            })
        });
        let doc=longhand_core::review::Document::Scene(document_id.clone());
        let ws_sub = cx.subscribe_in(&editor, window, move |this, editor, event: &ProseEditorEvent, window, cx| {
            if event.is_request() {
                this.lead_from(editor.entity_id(), window, cx);
            }
            match event {
                ProseEditorEvent::OpenEntity { id, to_side } => this.open_linked(id, *to_side, window, cx),
                ProseEditorEvent::Review(mark)=>this.review_mark(mark,window,cx),
                ProseEditorEvent::Issue(request) => this.on_issue_request(request, window, cx),
                ProseEditorEvent::Create(create) => this.create_for(create, window, cx),
                ProseEditorEvent::AddAlias(id, name) => this.add_alias(id, name, window, cx),
                ProseEditorEvent::AddToDictionary(word) => this.add_to_dictionary(word, cx),
                ProseEditorEvent::AddToLanguageLexicon(word) => {
                    this.add_word_to_language_lexicon(word, window, cx)
                }
                ProseEditorEvent::IgnoreHere { issue, quote, revision } => this.ignore_here(doc.clone(), issue, quote, revision, cx),
                ProseEditorEvent::IgnoreDiagnostic { rule, text } => this.ignore_diagnostic(rule, text, cx),
                ProseEditorEvent::DiagnosticsChanged => {this.review_dirty=true;cx.notify();}
                ProseEditorEvent::AnnotationsChanged => this.editor_annotations_changed(window, cx),
                ProseEditorEvent::Changed => this.invalidate_checks(&doc,cx),
                ProseEditorEvent::SelectionChanged => cx.notify(),
                ProseEditorEvent::TitleChanged(_)
                | ProseEditorEvent::Focused
                | ProseEditorEvent::HeightChanged
                | ProseEditorEvent::BoundaryUp
                | ProseEditorEvent::BoundaryDown => {}
            }
        });
        cx.subscribe_in(&editor, window, |this, _, event: &crate::editor::draft::StyleEdit, window, cx| {
            if this.project.manifest.styles.get(&event.id) != event.before.as_ref() {
                return this.report("The style changed elsewhere. Kept the newer definition.".into(), cx);
            }
            match this.project.update_style(&event.id, event.after.clone()) {
                Err(e) => this.report_error(e, cx),
                Ok(()) => {
                    this.refresh_styles(cx);
                    this.schedule_save(window, cx);
                }
            }
        })
        .detach();
        cx.subscribe_in(&editor, window, |this, editor, event: &crate::editor::draft::Request, window, cx| {
            this.lead_from(editor.entity_id(), window, cx);
            this.draft_dialog(editor.clone(), event.0, window, cx);
        })
        .detach();
        view.update(cx, |v, cx| v.mount_editor(document_id, editor, ws_sub, focus_at, window, cx));
    }

    /// Save every modified inline child editor inside `view` back to its file.
    pub(super) fn save_reading_editors(
        &mut self,
        view: &Entity<crate::manuscript::reading::ReadingView>,
        cx: &mut Context<Self>,
    ) -> Result<(), super::save::SaveError> {
        let dirty = view.read(cx).dirty_editors();
        if dirty.is_empty() {
            return Ok(());
        }
        let mut binder_dirty = false;
        for (id, editor) in dirty {
            binder_dirty |= self.save_checked_editor(&id, &editor, cx)?;
            // A later child can fail. Retry only the unfinished children.
            view.update(cx, |view, cx| view.mark_saved(&id, editor.read(cx).text_str()));
        }
        self.refresh_after_prose_save(binder_dirty, cx);
        Ok(())
    }

    pub(super) fn edit_while_reading(&mut self, document_id: &Slug, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.pane.reading.clone().or_else(|| self.pane.target().cloned());
        let beside = self.is_beside(&BinderRef::Document(document_id.clone()));
        self.open_document_at(document_id, at, window, cx);
        // If the document is already open beside Draft, both stay visible.
        if !beside && self.open_document_id() == Some(document_id) {
            self.pane.reading = page;
            cx.notify();
        }
    }

    fn on_continue_reading(&mut self, _: &ContinueReading, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.pane.reading.clone() else {
            return self.report("Open a scene from Draft first.".into(), cx);
        };
        let (Some(id), Some(editor)) = (self.open_document_id().cloned(), self.annotated_editor(cx)) else { return };
        let cursor = editor.read(cx).cursor(cx);
        if !self.exists(&page) {
            self.pane.reading = None;
            return self.report("The section you were reading is gone.".into(), cx);
        }
        self.open_item(page, true, window, cx);
        if let Some(ManuscriptDoc::Reading(view)) = self.manuscript() {
            view.update(cx, |view, cx| view.continue_at(&id, cursor, cx));
        }
    }

    pub(super) fn adjacent<'a>(&'a self, pane: &Pane) -> Option<(Option<&'a Slug>, Option<&'a Slug>)> {
        let document_id = pane.open.as_ref()?.document_id()?;
        let order = &self.project.structure;
        let sections = if let BinderRef::Section(id) = pane.reading.as_ref()? {
            order.sections.get(order.subtree(id)?)?
        } else {
            order.sections.as_slice()
        };
        let (before, after) = longhand_core::neighbours(sections.iter().flat_map(|section| &section.scenes), document_id);
        let book = self.project.document_manuscript(document_id);
        let same_book = |id: &&Slug| self.project.document_manuscript(id) == book;
        Some((before.filter(same_book), after.filter(same_book)))
    }

    pub(super) fn edit_adjacent(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane.reading.is_none() {
            return self.report("Open a scene from Draft first.".into(), cx);
        }
        let adjacent = self.adjacent(&self.pane).and_then(|(before, after)| if next { after } else { before });
        let Some(id) = adjacent.cloned() else {
            let message = if next { "No next scene." } else { "No previous scene." };
            return self.report(message.into(), cx);
        };
        let Some(document) = self.project.document(&id) else { return };
        let at = scene_edge(document.prose(), next).map_or(0, |range| if next { range.start } else { range.end });
        self.edit_while_reading(&id, at, window, cx);
    }

    pub(super) fn reading_context(
        &self, pane: &Pane, editor: AnyElement, window: &Window, cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(page) = &pane.reading else { return editor };
        let width = prose_column_width(self.in_focus_mode(), window, cx);
        let (before, after) = self.adjacent(pane).unwrap_or_default();
        let title = if let BinderRef::Section(_) = page {
            self.title_of(page).unwrap_or_default()
        } else {
            self.project.title().to_owned()
        };
        let header = header(cx)
            .items_center()
            .child(div().text_sm().flex_1().min_w_0().truncate().child(title))
            .child(
                div().debug_selector(|| "continue-reading".into()).child(
                    Button::new("continue-reading")
                        .outline()
                        .small()
                        .label("Return to Draft")
                        .tooltip(crate::keys::tooltip("Return to the paragraph you edited", &ContinueReading, cx))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.on_continue_reading(&ContinueReading, window, cx)),
                        ),
                ),
            );
        v_flex()
            .size_full()
            .child(header)
            .children(before.and_then(|id| self.adjoining_paragraph(id, false, width, cx)))
            .child(div().flex_1().min_h_0().child(editor))
            .children(after.and_then(|id| self.adjoining_paragraph(id, true, width, cx)))
            .into_any_element()
    }

    /// Clip a long paragraph at the far edge, away from the transition.
    fn adjoining_paragraph(&self, id: &Slug, next: bool, width: Pixels, cx: &mut Context<Self>) -> Option<AnyElement> {
        let document = self.project.document(id)?;
        let line = scene_edge(document.prose(), next).and_then(|range| document.prose().get(range));
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
        let block = blocks::formatted(line.unwrap_or_default(), &styles).pop();
        let label = if next { "reading-next" } else { "reading-previous" };
        let tip = if next { "Edit opening" } else { "Edit ending" };
        let (size, height) = prose_size(cx);
        let text = match block {
            Some(block) if block.kind == BlockKind::SceneBreak => StyledText::new("⁂"),
            Some(block) => block.styled(cx),
            None => StyledText::new(document.meta().title.clone()),
        };
        let paragraph = v_flex()
            .id(label)
            .debug_selector(move || label.into())
            .flex_none()
            .relative()
            .w_full()
            .items_center()
            .cursor_pointer()
            .tooltip(crate::keys::tip(format!("{tip} · {}", document.meta().title)))
            .text_color(crate::theme::document::theme(cx).muted_foreground)
            .hover(|s| s.text_color(crate::theme::document::theme(cx).foreground))
            .child(crate::page::writing_page(width, cx))
            .child(
                v_flex()
                    .w_full()
                    .max_w(width)
                    .px(px(TEXT_PADDING))
                    .my_2()
                    .max_h(size * height * 2.)
                    .overflow_hidden()
                    .when(!next, |this| this.justify_end())
                    .font_family(prose_font(cx))
                    .text_size(size)
                    .line_height(relative(height))
                    .child(div().flex_none().child(text)),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.edit_adjacent(next, window, cx)));
        Some(paragraph.into_any_element())
    }
}
