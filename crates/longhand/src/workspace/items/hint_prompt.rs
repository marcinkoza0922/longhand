//! Dialog for creating a new file or folder with an optional collation hint,
//! smartly preselecting the majority hint among sibling items at that level.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::structure::CollationHint;

use super::super::Workspace;

#[derive(Clone)]
struct Folder {
    id: Option<Slug>,
    name: SharedString,
    path: SharedString,
    depth: usize,
}

impl SelectItem for Folder {
    type Value = Option<Slug>;
    fn title(&self) -> SharedString {
        self.path.clone()
    }
    fn value(&self) -> &Self::Value {
        &self.id
    }
    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        use longhand_core::num::LossyFrom as _;
        div()
            .pl(rems(f32::lossy_from(self.depth.min(12))))
            .truncate()
            .child(self.name.clone())
    }
}

/// Binder order, including collapsed and filtered folders. The closed
/// control shows the path to disambiguate repeated chapter titles.
fn folders(ws: &Workspace) -> Vec<Folder> {
    let order = &ws.project.structure;
    let mut folders = vec![Folder {
        id: None,
        name: "Top level".into(),
        path: "Top level".into(),
        depth: 0,
    }];
    let mut path = Vec::new();
    for (section, depth) in order.sections.iter().zip(order.depths()) {
        if section.is_file(ws.project.levels()) {
            continue;
        }
        path.truncate(depth);
        path.push(section.title.as_str());
        folders.push(Folder {
            id: Some(section.id.clone()),
            name: section.title.clone().into(),
            path: path.join(" › ").into(),
            depth: depth + 1,
        });
    }
    folders
}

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
    pub(super) fn prompt_with_hint(
        &mut self,
        file: bool,
        parent: Option<Slug>,
        submit: impl Fn(
            &mut Self,
            String,
            Option<Slug>,
            Option<CollationHint>,
            &mut Window,
            &mut Context<Self>,
        ) -> Result<(), String>
        + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let heading = if file { "New document" } else { "New folder" };
        let title_label = if file { "Title (optional)" } else { "Title *" };
        let items = folders(self);
        let selected = items.iter().position(|f| f.id == parent).map(component::IndexPath::new);
        let destination = cx.new(|cx| SelectState::new(items, selected, window, cx).searchable(true));
        let initial_hint = smart_hint(self, parent.as_ref(), file);
        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |s, cx| s.select_all(window, cx));
        let choices: Vec<HintItem> = std::iter::once(None)
            .chain(CollationHint::ALL.into_iter().map(Some))
            .map(HintItem)
            .collect();
        let selected_ix =
            component::IndexPath::default().row(choices.iter().position(|c| c.0 == initial_hint).unwrap_or(0));
        let hint_select = cx.new(|cx| SelectState::new(SearchableVec::new(choices), Some(selected_ix), window, cx).searchable(true));
        let manual_hint = Rc::new(Cell::new(false));
        let manual = manual_hint.clone();
        let hint_changed = cx.subscribe(&hint_select, move |_, _, _: &SelectEvent<SearchableVec<HintItem>>, _| {
            manual.set(true)
        });
        let hints = hint_select.clone();
        let folder_changed = cx.subscribe_in(
            &destination,
            window,
            move |ws, _, event: &SelectEvent<Vec<Folder>>, window, cx| {
                if let SelectEvent::Confirm(Some(parent)) = event
                    && !manual_hint.get()
                {
                    let hint = smart_hint(ws, parent.as_ref(), file);
                    hints.update(cx, |select, cx| select.set_selected_value(&hint, window, cx));
                }
            },
        );

        let done = Rc::new(Cell::new(false));
        let missing_title = Rc::new(Cell::new(false));
        let previous_focus = window.focused(cx);
        let submit = Rc::new(submit);
        let run = {
            let missing_title = missing_title.clone();
            let input = input.clone();
            let destination = destination.clone();
            let hint_select = hint_select.clone();
            let previous_focus = previous_focus.clone();
            Rc::new(move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if done.replace(true) {
                    return;
                }
                let title = input.read(cx).value().to_string();
                if !file && title.trim().is_empty() {
                    done.set(false);
                    missing_title.set(true);
                    input.read(cx).focus_handle(cx).focus(window, cx);
                    window.refresh();
                    return;
                }
                let Some(parent) = destination.read(cx).selected_value().cloned() else {
                    done.set(false);
                    return;
                };
                let hint = hint_select.read(cx).selected_value().copied().flatten();
                window.close_dialog(cx);
                if let Some(focus) = &previous_focus {
                    focus.focus(window, cx);
                }
                match submit(this, title, parent, hint, window, cx) {
                    Ok(()) => this.notice = None,
                    Err(message) => this.report(message.into(), cx),
                }
            })
        };

        let on_enter = run.clone();
        let invalid = missing_title.clone();
        self._dialog_subscription = Some(
            cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    on_enter(this, w, cx);
                } else if matches!(event, InputEvent::Change) && invalid.replace(false) {
                    w.refresh();
                }
            }),
        );

        let this = cx.entity().downgrade();
        let initial_focus = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            let _subscriptions = (&hint_changed, &folder_changed);
            if initial_focus.replace(false) {
                input.read(cx).focus_handle(cx).focus(window, cx);
            }
            let (this, run) = (this.clone(), run.clone());
            let muted = cx.theme().muted_foreground;
            dialog
                .title(heading)
                .w(px(420.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().text_color(muted).child(title_label))
                                .child(Input::new(&input))
                                .children(missing_title.get().then(|| {
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().danger)
                                        .child("Give the folder a title.")
                                })),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().text_color(muted).child("Folder"))
                                .child(
                                    div()
                                        .debug_selector(|| "new-item-folder".into())
                                        .child(Select::new(&destination).small().accessibility_label("Folder")),
                                ),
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
                        .child(
                            DialogAction::new().child(
                                Button::new("prompt-ok")
                                    .debug_selector(|| "new-item-create".into())
                                    .primary()
                                    .label("Create"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| run(this, window, cx)).ok();
                    false
                })
        });
    }
}
