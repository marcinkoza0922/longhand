//! Edit one binder row without changing the page or the current selection.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::project::ItemSettings;
use longhand_core::structure::CollationHint;

use super::super::{EditItemSettings, Workspace};
use crate::binder::BinderRef;
use crate::inspector::item::Fields;

impl Workspace {
    pub(in crate::workspace) fn apply_item_settings(
        &mut self,
        before: &ItemSettings,
        after: &ItemSettings,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if before == after {
            return Ok(());
        }
        let item = before.document.clone().map_or_else(|| BinderRef::Section(before.id.clone()), BinderRef::Document);
        let renamed = before.title != after.title;
        if renamed && let Some(id) = &before.document {
            // Flush pending metadata before capturing the document file for undo.
            if (self.is_open(&item) || self.pane.pending_meta.contains_key(id)) && !self.save_to_leave(cx) {
                return Err("Resolve the unsaved edits and try again.".into());
            }
            if self.in_other_pane(cx, |ws, cx| {
                (ws.is_open(&item) || ws.pane.pending_meta.contains_key(id)) && !ws.save_to_leave(cx)
            }) == Some(true)
            {
                return Err("Resolve the unsaved edits in the other pane and try again.".into());
            }
        }
        let upgrade = after.hint == Some(CollationHint::Section)
            && self.project.manifest.format < longhand_core::manifest::SECTION_FORMAT;
        let change = self.capture_item_settings(&item, renamed, upgrade).map_err(|e| e.to_string())?;
        self.project.set_item_settings(before, after).map_err(|e| e.to_string())?;
        self.structure_changed(cx);
        self.record_change(change, cx);
        Ok(())
    }

    pub(in crate::workspace) fn on_item_settings(
        &mut self,
        _: &EditItemSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = match self.target(cx) {
            Some(BinderRef::Document(id)) => self.project.document_settings(&id),
            Some(BinderRef::Section(id)) => self.project.item_settings(&id),
            _ => None,
        };
        let Some(before) = before else {
            return self.report("Select a folder or document in the manuscript.".into(), cx);
        };
        if let Some(scene) = &before.document
            && self.pane.pending_meta.contains_key(scene)
        {
            self.save_now(cx);
        }
        let Some(before) = self.project.item_settings(&before.id) else { return };
        let document = before.document.is_some();
        let title = if document { crate::scene_title::field_text(&before.title) } else { &before.title };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(title.to_owned()));
        let fields = Rc::new(Fields::new(window, cx));
        fields.sync(&before, window, cx);
        let contents = Rc::new(Cell::new(before.show_in_contents));
        let include = Rc::new(Cell::new(!before.excluded));
        let error = Rc::new(RefCell::new(None::<SharedString>));
        let previous_focus = window.focused(cx);
        let submit = {
            let (input, fields, contents, include, error) =
                (input.clone(), fields.clone(), contents.clone(), include.clone(), error.clone());
            Rc::new(move |ws: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                let mut after = before.clone();
                let value = input.read(cx).value();
                after.title = if document { crate::scene_title::stored(&value) } else { value.trim() }.to_owned();
                fields.read(&mut after, cx);
                after.show_in_contents = contents.get();
                after.excluded = !include.get();
                if let Err(message) = ws.apply_item_settings(&before, &after, cx) {
                    *error.borrow_mut() = Some(message.into());
                    if after.title.is_empty() {
                        input.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    window.refresh();
                    return;
                }
                window.close_dialog(cx);
                if let Some(focus) = &previous_focus {
                    focus.focus(window, cx);
                }
            })
        };
        let enter = submit.clone();
        let invalid = error.clone();
        self._dialog_subscription =
            Some(cx.subscribe_in(&input, window, move |ws, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    enter(ws, window, cx);
                } else if matches!(event, InputEvent::Change) && invalid.borrow_mut().take().is_some() {
                    window.refresh();
                }
            }));
        let initial_focus = Cell::new(true);
        let ws = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, window, cx| {
            if initial_focus.replace(false) {
                input.update(cx, |input, cx| {
                    input.focus(window, cx);
                    input.select_all(window, cx);
                });
            }
            let (ws, submit) = (ws.clone(), submit.clone());
            let label = if document { "Title" } else { "Title *" };
            let muted = cx.theme().muted_foreground;
            let contents_click = contents.clone();
            let include_click = include.clone();
            dialog
                .title("Item settings")
                .w(px(380.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().text_color(muted).child(label))
                                .child(Input::new(&input).aria_label(label))
                                .children(
                                    error
                                        .borrow()
                                        .clone()
                                        .map(|message| div().text_sm().text_color(cx.theme().danger).child(message)),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().text_color(muted).child("Collation hint"))
                                .child(div().debug_selector(|| "item-hint".into()).child(fields.hint())),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().text_color(muted).child("Opening"))
                                .child(div().debug_selector(|| "item-opening".into()).child(fields.opening())),
                        )
                        .child(div().debug_selector(|| "item-contents".into()).child(
                            Checkbox::new("item-contents").label("Show in contents").checked(contents.get()).on_click(
                                move |value: &bool, window, _| {
                                    contents_click.set(*value);
                                    window.refresh();
                                },
                            ),
                        ))
                        .child(div().debug_selector(|| "item-include".into()).child(
                            Checkbox::new("item-include").label("Include in draft").checked(include.get()).on_click(
                                move |value: &bool, window, _| {
                                    include_click.set(*value);
                                    window.refresh();
                                },
                            ),
                        )),
                )
                .footer(
                    DialogFooter::new().child(DialogClose::new().trigger(|button| button.label("Cancel"))).child(
                        DialogAction::new().child(
                            Button::new("item-save").primary().label("Save").debug_selector(|| "item-save".into()),
                        ),
                    ),
                )
                .on_ok(move |_, window, cx| {
                    ws.update(cx, |ws, cx| submit(ws, window, cx)).ok();
                    false
                })
        });
    }
}
