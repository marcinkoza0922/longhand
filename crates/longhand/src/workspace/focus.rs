//! Focus mode and typewriter scrolling (`docs/design/editor/writing-aids.md`).
//!
//! Focus mode hides the binder, the inspector, the bottom panel and the
//! status bar, and tells the open document (the editor hides its toolbar
//! and dims the text away from the cursor; an entity sheet shows only its
//! prose). With `[focus] fullscreen` the window goes fullscreen. The panel
//! toggles still work inside it; leaving restores the panels shown when it
//! began, and the window if focus mode made it fullscreen. It isn't
//! remembered between runs: the UI state keeps the panels as leaving would
//! restore them.

use gpui_kit::*;

use super::doc::NoteDoc;
use super::{Doc, Workspace};
use crate::config::{self, Config, ConfigDir};
use crate::manuscript::ManuscriptDoc;

actions!(
    workspace,
    [
        /// Hide the panels and dim the text away from the cursor; again to leave.
        ToggleFocusMode,
        /// Keep the cursor's row at the middle of the editor.
        ToggleTypewriterScrolling,
    ]
);

/// What was shown when focus mode began.
pub(super) struct FocusMode {
    binder: bool,
    inspector: bool,
    pub(super) inspector_anyway: bool,
    bottom_panel: bool,
    /// Focus mode made the window fullscreen.
    fullscreen: bool,
    clean_page: bool,
}

impl Workspace {
    pub(super) fn chosen_marks(&self) -> crate::editor::MarkSettings {
        let mut marks = self.marks;
        if let Some(before) = &self.focus_mode {
            marks.clean_page = before.clean_page;
        }
        marks
    }

    pub(super) fn in_focus_mode(&self) -> bool {
        self.focus_mode.is_some()
    }

    /// The panels as the writer chose them: outside focus mode, what is
    /// shown; in it, what leaving it would restore. (binder, inspector,
    /// bottom panel.)
    pub(super) fn chosen_panels(&self) -> (bool, bool, bool) {
        match &self.focus_mode {
            Some(f) => (f.binder, f.inspector, f.bottom_panel),
            None => (self.show_binder, self.show_inspector, self.show_bottom_panel),
        }
    }

    pub(super) fn on_toggle_focus_mode(&mut self, _: &ToggleFocusMode, window: &mut Window, cx: &mut Context<Self>) {
        match self.focus_mode.take() {
            None => {
                let fullscreen = cx.try_global::<Config>().is_none_or(|c| c.focus.fullscreen) && !window.is_fullscreen();
                self.hide_for_focus(fullscreen, cx);
                if fullscreen {
                    window.toggle_fullscreen();
                }
            }
            Some(before) => {
                self.marks.clean_page = before.clean_page;
                self.show_binder = before.binder;
                self.show_inspector = before.inspector;
                self.pane.inspector_anyway = before.inspector_anyway;
                self.show_bottom_panel = before.bottom_panel;
                self.inspector_dirty = true;
                if before.fullscreen && window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
            }
        }
        self.sync_focus_mode(cx);
        // The keyboard stays in (or goes back to) the document.
        self.focus_open(window, cx);
        cx.notify();
    }

    /// Apply focus mode over the new layout without toggling fullscreen.
    pub(super) fn refocus_layout(&mut self, cx: &App) {
        if let Some(before) = &self.focus_mode {
            self.hide_for_focus(before.fullscreen, cx);
        }
    }

    fn hide_for_focus(&mut self, fullscreen: bool, cx: &App) {
        self.focus_mode = Some(FocusMode {
            binder: std::mem::take(&mut self.show_binder),
            inspector: std::mem::take(&mut self.show_inspector),
            inspector_anyway: std::mem::take(&mut self.pane.inspector_anyway),
            bottom_panel: std::mem::take(&mut self.show_bottom_panel),
            fullscreen,
            clean_page: self.marks.clean_page,
        });
        self.marks.clean_page |= cx.try_global::<Config>().is_none_or(|c| c.focus.clean_page);
    }

    /// Tell the open document whether focus mode is on. The one beside isn't
    /// shown then, and is as it was.
    pub(super) fn sync_focus_mode(&mut self, cx: &mut Context<Self>) {
        self.sync_marks(cx);
        self.tell_focus_mode(self.in_focus_mode(), cx);
        self.in_other_pane(cx, |this, cx| this.tell_focus_mode(false, cx));
    }

    fn tell_focus_mode(&self, on: bool, cx: &mut Context<Self>) {
        match self.pane.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Scene(editor)) => editor.update(cx, |editor, cx| editor.set_focus_mode(on, cx)),
            Some(Doc::Entity(sheet) | Doc::Note(NoteDoc::Fields { sheet, .. })) => {
                sheet.update(cx, |sheet, cx| sheet.set_focus_mode(on, cx));
            }
            Some(Doc::Note(NoteDoc::Text(editor))) => editor.update(cx, |editor, cx| editor.set_focus_mode(on, cx)),
            Some(Doc::Manuscript(ManuscriptDoc::Reading(view))) => {
                view.update(cx, |view, cx| view.set_focus_mode(on, cx));
            }
            _ => {}
        }
    }

    /// Turn typewriter scrolling on or off, and save it in `config.toml`.
    pub(super) fn on_toggle_typewriter(&mut self, _: &ToggleTypewriterScrolling, _: &mut Window, cx: &mut Context<Self>) {
        let on = !cx.try_global::<Config>().is_some_and(|c| c.editor.typewriter);
        if cx.has_global::<Config>() {
            cx.global_mut::<Config>().editor.typewriter = on;
        } else {
            cx.set_global(Config { editor: config::EditorConfig { typewriter: on, ..Default::default() }, ..Default::default() });
        }
        if let Some(dir) = cx.try_global::<ConfigDir>().and_then(|d| d.0.clone())
            && let Err(e) = config::save_setting(&dir, "editor", "typewriter", toml_edit::value(on))
        {
            self.report(format!("Typewriter scrolling isn't saved: {e}").into(), cx);
        }
        for editor in self.prose_editors(cx) {
            editor.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }
}
