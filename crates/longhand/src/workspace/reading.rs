//! Edit one scene between its neighbours in Continuous draft.
//! Keep the reading list parked at its paragraph, and give the scene its
//! usual pane, editor, annotations, undo history and save checks.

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

    /// Mount inline `SceneEditor`s for every child in `view` when it's small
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

    /// Build a fully-wired inline `SceneEditor` for `scene_id` and mount it
    /// inside `view`, optionally focusing it at `focus_at`.
    pub(super) fn mount_inline_editor(
        &mut self,
        view: &Entity<crate::manuscript::reading::ReadingView>,
        scene_id: &Slug,
        focus_at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use std::rc::Rc;
        use crate::editor::{ProseKind, SceneEditor, SceneEditorEvent};

        let Some(scene) = self.project.scene(scene_id) else { return };
        let links = self.links(None);
        let annotations = self.project.annotations(scene_id);
        let checker = self.scene_checker(scene_id);
        let has_languages = self.language_field().is_some();
        let passages = self.project.scene_passages(scene_id);
        let finding_cards = Rc::new(self.finding_cards(&passages));
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
        let editor = cx.new(|cx| {
            SceneEditor::new_with(scene.prose(), ProseKind::Formatted, window, cx, |editor, window, cx| {
                editor.set_inline(true);
                editor.set_placeholder("Write…", window, cx);
                editor.share_palette(self.palette.clone(), cx);
                editor.set_styles(&styles, cx);
                editor.set_project_root(Some(self.project.root().to_owned()), cx);
                editor.set_links(Some(links), cx);
                editor.set_annotations(annotations, cx);
                editor.set_findings(passages, finding_cards, cx);
                editor.set_has_languages(has_languages);
                editor.set_checker(checker, cx);
            })
        });
        let doc=longhand_core::review::Document::Scene(scene_id.clone());
        let ws_sub = cx.subscribe_in(&editor, window, move |this, editor, event: &SceneEditorEvent, window, cx| {
            if event.is_request() {
                this.lead_from(editor.entity_id(), window, cx);
            }
            match event {
                SceneEditorEvent::OpenEntity { id, to_side } => this.open_linked(id, *to_side, window, cx),
                SceneEditorEvent::Review(mark)=>this.review_mark(mark,window,cx),
                SceneEditorEvent::Finding(request) => this.on_finding_request(request, window, cx),
                SceneEditorEvent::Create(create) => this.create_for(create, window, cx),
                SceneEditorEvent::AddAlias(id, name) => this.add_alias(id, name, window, cx),
                SceneEditorEvent::AddToDictionary(word) => this.add_to_dictionary(word, cx),
                SceneEditorEvent::AddToLanguageLexicon(word) => {
                    this.add_word_to_language_lexicon(word, window, cx)
                }
                SceneEditorEvent::IgnoreHere { issue, quote, revision } => this.ignore_here(doc.clone(), issue, quote, revision, cx),
                SceneEditorEvent::IgnoreDiagnostic { rule, text } => this.ignore_diagnostic(rule, text, cx),
                SceneEditorEvent::DiagnosticsChanged => {this.review_dirty=true;cx.notify();}
                SceneEditorEvent::AnnotationsChanged => this.editor_annotations_changed(window, cx),
                SceneEditorEvent::Changed => this.invalidate_checks(&doc,cx),
                SceneEditorEvent::TitleChanged(_)
                | SceneEditorEvent::SelectionChanged
                | SceneEditorEvent::Focused
                | SceneEditorEvent::HeightChanged
                | SceneEditorEvent::BoundaryUp
                | SceneEditorEvent::BoundaryDown => {}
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
        view.update(cx, |v, cx| v.mount_editor(scene_id, editor, ws_sub, focus_at, window, cx));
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
        let mut any_saved = false;
        let mut binder_dirty = false;
        for (id, editor) in dirty {
            let text = editor.read(cx).text_str().to_owned();
            let annotations = editor.read(cx).annotations().clone();
            let passages = editor.read(cx).finding_passages();
            let words_before = self.project.scene_word_count(&id);
            let label = self.project.scene(&id).map(crate::scene_title::label);
            self.project
                .save_scene_prose(&id, &text)
                .and_then(|()| self.project.set_annotations(&id, annotations.clone()))
                .and_then(|()| self.project.save_passages(&id, passages))
                .map_err(super::save::SaveError::from)?;
            let words_after = self.project.scene_word_count(&id);
            let saved = self.project.annotations(&id);
            if saved.to_jsonl(&text) != annotations.to_jsonl(&text) {
                editor.update(cx, |ed, cx| ed.merge_annotations(&annotations, &saved, &text, cx));
                self.review_changed(cx);
            }
            self.count_session_words(id.as_str(), words_before, words_after, cx);
            if self.project.scene(&id).map(crate::scene_title::label) != label {
                binder_dirty = true;
            }
            view.update(cx, |v, _| v.mark_saved(&id, &text));
            any_saved = true;
        }
        if any_saved {
            self.inspector_dirty = true;
            self.review_dirty = true;
            self.update_stale(cx);
            self.sync_findings(cx);
            if binder_dirty {
                self.refresh_binder(cx);
            }
        }
        Ok(())
    }

    pub(super) fn edit_while_reading(&mut self, scene: &Slug, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.pane.reading.clone().or_else(|| self.pane.target().cloned());
        let beside = self.is_beside(&BinderRef::Scene(scene.clone()));
        self.open_scene_at(scene, at, window, cx);
        // If the scene is already beside Read both are visible as they are.
        if !beside && self.open_scene_id() == Some(scene) {
            self.pane.reading = page;
            cx.notify();
        }
    }

    fn on_continue_reading(&mut self, _: &ContinueReading, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.pane.reading.clone() else {
            return self.report("Open a scene from Continuous draft first.".into(), cx);
        };
        let (Some(id), Some(editor)) = (self.open_scene_id().cloned(), self.annotated_editor(cx)) else { return };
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
        let scene = pane.open.as_ref()?.scene_id()?;
        let order = &self.project.structure;
        let sections = if let BinderRef::Section(id) = pane.reading.as_ref()? {
            order.sections.get(order.subtree(id)?)?
        } else {
            order.sections.as_slice()
        };
        let (before, after) = longhand_core::neighbours(sections.iter().flat_map(|section| &section.scenes), scene);
        let book = self.project.scene_manuscript(scene);
        let same_book = |id: &&Slug| self.project.scene_manuscript(id) == book;
        Some((before.filter(same_book), after.filter(same_book)))
    }

    pub(super) fn edit_adjacent(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane.reading.is_none() {
            return self.report("Open a scene from Continuous draft first.".into(), cx);
        }
        let adjacent = self.adjacent(&self.pane).and_then(|(before, after)| if next { after } else { before });
        let Some(id) = adjacent.cloned() else {
            let message = if next { "No next scene." } else { "No previous scene." };
            return self.report(message.into(), cx);
        };
        let Some(scene) = self.project.scene(&id) else { return };
        let at = scene_edge(scene.prose(), next).map_or(0, |range| if next { range.start } else { range.end });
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
                        .label("Return to continuous draft")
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
        let scene = self.project.scene(id)?;
        let line = scene_edge(scene.prose(), next).and_then(|range| scene.prose().get(range));
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
        let block = blocks::formatted(line.unwrap_or_default(), &styles).pop();
        let label = if next { "reading-next" } else { "reading-previous" };
        let tip = if next { "Edit opening" } else { "Edit ending" };
        let (size, height) = prose_size(cx);
        let text = match block {
            Some(block) if block.kind == BlockKind::SceneBreak => StyledText::new("⁂"),
            Some(block) => block.styled(cx),
            None => StyledText::new(scene.meta().title.clone()),
        };
        let paragraph = v_flex()
            .id(label)
            .debug_selector(move || label.into())
            .flex_none()
            .relative()
            .w_full()
            .items_center()
            .cursor_pointer()
            .tooltip(crate::keys::tip(format!("{tip} · {}", scene.meta().title)))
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
