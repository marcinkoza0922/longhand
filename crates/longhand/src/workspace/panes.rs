//! The panes: laying out the binder, the editor area, the inspector and the
//! status bar (`Render`), and showing, hiding and focusing them.

use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    CONTEXT, CycleEditorView, Doc, FocusBinder, FocusEditor, FocusInspector, ToggleBinder, ToggleInspector, Workspace,
};

impl Workspace {
    fn on_toggle_binder(&mut self, _: &ToggleBinder, _: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = !self.show_binder;
        self.persist_ui_state(cx);
        cx.notify();
    }

    fn on_cycle_view(&mut self, _: &CycleEditorView, _: &mut Window, cx: &mut Context<Self>) {
        self.view_mode = self.view_mode.next();
        if let Some(editor) = self.prose_editor(cx) {
            let mode = self.view_mode;
            editor.update(cx, |editor, cx| editor.set_view(mode, cx));
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    pub(super) fn on_focus_binder(&mut self, _: &FocusBinder, window: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = true;
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
        cx.notify();
    }

    pub(super) fn on_focus_editor(&mut self, _: &FocusEditor, window: &mut Window, cx: &mut Context<Self>) {
        match self.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Scene(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Entity(sheet)) => sheet.update(cx, |sheet, cx| sheet.focus(window, cx)),
            Some(Doc::Type(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Timeline(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Knowledge(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Threads(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Record(sheet)) => sheet.update(cx, |sheet, cx| sheet.focus(window, cx)),
            Some(Doc::Calendar(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            Some(Doc::Manual(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Settings(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Progress(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            Some(Doc::Import(v)) => v.update(cx, |v, cx| v.focus(window, cx)),
            None => {}
        }
    }

    /// Focus whatever is open in the editor area.
    pub(super) fn focus_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_focus_editor(&FocusEditor, window, cx);
    }

    fn on_toggle_inspector(&mut self, _: &ToggleInspector, _: &mut Window, cx: &mut Context<Self>) {
        self.show_inspector = !self.show_inspector;
        self.inspector_dirty = true;
        self.persist_ui_state(cx);
        cx.notify();
    }

    fn on_focus_inspector(&mut self, _: &FocusInspector, window: &mut Window, cx: &mut Context<Self>) {
        self.show_inspector = true;
        self.refresh_inspector(window, cx);
        self.inspector.update(cx, |inspector, cx| inspector.focus(window, cx));
        cx.notify();
    }

    pub(super) fn render_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Scene(editor)) => editor.clone().into_any_element(),
            Some(Doc::Entity(sheet)) => sheet.clone().into_any_element(),
            Some(Doc::Type(editor)) => editor.clone().into_any_element(),
            Some(Doc::Timeline(v)) => v.clone().into_any_element(),
            Some(Doc::Knowledge(v)) => v.clone().into_any_element(),
            Some(Doc::Threads(v)) => v.clone().into_any_element(),
            Some(Doc::Record(sheet)) => sheet.clone().into_any_element(),
            Some(Doc::Calendar(editor)) => editor.clone().into_any_element(),
            Some(Doc::Manual(v)) => v.clone().into_any_element(),
            Some(Doc::Settings(v)) => v.clone().into_any_element(),
            Some(Doc::Progress(v)) => v.clone().into_any_element(),
            Some(Doc::Import(v)) => v.clone().into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Select a scene or a story-bible entry in the binder, or press Ctrl+N to create a scene.")
                .into_any_element(),
        }
    }

}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.inspector_dirty && self.show_inspector {
            self.refresh_inspector(window, cx);
        }
        // The focused view can go away (the binder opened another item while
        // focus was in the old one); keys would then reach nothing.
        if window.focused(cx).is_none() {
            match &self.open {
                Some(_) => self.on_focus_editor(&FocusEditor, window, cx),
                None => self.focus.focus(window, cx),
            }
        }
        self.sync_bottom_panel(cx);
        let counts = self.word_counts(cx);
        let main = if self.show_binder || self.show_inspector {
            let mut panels = h_resizable("workspace");
            if self.show_binder {
                panels = panels.child(
                    resizable_panel()
                        .size(px(260.))
                        .size_range(px(160.)..px(520.))
                        .child(self.render_binder(&counts, cx)),
                );
            }
            panels = panels.child(resizable_panel().child(self.render_center(cx)));
            if self.show_inspector {
                panels = panels.child(
                    resizable_panel().size(px(300.)).size_range(px(220.)..px(560.)).child(self.inspector.clone()),
                );
            }
            panels.into_any_element()
        } else {
            self.render_center(cx)
        };
        Self::search_actions(Self::revision_actions(v_flex().id("workspace"), cx), cx)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            // Files dropped on the window go to research/, as with Add research….
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.add_research(paths.paths().to_vec(), window, cx);
            }))
            .on_action(cx.listener(Self::on_new_scene))
            .on_action(cx.listener(Self::on_new_chapter))
            .on_action(cx.listener(Self::on_save))
            .on_action(cx.listener(Self::on_checkpoint))
            .on_action(cx.listener(Self::on_toggle_binder))
            .on_action(cx.listener(Self::on_cycle_view))
            .on_action(cx.listener(Self::on_focus_binder))
            .on_action(cx.listener(Self::on_focus_editor))
            .on_action(cx.listener(Self::on_rename))
            .on_action(cx.listener(Self::on_change_id))
            .on_action(cx.listener(Self::on_move_up))
            .on_action(cx.listener(Self::on_move_down))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_move_to_chapter))
            .on_action(cx.listener(Self::on_filter_binder))
            .on_action(cx.listener(Self::on_clear_binder_filter))
            .on_action(cx.listener(Self::on_open_item))
            .on_action(cx.listener(Self::on_commands))
            .on_action(cx.listener(Self::on_pick_scene))
            .on_action(cx.listener(Self::on_pick_entity))
            .on_action(cx.listener(Self::on_pick_anything))
            .on_action(cx.listener(Self::on_pick_recent))
            .on_action(cx.listener(Self::on_pick_annotation))
            .on_action(cx.listener(Self::on_import_theme))
            .on_action(cx.listener(Self::on_export))
            .on_action(cx.listener(Self::on_export_archive))
            .on_action(cx.listener(Self::on_import_manuscript))
            .on_action(cx.listener(Self::on_add_comment))
            .on_action(cx.listener(Self::on_add_suggestion))
            .on_action(cx.listener(Self::on_reply_to_comment))
            .on_action(cx.listener(Self::on_new_entity))
            .on_action(cx.listener(Self::on_new_entity_type))
            .on_action(cx.listener(Self::on_edit_entity_type))
            .on_action(cx.listener(Self::on_mark_confirmed))
            .on_action(cx.listener(Self::on_open_timeline))
            .on_action(cx.listener(Self::on_open_knowledge))
            .on_action(cx.listener(Self::on_open_threads))
            .on_action(cx.listener(Self::on_new_event))
            .on_action(cx.listener(Self::on_new_fact))
            .on_action(cx.listener(Self::on_new_thread))
            .on_action(cx.listener(Self::on_new_calendar))
            .on_action(cx.listener(Self::on_mark_up_to_date))
            .on_action(cx.listener(Self::on_open_progress))
            .on_action(cx.listener(Self::on_set_session_goal))
            .on_action(cx.listener(Self::on_toggle_inspector))
            .on_action(cx.listener(Self::on_focus_inspector))
            .on_action(cx.listener(Self::on_toggle_bottom_panel))
            .on_action(cx.listener(Self::on_focus_bottom_panel))
            .on_action(cx.listener(Self::on_show_review))
            .on_action(cx.listener(Self::on_show_diagnostics))
            .on_action(cx.listener(Self::on_show_history))
            .on_action(cx.listener(Self::on_restore_version))
            .on_action(cx.listener(Self::on_undo_agent_task))
            .on_action(cx.listener(Self::on_push))
            .on_action(cx.listener(Self::on_version_control_settings))
            .on_action(cx.listener(Self::on_add_research))
            .on_action(cx.listener(Self::on_large_files))
            .on_action(cx.listener(Self::on_accept_proposal))
            .on_action(cx.listener(Self::on_reject_proposal))
            .on_action(cx.listener(Self::on_next_review_item))
            .on_action(cx.listener(Self::on_previous_review_item))
            .on_action(cx.listener(Self::on_help))
            .on_action(cx.listener(Self::on_open_manual))
            .on_action(cx.listener(Self::on_pick_manual))
            .on_action(cx.listener(Self::on_keyboard_reference))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(cx.listener(Self::on_open_novel_settings))
            .on_action(cx.listener(Self::on_toggle_focus_mode))
            .on_action(cx.listener(Self::on_toggle_typewriter))
            .size_full()
            .child(div().flex_1().min_h_0().child(main))
            .when(!self.in_focus_mode(), |this| this.child(self.render_status_bar(&counts, cx)))
    }
}
