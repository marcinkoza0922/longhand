//! Dialog for creating a new file or folder with an optional collation hint,
//! smartly preselecting the majority hint among sibling items at that level.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::structure::CollationHint;

use super::super::Workspace;

#[derive(Clone, Copy)]
struct HintItem(Option<CollationHint>);

impl SelectItem for HintItem {
    type Value = Option<CollationHint>;

    fn title(&self) -> SharedString {
        match self.0 {
            None => "Auto (no hint)".into(),
            Some(hint) => hint.name().into(),
        }
    }

    fn value(&self) -> &Option<CollationHint> {
        &self.0
    }
}

/// If strictly more than half of the direct sibling items of the same kind
/// (file vs folder) under `parent` carry the same collation hint, return it.
pub(super) fn smart_hint(ws: &Workspace, parent: Option<&Slug>, file: bool) -> Option<CollationHint> {
    let levels = ws.project.levels();
    let order = &ws.project.structure;
    let mut total = 0usize;
    let mut counts: HashMap<CollationHint, usize> = HashMap::new();
    for ix in order.direct_children(parent) {
        let Some(sec) = order.sections.get(ix) else { continue };
        if sec.is_file(levels) != file {
            continue;
        }
        total += 1;
        if let Some(hint) = sec.hint {
            *counts.entry(hint).or_insert(0) += 1;
        }
    }
    if total == 0 {
        return None;
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .filter(|(_, count)| count * 2 > total)
        .map(|(hint, _)| hint)
}

impl Workspace {
    /// Prompt for a title and an optional collation hint (preselected via [`smart_hint`]).
    #[expect(clippy::too_many_arguments, reason = "dialog labels, defaults, callback, and GPUI window/context")]
    pub(super) fn prompt_with_hint(
        &mut self,
        heading: String,
        title_label: &'static str,
        initial_title: String,
        initial_hint: Option<CollationHint>,
        ok: &'static str,
        submit: impl Fn(&mut Self, String, Option<CollationHint>, &mut Window, &mut Context<Self>) -> Result<(), String>
            + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial_title));
        input.update(cx, |s, cx| s.select_all(window, cx));
        let choices: Vec<HintItem> = std::iter::once(None)
            .chain(CollationHint::ALL.into_iter().map(Some))
            .map(HintItem)
            .collect();
        let selected_ix = component::IndexPath::default().row(
            choices
                .iter()
                .position(|c| c.0 == initial_hint)
                .unwrap_or(0),
        );
        let hint_select = cx.new(|cx| SelectState::new(choices, Some(selected_ix), window, cx).searchable(true));

        let done = Rc::new(Cell::new(false));
        let previous_focus = window.focused(cx);
        let submit = Rc::new(submit);
        let run = {
            let input = input.clone();
            let hint_select = hint_select.clone();
            let previous_focus = previous_focus.clone();
            Rc::new(move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if done.replace(true) {
                    return;
                }
                let title = input.read(cx).value().to_string();
                let hint = hint_select.read(cx).selected_value().copied().flatten();
                window.close_dialog(cx);
                if let Some(focus) = &previous_focus {
                    focus.focus(window, cx);
                }
                match submit(this, title, hint, window, cx) {
                    Ok(()) => this.notice = None,
                    Err(message) => this.report(message.into(), cx),
                }
            })
        };

        let on_enter = run.clone();
        self._dialog_subscription = Some(cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                on_enter(this, w, cx);
            }
        }));

        let this = cx.entity().downgrade();
        let initial_focus = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if initial_focus.replace(false) {
                input.read(cx).focus_handle(cx).focus(window, cx);
            }
            let (this, run) = (this.clone(), run.clone());
            let muted = cx.theme().muted_foreground;
            dialog
                .title(heading.clone())
                .w(px(420.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().text_color(muted).child(title_label))
                                .child(Input::new(&input)),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().text_color(muted).child("Collation hint (optional)"))
                                .child(
                                    div()
                                        .debug_selector(|| "new-item-hint".into())
                                        .child(Select::new(&hint_select).small().accessibility_label("Collation hint")),
                                ),
                        ),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("prompt-ok").primary().label(ok))),
                )
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| run(this, window, cx)).ok();
                    false
                })
        });
    }
}
