//! A replacement input with its own selection, composition and undo history.

use std::ops::Range;
use gpui_base::input::InputPreEdit;
use gpui_kit::component::input::{EditorState, InputEvent, InputState};
use gpui_kit::*;
use longhand_core::annotation::Annotation;
use longhand_core::format::Edit;
use longhand_core::review::{Document, Target, TextSlot};
use crate::workspace::Workspace;
use super::ProseEditor;

mod preview;


pub(super) struct Mode {
    document: Document,
    workspace: WeakEntity<Workspace>,
    draft: Option<Draft>,
}

struct Draft {
    base: SharedString,
    range: Range<usize>,
    input: Entity<EditorState>,
    reason: Entity<InputState>,
    more: bool,
    focus: FocusHandle,
    saved: Option<Annotation>,
    error: Option<String>,
    timer: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

pub(crate) struct Change {
    pub target: Target,
    pub base: SharedString,
    pub saved: Option<Annotation>,
    pub replacement: String,
    pub reason: String,
}

impl ProseEditor {
    pub(crate) fn suggesting(&self) -> bool {
        self.suggesting.is_some()
    }

    pub(super) fn suggesting_in_entry(&self) -> bool {
        self.suggesting.as_ref().is_some_and(|mode| matches!(mode.document, Document::Entry(_)))
    }

    pub(crate) fn can_suggest(&self) -> bool {
        !self.read_only && self.kind == super::ProseKind::Formatted
    }

    pub(crate) fn set_suggesting(&mut self, session: Option<(Document, WeakEntity<Workspace>)>, cx: &mut Context<Self>) {
        self.suggesting = session.map(|(document, workspace)| Mode { document, workspace, draft: None });
        self.state.update(cx, |state, _| state.divert_edits(self.suggesting.is_some()));
        cx.notify();
    }

    fn draft(&self) -> Option<&Draft> {
        self.suggesting.as_ref()?.draft.as_ref()
    }

    pub(crate) fn has_typed_draft(&self) -> bool {
        self.draft().is_some()
    }

    pub(crate) fn stale_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft_mut() {
            draft.timer = None;
            draft.error = Some("The source changed. Copy your text before leaving.".into());
            cx.notify();
        }
    }

    fn draft_mut(&mut self) -> Option<&mut Draft> {
        self.suggesting.as_mut()?.draft.as_mut()
    }

    pub(super) fn draft_focused(&self, window: &Window, cx: &App) -> bool {
        self.draft().is_some_and(|d| d.focus.contains_focused(window, cx))
    }

    pub(super) fn block_suggesting(&self, cx: &mut Context<Self>) -> bool {
        if let Some(mode) = &self.suggesting {
            let workspace = mode.workspace.clone();
            cx.defer(move |cx| {
                workspace.update(cx, |ws, cx| ws.report("Switch to Editing to make this change.".into(), cx)).ok();
            });
            return true;
        }
        false
    }

    pub(super) fn type_edit(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        if !self.suggesting() {
            return self.apply(edit, window, cx);
        }
        self.start_draft(edit.range, &edit.text, None, window, cx);
    }

    pub(super) fn suggest_input(&mut self, event: &InputPreEdit, window: &mut Window, cx: &mut Context<Self>) {
        if !self.suggesting() || self.read_only {
            return;
        }
        // A platform can send a whole burst to the previous input handler
        // before the next frame installs the focused replacement input.
        if let Some(draft) = self.draft() {
            let input = draft.input.clone();
            input.update(cx, |state, cx| {
                if let Some(selection) = &event.composition {
                    state.replace_and_mark_text_in_range(None, &event.text, selection.clone(), window, cx);
                } else {
                    state.replace_text_in_range(None, &event.text, window, cx);
                }
            });
            return;
        }
        let (range, text) = if self.has_title_field() && event.composition.is_none() {
            let edit = longhand_core::format::prose::replace(&self.text, event.range.clone(), &event.text, None);
            (edit.range, edit.text)
        } else {
            (event.range.clone(), event.text.clone())
        };
        self.start_draft(range, &text, event.composition.clone(), window, cx);
    }

