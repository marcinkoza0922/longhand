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

use std::time::Duration;

use gpui_kit::component::{ActiveTheme as _, Sizable as _, button::Button};
use gpui_kit::*;

use super::doc::NoteDoc;
use super::status_bar::{WordCounts, format_count};
use super::{Doc, OpenProgress, ToggleFocusMode, Workspace};
use crate::config::{self, Config, ConfigDir};
use crate::manuscript::ManuscriptDoc;

/// Pause after typing before the focus-mode word-count whisper softly reappears.
const WHISPER_REVEAL_DELAY: Duration = Duration::from_millis(1500);

actions!(
    workspace,
    [
        /// Keep the cursor's row at the middle of the editor.
        ToggleTypewriterScrolling,
        PageFollowTheme,
        PageWhite,
        PageSepia,
        PageDark,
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
    /// True while the writer is actively typing so the corner whisper fades.
    typing: bool,
    show_exit: bool,
    whisper_timer: Option<Task<()>>,
}

impl Workspace {
    pub(super) fn chosen_marks(&self) -> crate::editor::MarkSettings {
        let mut marks = self.marks;
        if let Some(before) = &self.focus_mode {
            marks.clean_page = before.clean_page;
        }
        marks
    }

    pub(crate) fn in_focus_mode(&self) -> bool {
        self.focus_mode.is_some()
    }

    pub(super) fn focus_exit(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(mode) = &self.focus_mode else { return root };
        let root = root.on_mouse_move(cx.listener(|ws, event: &MouseMoveEvent, window, cx| {
            let Some(mode) = &mut ws.focus_mode else { return };
            let near_top = event.position.y <= window.rem_size() * 3.;
            if mode.show_exit != near_top {
                mode.show_exit = near_top;
                cx.notify();
            }
        }));
        if !mode.show_exit { return root; }
        root.child(div().absolute().top_2().right_2().child(
            Button::new("leave-focus-mode")
                .debug_selector(|| "leave-focus-mode".into())
                .small()
                .label("Leave focus mode")
                .tooltip(crate::keys::tooltip("Leave focus mode", &ToggleFocusMode, cx))
                .on_click(cx.listener(|ws, _, window, cx| ws.on_toggle_focus_mode(&ToggleFocusMode, window, cx))),
        ))
    }

    /// Note typing activity so the focus-mode corner word-count whisper fades
    /// out while drafting and gently returns after a brief pause.
    pub(super) fn focus_mode_typing(&mut self, cx: &mut Context<Self>) {
        let Some(focus) = &mut self.focus_mode else { return };
        focus.typing = true;
        focus.whisper_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WHISPER_REVEAL_DELAY).await;
            this.update(cx, |this, cx| {
                if let Some(focus) = &mut this.focus_mode {
                    focus.typing = false;
                    focus.whisper_timer = None;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// Faint corner word count in focus mode when `[focus] word_count` is on.
    pub(super) fn render_focus_whisper(&self, counts: &WordCounts, cx: &App) -> Option<AnyElement> {
        let focus = self.focus_mode.as_ref()?;
        if !cx.try_global::<Config>().is_none_or(|c| c.focus.word_count) {
            return None;
        }
        let (label, met) = match self.goal_status(cx) {
            Some((label, _, met)) => (label, met),
            None => (format!("{} words", format_count(counts.scene.unwrap_or(counts.manuscript))), false),
        };
        let theme = cx.theme();
        let color = if met { theme.success } else { theme.muted_foreground };
        let opacity = if focus.typing { 0.14 } else { 0.55 };
        Some(
            div()
                .id("focus-word-count")
                .debug_selector(|| "focus-word-count".into())
                .absolute()
                .right_4()
                .bottom_3()
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .text_color(color)
                .opacity(opacity)
                .cursor_pointer()
                .hover(|s| s.opacity(0.95).bg(theme.accent.opacity(0.4)))
                .tooltip(crate::keys::tip(crate::keys::tooltip("Open progress", &OpenProgress, cx)))
                .on_click(|_, window, cx| window.dispatch_action(OpenProgress.boxed_clone(), cx))
                .child(label)
                .into_any_element(),
        )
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
        // Refresh the window so LonghandApp hides or shows the menu bar at once.
        cx.refresh_windows();
        cx.notify();
    }

    /// Leave focus mode on plain `Escape`. Dialogs, pickers and popovers
    /// consume `Escape` before it bubbles here.
    pub(super) fn on_focus_mode_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_focus_mode() && event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            self.on_toggle_focus_mode(&ToggleFocusMode, window, cx);
            cx.stop_propagation();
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
            typing: false,
            show_exit: false,
            whisper_timer: None,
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

    pub(super) fn set_page(&mut self, page: &str, cx: &mut Context<Self>) {
        use crate::settings::{ConfigSource, SettingsSource};
        if let Err(error) = ConfigSource.write("prose.page", Some(page.into()), cx) {
            self.report(format!("Couldn’t change page appearance. {error}").into(), cx);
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
