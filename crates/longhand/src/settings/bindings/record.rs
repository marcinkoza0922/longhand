//! Recording keys on the Key bindings page: for a command's new or changed
//! binding, or to find the commands bound to them.
//!
//! While recording, every key is taken, chords and sequences included
//! (`Ctrl+K P`, `g f`, `Space w`), except Escape, which cancels. Plain
//! Enter after a key, or a pause, ends it. A binding then shows its keys,
//! a context to choose (the command's usual one first) and what the keys
//! would take from other commands, before Save writes it.

use std::time::Duration;

use gpui_kit::*;

use super::{Cancel, Confirm, KeyBindingsView};
use crate::keymap::describe::describe;
use crate::keymap::edit;
use crate::keymap::table::Conflict;
use crate::picker::{Picker, PickerItem};

/// How long after the last key recording ends by itself.
const PAUSE: Duration = Duration::from_millis(1500);

/// What keys are recorded for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    /// To find the commands bound to them.
    Find,
    /// A binding of `command`; `replacing` is the entry being changed.
    Binding { command: &'static str, replacing: Option<usize> },
}

pub(super) struct Recording {
    pub target: Target,
    /// Each key so far, as GPUI writes it (`ctrl-k`).
    pub strokes: Vec<String>,
    /// Once the keys are in, for a binding: what to save.
    pub review: Option<Review>,
    /// Has the keyboard while keys are recorded.
    pub focus: FocusHandle,
    /// Has the keyboard while the review waits.
    pub review_focus: FocusHandle,
    _pause: Option<Task<()>>,
}

/// Recorded keys for a binding, before they are saved.
pub(super) struct Review {
    /// The keys, as `keymap.toml` will have them (`leader w`, `G`).
    pub keys: String,
    pub context: Option<String>,
    pub conflicts: Vec<Conflict>,
}

impl KeyBindingsView {
    /// Start recording keys for `target`.
    pub(super) fn start_recording(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() && target != Target::Find {
            return;
        }
        let recording = Recording {
            target,
            strokes: Vec::new(),
            review: None,
            focus: cx.focus_handle(),
            review_focus: cx.focus_handle(),
            _pause: None,
        };
        recording.focus.focus(window, cx);
        self.recording = Some(recording);
        self.error = None;
        cx.notify();
    }

    /// The recording for `command`'s row, if there is one.
    pub(super) fn recording_for(&self, command: &str) -> Option<&Recording> {
        self.recording.as_ref().filter(|r| matches!(r.target, Target::Binding { command: c, .. } if c == command))
    }

    /// Whether keys are being recorded to find commands.
    pub(super) fn recording_find(&self) -> bool {
        self.recording.as_ref().is_some_and(|r| r.target == Target::Find && r.review.is_none())
    }

    /// Take the key pressed while recording, before anything else sees it.
    pub(super) fn intercept_key(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(recording) = self.recording.as_mut().filter(|r| r.review.is_none() && r.focus.is_focused(window)) else {
            return;
        };
        let stroke = &event.keystroke;
        if stroke.is_modifier_key() {
            return;
        }
        cx.stop_propagation();
        let plain = !(stroke.modifiers.control || stroke.modifiers.alt || stroke.modifiers.platform || stroke.modifiers.shift);
        if stroke.key == "escape" && plain {
            self.cancel(window, cx);
            return;
        }
        if stroke.key == "enter" && plain && !recording.strokes.is_empty() {
            self.finish_keys(window, cx);
            return;
        }
        recording.strokes.push(crate::settings::view::keystroke_text(stroke));
        let count = recording.strokes.len();
        recording._pause = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            this.update_in(cx, |view, window, cx| {
                if view.recording.as_ref().is_some_and(|r| r.review.is_none() && r.strokes.len() == count) {
                    view.finish_keys(window, cx);
                }
            })
            .ok();
        }));
        cx.notify();
    }

    /// The keys are in: find by them, or review the binding.
    pub(super) fn finish_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(recording) = self.recording.as_mut() else { return };
        if recording.strokes.is_empty() {
            self.cancel(window, cx);
            return;
        }
        recording._pause = None;
        match recording.target {
            Target::Find => {
                let strokes = std::mem::take(&mut recording.strokes);
                self.recording = None;
                self.find_keys = Some(strokes);
                self.update_found();
                self.focus(window, cx);
            }
            Target::Binding { command, replacing } => {
                let keys = edit::written(&recording.strokes, &self.table.leader);
                let context = match replacing.and_then(|ix| self.table.entries.get(ix)) {
                    Some(entry) => entry.context.clone(),
                    None => self.table.usual_context(command),
                };
                let conflicts = self.table.conflicts(command, &keys, context.as_deref(), replacing, cx);
                recording.review = Some(Review { keys, context, conflicts });
                recording.review_focus.focus(window, cx);
            }
        }
        cx.notify();
    }

    /// Give the binding being made `context`.
    pub(super) fn set_context(&mut self, context: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(recording) = self.recording.as_mut() else { return };
        let Target::Binding { command, replacing } = recording.target else { return };
        let Some(review) = recording.review.as_mut() else { return };
        review.conflicts = self.table.conflicts(command, &review.keys, context.as_deref(), replacing, cx);
        review.context = context;
        recording.review_focus.focus(window, cx);
        cx.notify();
    }

    /// Choose the context of the binding being made, in a picker.
    pub(super) fn choose_context(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.recording.as_ref().and_then(|r| r.review.as_ref()).map(|r| r.context.clone()) else {
            return;
        };
        let contexts = self.table.contexts();
        let items = contexts
            .iter()
            .map(|context| {
                let current = edit::same_context(context.as_deref(), current.as_deref());
                let detail = match (context, current) {
                    (Some(raw), true) => Some(format!("Current · {raw}")),
                    (Some(raw), false) => Some(raw.clone()),
                    (None, true) => Some("Current".to_owned()),
                    (None, false) => None,
                };
                let item = PickerItem::new(describe(context.as_deref()));
                match detail {
                    Some(detail) => item.detail(detail),
                    None => item,
                }
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Where the keys work…",
            items,
            move |ix, window, cx| {
                let Some(context) = contexts.get(ix).cloned() else { return };
                this.update(cx, |view, cx| view.set_context(context, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    /// Save the binding being made.
    pub(super) fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(recording) = self.recording.take() else { return };
        let (Target::Binding { command, replacing }, Some(review)) = (recording.target, recording.review) else {
            return;
        };
        let mut changes: Vec<_> = replacing.and_then(|ix| self.table.remove(ix)).into_iter().collect();
        changes.push(self.table.add(command, &review.keys, review.context.as_deref()));
        self.apply(&changes, cx);
        self.focus_row(command, window, cx);
    }

    /// Stop recording, saving nothing.
    pub(super) fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(recording) = self.recording.take() else { return };
        match recording.target {
            Target::Find => self.focus(window, cx),
            Target::Binding { command, .. } => self.focus_row(command, window, cx),
        }
        cx.notify();
    }

    fn focus_row(&mut self, command: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        match self.visible().iter().position(|c| c.name == command) {
            Some(ix) => self.select(ix, window, cx),
            None => self.focus(window, cx),
        }
    }

    pub(super) fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm(window, cx);
    }

    pub(super) fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording.is_some() {
            self.cancel(window, cx);
        } else if self.find_keys.is_some() {
            self.stop_finding(window, cx);
        }
    }
}