    fn start_draft(
        &mut self,
        range: Range<usize>,
        text: &str,
        composition: Option<Option<Range<usize>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(original) = self.text.get(range.clone()) else { return };
        if self.draft().is_some() || original == text && composition.is_none() {
            return;
        }
        let input = cx.new(|cx| EditorState::new(window, cx)
            .line_number(false).folding(false).indent_guides(false).auto_close(false)
            .smart_indent(false).active_line(false).soft_wrap(true).searchable(false)
            .default_value(original.to_owned()));
        let reason = cx.new(|cx| InputState::new(window, cx).placeholder("Reason"));
        let focus = cx.focus_handle();
        let subscriptions = vec![
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.schedule_draft(window, cx);
                }
            }),
            cx.subscribe_in(&reason, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.schedule_draft(window, cx);
                }
            }),
            cx.on_focus_out(&focus, window, |this, _, _, cx| this.finish_draft(cx)),
        ];
        let Some(mode) = &mut self.suggesting else { return };
        mode.draft = Some(Draft {
            base: self.text.clone(), range: range.clone(), input: input.clone(), reason, focus,
            saved: None, error: None, timer: None, more: false, _subscriptions: subscriptions,
        });
        self.state.update(cx, |state, cx| state.set_selected_range(range, cx));
        input.update(cx, |state, cx| {
            state.select_all(window, cx);
            if let Some(selection) = composition {
                state.replace_and_mark_text_in_range(None, text, selection, window, cx);
            } else {
                state.replace_text_in_range(None, text, window, cx);
            }
            state.focus(window, cx);
        });
        self.schedule_draft(window, cx);
        cx.notify();
    }

    fn schedule_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = &mut self.suggesting else { return };
        let Some(draft) = &mut mode.draft else { return };
        let workspace = mode.workspace.clone();
        draft.timer = Some(cx.spawn_in(window, async move |editor, cx| {
            cx.background_executor().timer(crate::workspace::AUTOSAVE_DELAY).await;
            if let Some(editor) = editor.upgrade() {
                workspace.update(cx, |ws, cx| ws.flush_typed(&editor, false, cx)).ok();
            }
        }));
        cx.notify();
    }

    fn finish_draft(&mut self, cx: &mut Context<Self>) {
        let Some(mode) = &self.suggesting else { return };
        let ws = mode.workspace.clone();
        let editor = cx.entity();
        cx.defer(move |cx| {
            ws.update(cx, |ws, cx| ws.flush_typed(&editor, true, cx)).ok();
        });
    }

    pub(crate) fn typed_change(&self, finish: bool, cx: &App) -> Option<Change> {
        let mode = self.suggesting.as_ref()?;
        let draft = mode.draft.as_ref()?;
        let input = draft.input.read(cx);
        if !finish && (input.composing() || draft.error.is_some()) {
            return None;
        }
        let target = match &mode.document {
            Document::Scene(id) => Target::Scene(id.clone(), draft.range.clone()),
            Document::Entry(id) => Target::EntryText(id.clone(), TextSlot::Notes, draft.range.clone()),
        };
        Some(Change {
            target, base: draft.base.clone(), saved: draft.saved.clone(),
            replacement: input.text().to_string(), reason: draft.reason.read(cx).value().to_string(),
        })
    }

    pub(crate) fn saved_draft(&mut self, result: Result<Option<Annotation>, String>, finish: bool, cx: &mut Context<Self>) {
        let Some(draft) = self.draft_mut() else { return };
        draft.timer = None;
        match result {
            Ok(saved) => {
                draft.saved = saved;
                draft.error = None;
                if finish {
                    self.end_draft(cx);
                }
            }
            Err(error) => draft.error = Some(error),
        }
        cx.notify();
    }

    fn end_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(mode) = &mut self.suggesting && let Some(draft) = mode.draft.take() {
            let at = draft.range.end;
            self.state.update(cx, |state, cx| {
                if state.selected_range() == draft.range {
                    state.set_selected_range(at..at, cx);
                }
            });
            cx.notify();
        }
    }

    /// At an edge, a motion leaves the suggestion. A delete extends the same
    /// suggestion by a source grapheme, including any concealed inline token.
    fn draft_edge(&mut self, left: bool, delete: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft() else { return };
        let input = draft.input.read(cx);
        if input.composing() || !input.selected_range().is_empty()
            || input.cursor() != if left { 0 } else { input.text().len() }
        {
            return;
        }
        let at = if left { draft.range.start } else { draft.range.end };
        let source = self.state.read(cx);
        let next = if left { source.previous_boundary(at) } else { source.next_boundary(at) };
        if at == next { return; }
        cx.stop_propagation();
        if !delete {
            self.state.update(cx, |state, cx| state.set_selected_range(next..next, cx));
            self.focus(window, cx);
            self.finish_draft(cx);
            return;
        }
        let Some(draft) = self.draft_mut() else { return };
        if left { draft.range.start = next; } else { draft.range.end = next; }
        let range = draft.range.clone();
        self.state.update(cx, |state, cx| state.set_selected_range(range, cx));
        self.schedule_draft(window, cx);
    }

    fn cancel_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft() else { return };
        if draft.input.read(cx).composing() {
            draft.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "", window, cx);
            });
            return;
        }
        self.end_draft(cx);
        self.focus(window, cx);
    }
}
