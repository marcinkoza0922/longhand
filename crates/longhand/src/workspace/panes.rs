//! The panes: the window's content (`Render`), what is in the editor area,
//! and showing, hiding and focusing the panels (`panels` lays them out).

use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::doc::NoteDoc;
use super::notes::NOTE_CONTEXT;
use super::{
    CONTEXT, Doc, FocusBinder, FocusEditor, FocusInspector, OpenDoc, ToggleBinder, ToggleInspector,
    Workspace,
};
use crate::empty_state::{Empty, Room};

impl Workspace {
    fn plan_project(&mut self, table: bool, window: &mut Window, cx: &mut Context<Self>) {
        use crate::binder::{BinderRef, ManuscriptView};
        use crate::manuscript::ManuscriptDoc;
        let view = if table { ManuscriptView::Outline } else { ManuscriptView::Corkboard };
        self.open_manuscript(view, true, window, cx);
        if self.pane.target() != Some(&BinderRef::Manuscript(view)) { return; }
        if self.planning.filters.active() {
            self.filter_documents(Default::default(), cx);
        }
        match self.manuscript() {
            Some(ManuscriptDoc::Outline(outline)) => outline.update(cx, |outline, cx| outline.show_table(cx)),
            Some(ManuscriptDoc::Corkboard(board)) => board.update(cx, |board, cx| board.show_all_cards(cx)),
            Some(ManuscriptDoc::Reading(_) | ManuscriptDoc::Threads(_)) | None => {}
        }
    }

    fn on_toggle_binder(&mut self, _: &ToggleBinder, window: &mut Window, cx: &mut Context<Self>) {
        self.set_binder_shown(!self.show_binder, window, cx);
    }


    pub(super) fn on_focus_binder(&mut self, _: &FocusBinder, window: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = true;
        self.binder_active = true;
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
        cx.notify();
    }

    pub(super) fn on_focus_editor(&mut self, _: &FocusEditor, window: &mut Window, cx: &mut Context<Self>) {
        self.pane.places.visited();
        match self.pane.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Document(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Entity(sheet)) => sheet.update(cx, |sheet, cx| sheet.focus(window, cx)),
            Some(Doc::Note(note)) => note.focus(window, cx),
            Some(Doc::Timeline(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Knowledge(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Issues(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Record(sheet)) => sheet.update(cx, |sheet, cx| sheet.focus(window, cx)),
            Some(Doc::Calendar(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Research(v)) => v.read(cx).focus.clone().focus(window, cx),
            Some(Doc::Manual(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::History(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Progress(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Import(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Manuscript(doc)) => doc.focus(window, cx),
            None => self.focus.focus(window, cx),
        }
    }

    /// Focus whatever is open in the editor area.
    pub(super) fn focus_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_focus_editor(&FocusEditor, window, cx);
    }

    fn on_toggle_inspector(&mut self, _: &ToggleInspector, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_inspector(window, cx);
    }

    fn on_focus_inspector(&mut self, _: &FocusInspector, window: &mut Window, cx: &mut Context<Self>) {
        self.set_inspector_shown(true, window, cx);
        self.refresh_inspector(window, cx);
        self.inspector.update(cx, |inspector, cx| inspector.focus(window, cx));
        cx.notify();
    }

    fn edit_document_details(&mut self, status: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_document_id().is_none() {
            return self.report("Open a scene first.".into(), cx);
        }
        self.set_inspector_shown(true, window, cx);
        self.refresh_inspector(window, cx);
        self.inspector.update(cx, |inspector, cx| inspector.edit_details(status, window, cx));
        cx.notify();
    }

    /// Keep the menu bar's View toggle checkmarks in sync with the workspace.
    pub(super) fn sync_menu_toggles(&self, cx: &mut Context<Self>) {
        let has_cuts = self.annotated_editor(cx).is_some_and(|editor| {
            editor.read(cx).annotations().iter().any(|(a, _)| a.is_cut())
        });
        let toggles = crate::menus::MenuToggles {
            binder: self.show_binder,
            toolbars: self.toolbars,
            inspector: self.inspector_shown(),
            bottom_panel: self.show_bottom_panel,
            focus_mode: self.in_focus_mode(),
            reading_mode: self.in_reading_mode(),
            suggesting: self.suggesting_source(cx).is_some_and(|(_, editor)| editor.read(cx).suggesting()),
            can_suggest: self.suggesting_source(cx).is_some_and(|(_, editor)| editor.read(cx).can_suggest()),
            typewriter: cx.try_global::<crate::config::Config>().is_some_and(|c| c.editor.typewriter),
            has_cuts,
            has_related: self.has_related(),
            has_media: self.recording_target("workspace::PlayRecording", cx).is_some_and(|(_, id, _)| !id.is_nil()),
            two_panes: self.shows_both(),
            folder_combination: self.folder_combination(cx),
            merge_previous: self.merge_pair(true, cx).is_some(),
            merge_next: self.merge_pair(false, cx).is_some(),
            split: self.split_menu(cx),
        };
        if cx.try_global::<crate::menus::MenuToggles>() != Some(&toggles) {
            cx.set_global(toggles);
        }
    }

    /// What a pane shows.
    pub(super) fn render_doc(&self, open: Option<&OpenDoc>, cx: &mut Context<Self>) -> AnyElement {
        match open.map(|open| &open.doc) {
            Some(Doc::Document(editor)) => self.scene_with_reminder(editor, cx),
            Some(Doc::Entity(sheet)) => sheet.clone().into_any_element(),
            Some(Doc::Note(note)) => {
                if let Some(crate::binder::BinderRef::Note(path)) = open.map(|doc| &doc.target)
                    && let Some(source) = self.project.note(path).and_then(|n| n.bookmark())
                    && let NoteDoc::Text(editor) = note {
                    return self.bookmark_view(path, source, editor, cx);
                }
                let note = match note {
                    NoteDoc::Text(editor) => editor.clone().into_any_element(),
                    NoteDoc::Fields { sheet, .. } => sheet.clone().into_any_element(),
                };
                div().size_full().key_context(NOTE_CONTEXT).child(note).into_any_element()
            }
            Some(Doc::Timeline(v)) => v.clone().into_any_element(),
            Some(Doc::Knowledge(v)) => v.clone().into_any_element(),
            Some(Doc::Issues(v)) => v.clone().into_any_element(),
            Some(Doc::Record(sheet)) => sheet.clone().into_any_element(),
            Some(Doc::Calendar(editor)) => editor.clone().into_any_element(),
            Some(Doc::Research(v)) => v.clone().into_any_element(),
            Some(Doc::Manual(v)) => v.clone().into_any_element(),
            Some(Doc::History(v)) => v.clone().into_any_element(),
            Some(Doc::Progress(v)) => v.clone().into_any_element(),
            Some(Doc::Import(v)) => v.clone().into_any_element(),
            Some(Doc::Manuscript(doc)) => doc.element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .child(Empty::Editor.render(Room::View, cx))
                .into_any_element(),
        }
    }

}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Only reading commands belong on the focus path while the draft is hidden.
        if self.in_reading_mode() {
            self.sync_menu_toggles(cx);
            self.sync_selection(window, cx);
            let size = window.viewport_size();
            return v_flex()
                .id("workspace")
                .size_full()
                .key_context(CONTEXT)
                .track_focus(&self.focus)
                .on_action(cx.listener(Self::on_reading_mode))
                .on_action(cx.listener(Self::on_commands))
                .child(self.render_reading_mode(size.width, size.height, window, cx));
        }
        self.sync_panes(window, cx);
        if let Some(Doc::Research(view)) = self.pane.open.as_ref().map(|open| &open.doc)
            && view.read(cx).fullscreen
        {
            return v_flex().id("workspace").size_full().track_focus(&self.focus).child(view.clone());
        }
        // A missing synopsis has just been filled in. Keep the selection
        // through autosaves, until the keyboard leaves the actual field.
        if self.planning.editing_synopsis.is_some() && !self.inspector.read(cx).editing_synopsis(window, cx) {
            self.planning.editing_synopsis = None;
            self.refresh_planning(cx);
        }
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            if let Doc::Document(editor) = &open.doc
                && let Some(id) = open.document_id()
                && let Some(document) = self.project.document(id)
            {
                let meta = self.pane.pending_meta.get(id).unwrap_or(document.meta());
                let parent_title = self.project.document_parent(id).map(|s| s.title.as_str());
                editor.update(cx, |editor, cx| editor.sync_title(&meta.title, parent_title, window, cx));
            }
        }
        if self.inspector_shown() {
            if self.inspector_dirty {
                self.refresh_inspector(window, cx);
            }
        } else if self.inspector.read(cx).contains_focus(window, cx) {
            // It went away with the document it was about.
            self.focus_open(window, cx);
        }
        // The focused view can go away (the binder opened another item while
        // focus was in the old one); keys would then reach nothing.
        if window.focused(cx).is_none() {
            self.focus_open(window, cx);
        }
        self.sync_bottom_panel(cx);
        self.sync_selection(window, cx);
        self.sync_menu_toggles(cx);
        let counts = self.word_counts(cx);
        let main = self.render_columns(window, cx);
        let root = Self::finding_actions(Self::story_doc_actions(v_flex().id("workspace"), cx), cx);
        let root = Self::navigation_actions(Self::note_actions(self.zoom_actions(root, cx), cx), cx);
        let root = Self::cut_actions(Self::reminder_actions(Self::reading_actions(root, cx), cx), cx);
        let root = Self::split_merge_actions(Self::manuscript_doc_actions(Self::pane_actions(root, cx), cx), cx);
        let root = Self::draft_actions(Self::root_creation(Self::mark_actions(root, cx), cx), cx);
        Self::search_actions(Self::progress_actions(root, cx), cx)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), cx.listener(|this, _, window, cx| {
                this.on_side_button(true, window, cx);
            }))
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Forward), cx.listener(|this, _, window, cx| {
                this.on_side_button(false, window, cx);
            }))
            // Files dropped on the window go to research/, as with Add research….
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.offer_drop("research".into(), paths.paths().to_vec(), window, cx);
            }))
            .on_action(cx.listener(Self::on_new_scene))
            .on_action(cx.listener(Self::on_change_template))
            .on_action(cx.listener(Self::on_new_section))
            .on_action(cx.listener(Self::on_new_document))
            .on_action(cx.listener(Self::on_new_folder))
            .on_action(cx.listener(Self::on_new_manuscript))
            .on_action(cx.listener(Self::on_new_top_level_folder))
            .on_action(cx.listener(Self::on_change_role))
            .on_action(cx.listener(Self::on_toggle_excluded))
            .on_action(cx.listener(Self::on_set_hint))
            .on_action(cx.listener(Self::on_item_settings))
            .on_action(cx.listener(Self::on_set_opening))
            .on_action(cx.listener(Self::on_toggle_contents))
            .on_action(cx.listener(Self::on_toggle_visible_break))
            .on_action(cx.listener(Self::on_open_collate))
            .on_action(cx.listener(Self::on_make_folder))
            .on_action(cx.listener(Self::on_consolidate_folder))
            .on_action(cx.listener(Self::on_new_section_of))
            .on_action(cx.listener(Self::on_new_section_of_level))
            .on_action(cx.listener(Self::on_save))
            .on_action(cx.listener(Self::on_checkpoint))
            .on_action(cx.listener(Self::on_save_snapshot))
            .on_action(cx.listener(Self::on_show_snapshots))
            .on_action(cx.listener(Self::on_toggle_binder))
            .on_action(cx.listener(|this, _: &super::ToggleFormattingToolbar, window, cx| {
                this.toolbars.hide_formatting = !this.toolbars.hide_formatting;
                this.persist_ui_state(cx);
                window.refresh();
            }))
            .on_action(cx.listener(|this, _: &super::ToggleEditorialToolbar, window, cx| {
                this.toolbars.hide_editorial = !this.toolbars.hide_editorial;
                this.persist_ui_state(cx);
                window.refresh();
            }))
            .on_action(cx.listener(Self::on_focus_binder))
            .on_action(cx.listener(Self::on_focus_editor))
            .on_action(cx.listener(Self::on_rename))
            .on_action(cx.listener(Self::on_change_id))
            .on_action(cx.listener(Self::on_move_up))
            .on_action(cx.listener(Self::on_move_down))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_undo_binder))
            .on_action(cx.listener(Self::on_prose_undo))
            .on_action(cx.listener(Self::on_move_to))
            .on_action(cx.listener(Self::on_filter_binder))
            .on_action(cx.listener(Self::on_toggle_empty_types))
            .on_action(cx.listener(Self::on_clear_binder_filter))
            .on_action(cx.listener(Self::on_open_item))
            .on_action(cx.listener(Self::on_next_document))
            .on_action(cx.listener(Self::on_previous_document))
            .on_action(cx.listener(Self::on_commands))
            .on_action(cx.listener(Self::on_pick_document))
            .on_action(cx.listener(|ws, _: &super::OpenTable, w, cx| ws.plan_project(true, w, cx)))
            .on_action(cx.listener(|ws, _: &super::OpenProjectCards, w, cx| ws.plan_project(false, w, cx)))
            .on_action(cx.listener(Self::on_draft_marks))
            .on_action(cx.listener(|ws, _: &super::EditSceneStatus, w, cx| ws.edit_document_details(true, w, cx)))
            .on_action(cx.listener(|ws, _: &super::EditSceneSynopsis, w, cx| ws.edit_document_details(false, w, cx)))
            .on_action(cx.listener(Self::on_pick_note))
            .on_action(cx.listener(Self::on_pick_research))
            .on_action(cx.listener(Self::on_last_document))
            .on_action(cx.listener(Self::on_pick_entity))
            .on_action(cx.listener(Self::on_pick_anything))
            .on_action(cx.listener(Self::on_pick_recent))
            .on_action(cx.listener(Self::on_pick_annotation))
            .on_action(cx.listener(Self::on_export))
            .on_action(cx.listener(Self::on_open_agent))
            .on_action(cx.listener(Self::on_choose_agent))
            .on_action(cx.listener(Self::on_open_agent_instructions))
            .on_action(cx.listener(Self::on_export_archive))
            .on_action(cx.listener(Self::on_import_manuscript))
            .on_action(cx.listener(Self::on_compare_returned_draft))
            .on_action(cx.listener(Self::on_add_comment))
            .on_action(cx.listener(Self::on_suggesting))
            .on_action(cx.listener(Self::on_add_suggestion))
            .on_action(cx.listener(Self::on_mark_as_todo))
            .on_action(cx.listener(Self::on_mark_as_provisional))
            .on_action(cx.listener(Self::on_add_todo_text))
            .on_action(cx.listener(Self::on_add_provisional_text))
            .on_action(cx.listener(Self::on_reply_to_comment))
            .on_action(cx.listener(Self::on_new_entity))
            .on_action(cx.listener(Self::on_new_entity_type))
            .on_action(cx.listener(Self::on_move_to_group))
            .on_action(cx.listener(Self::on_edit_entity_type))
            .on_action(cx.listener(Self::on_edit_structure))
            .on_action(cx.listener(Self::on_manage_schemas))
            .on_action(cx.listener(Self::on_mark_confirmed))
            .on_action(cx.listener(Self::on_new_event))
            .on_action(cx.listener(Self::on_new_fact))
            .on_action(cx.listener(Self::on_track_codex_fact))
            .on_action(cx.listener(Self::on_new_thread))
            .on_action(cx.listener(Self::on_new_calendar))
            .on_action(cx.listener(Self::on_mark_up_to_date))
            .on_action(cx.listener(Self::on_set_session_goal))
            .on_action(cx.listener(Self::on_toggle_inspector))
            .on_action(cx.listener(Self::on_focus_inspector))
            .on_action(cx.listener(Self::on_toggle_bottom_panel))
            .on_action(cx.listener(Self::on_focus_bottom_panel))
            .on_action(cx.listener(Self::on_show_diagnostics))
            .on_action(cx.listener(Self::on_show_history))
            .on_action(cx.listener(Self::on_restore_version))
            .on_action(cx.listener(Self::on_undo_agent_task))
            .on_action(cx.listener(Self::on_push))
            .on_action(cx.listener(Self::on_check_for_changes))
            .on_action(cx.listener(Self::on_version_control_settings))
            .on_action(cx.listener(Self::on_add_research))
            .on_action(cx.listener(Self::on_add_files))
            .on_action(cx.listener(Self::on_browse_images))
            .on_action(cx.listener(Self::on_large_files))
            .on_action(cx.listener(Self::on_accept_suggestion))
            .on_action(cx.listener(Self::on_reject_suggestion))
            .on_action(cx.listener(Self::on_next_review_item))
            .on_action(cx.listener(Self::on_previous_review_item))
            .on_action(cx.listener(Self::on_help))
            .on_action(cx.listener(Self::on_open_manual))
            .on_action(cx.listener(Self::on_pick_manual))
            .on_action(cx.listener(Self::on_keyboard_reference))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(cx.listener(Self::on_open_novel_settings))
            .on_action(cx.listener(Self::on_retry_agent_instructions))
            .on_action(cx.listener(Self::on_toggle_focus_mode))
            .on_action(cx.listener(Self::on_toggle_typewriter))
            .on_action(cx.listener(|ws, _: &super::focus::PageFollowTheme, _, cx| ws.set_page("theme", cx)))
            .on_action(cx.listener(|ws, _: &super::focus::PageWhite, _, cx| ws.set_page("white", cx)))
            .on_action(cx.listener(|ws, _: &super::focus::PageSepia, _, cx| ws.set_page("sepia", cx)))
            .on_action(cx.listener(|ws, _: &super::focus::PageDark, _, cx| ws.set_page("dark", cx)))
            .on_key_down(cx.listener(Self::on_focus_mode_key))
            .size_full()
            .relative()
            .child(div().flex_1().min_h_0().child(main))
            .when(!self.in_focus_mode(), |this| this.child(self.render_status_bar(&counts, window, cx)))
            .children(self.render_focus_whisper(&counts, cx))
            .children(self.review_connector(cx))
            .map(|root| self.focus_exit(root, cx))
    }
}
