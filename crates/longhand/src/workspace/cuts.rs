//! The document's Cuts. Write a recoverable copy before removing any prose.
//! Restore through the live editor so there is only one save and undo path.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{Annotation, Kind};
use longhand_core::diff;
use longhand_core::format::Edit;

use super::Workspace;
use crate::bottom_panel::diff_view;
use crate::editor::ProseEditor;
use crate::editor::annotations::{excerpt, time_label};
use crate::editor::cuts::Operation;
use crate::picker::{Picker, PickerItem};

actions!(workspace, [MoveToCuts, SaveSceneVersion, ShowCuts]);

/// What the comparison showed. A delayed click must never apply a
/// comparison to a different draft, even after a change on disk.
struct Preview {
    editor: Entity<ProseEditor>,
    cut: Annotation,
    draft: String,
    edit: Result<Edit, &'static str>,
}

impl Workspace {
    pub(super) fn cut_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(Self::on_move_to_cuts))
            .on_action(cx.listener(Self::on_save_version))
            .on_action(cx.listener(|this, _: &ShowCuts, window, cx| this.show_cuts(window, cx)))
    }

    fn on_move_to_cuts(&mut self, _: &MoveToCuts, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.annotated_editor(cx) else {
            return self.report("Open a scene to set a passage aside.".into(), cx);
        };
        if !self.prose_selection(window, cx).scene {
            return self.report("Select the passage to move to Cuts.".into(), cx);
        }
        let text = editor.read(cx).text(cx);
        let range = editor.read(cx).passage_range(cx);
        let Some((cut, edit)) = Annotation::cut(&text, range) else {
            return self.report("Select the passage to move to Cuts.".into(), cx);
        };
        let point = edit.range.start;
        let Some(cut_id) = editor.update(cx, |editor, cx| editor.add_annotation(cut, Some(point..point), cx)) else {
            return;
        };
        // The two files are written separately. Even a failed second write
        // must leave the original passage in at least one of them.
        if !self.save_to_leave(cx) {
            return;
        }
        if editor.update(cx, |editor, cx| editor.edit_cut(edit, Operation::Remove { cut_id }, window, cx)) {
            self.report_info("Moved to Cuts · Undo brings the passage back".into(), None, cx);
        }
    }

    fn on_save_version(&mut self, _: &SaveSceneVersion, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.annotated_editor(cx) else {
            return self.report("Open a scene to save a version.".into(), cx);
        };
        self.prompt(
            "Save scene version",
            "Name this copy of the prose. It stays in Cuts, outside exports and word counts.",
            String::new(),
            "Save",
            move |this, name, _, cx| {
                if this.annotated_editor(cx).as_ref() != Some(&editor) {
                    return Err("The open scene changed.".into());
                }
                if name.trim().is_empty() {
                    return Err("Give the version a name.".into());
                }
                Self::keep_version(&editor, name.trim(), cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    fn keep_version(editor: &Entity<ProseEditor>, name: &str, cx: &mut Context<Self>) {
        editor.update(cx, |editor, cx| {
            let version = Annotation::version(name, editor.text(cx));
            let at = editor.cursor(cx);
            editor.add_annotation(version, Some(at..at), cx);
        });
    }

    pub(super) fn show_cuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.annotated_editor(cx) else {
            return self.report("Open a scene to see its cuts.".into(), cx);
        };
        let mut cuts: Vec<_> = editor.read(cx).annotations().iter().filter(|(a, _)| a.is_cut()).collect();
        if cuts.is_empty() {
            return self.report("Use Move selection to cuts or Save scene version first.".into(), cx);
        }
        cuts.reverse();
        let (ids, items): (Vec<_>, Vec<_>) = cuts
            .into_iter()
            .map(|(cut, place)| {
                let kind = if cut.kind == Kind::Cut { "Passage" } else { "Scene version" };
                let lost = if place.is_none() { " · Place lost" } else { "" };
                let detail = format!("{kind} · {}{lost}", time_label(&cut.created));
                (cut.id.clone(), PickerItem::new(excerpt(&cut.body, 90)).detail(detail))
            })
            .unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Scene cuts · Compare with the draft…",
            items,
            move |ix, window, cx| {
                let Some(id) = ids.get(ix) else { return };
                // The project may have closed with the picker.
                this.update(cx, |ws, cx| ws.preview_cut(&editor, id, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn preview_cut(&mut self, editor: &Entity<ProseEditor>, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let live = editor.read(cx);
        let Some(cut) = live.annotations().get(id).filter(|_| self.annotated_editor(cx).as_ref() == Some(editor)) else {
            return self.report("The scene or its cuts changed. Open Cuts again.".into(), cx);
        };
        let Some(copy) = cut.cut_text().map(str::to_owned) else {
            return self.report("The saved text is missing.".into(), cx);
        };
        let draft = live.text(cx);
        let edit = live.annotations().restore_cut(id, &draft);
        let diff = edit.as_ref().ok().map(|edit| diff::lines(&draft, &edit.apply(&draft)));
        let version = cut.kind == Kind::SceneVersion;
        let title = if version { format!("Cuts · {}", excerpt(&cut.body, 48)) } else { "Cuts · Passage".into() };
        let place = live.annotations().range(id);
        let preview = Rc::new(Preview { editor: editor.clone(), cut: cut.clone(), draft, edit });
        let input = cx.new(|cx| TextareaState::new(window, cx).rows(5).default_value(copy));
        let this = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let muted = cx.theme().muted_foreground;
            let detail = match &preview.edit {
                Err(why) => *why,
                Ok(_) if version => "Restoring replaces the prose and saves the current draft in Cuts first.",
                Ok(_) => "Restoring puts the passage back at its marker. Comments stay with the scene.",
            };
            let copy = input.clone();
            let on_copy = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let text = copy.read(cx).value().to_string();
                let range = copy.read(cx).selected_range();
                let chosen = text.get(range).filter(|s| !s.is_empty()).unwrap_or(&text).to_owned();
                cx.write_to_clipboard(crate::editor::copied(chosen));
            };
            let (delete_ws, delete_editor, delete_id) = (this.clone(), preview.editor.clone(), preview.cut.id.clone());
            let footer = DialogFooter::new()
                .child(DialogClose::new().trigger(|button| button.label("Close")))
                .child(
                    div().debug_selector(|| "delete-cut".into()).child(
                        Button::new("cut-delete")
                            .ghost()
                            .danger()
                            .label("Delete")
                            .tooltip("Permanently delete this scene cut")
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                delete_ws
                                    .update(cx, |ws, cx| ws.confirm_delete_cut(&delete_editor, &delete_id, window, cx))
                                    .ok();
                            }),
                    ),
                )
                .when_some(place.clone(), |bar, range| {
                    let (this, preview) = (this.clone(), preview.clone());
                    bar.child(Button::new("cut-jump").ghost().label("Jump to").on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        // The workspace may have gone with the dialog.
                        this.update(cx, |ws, cx| {
                            if ws.check_preview(&preview, cx) {
                                ws.leave_place(cx);
                                preview.editor.update(cx, |e, cx| {
                                    e.set_cursor(range.start, window, cx);
                                    e.focus(window, cx);
                                });
                            }
                        })
                        .ok();
                    }))
                })
                .child(
                    div().debug_selector(|| "copy-cut".into()).child(
                        Button::new("cut-copy")
                            .outline()
                            .label("Copy")
                            .tooltip("Copy selection or all saved text")
                            .on_click(on_copy),
                    ),
                )
                .when(preview.edit.is_ok(), |bar| {
                    let (this, preview) = (this.clone(), preview.clone());
                    bar.child(
                        div().debug_selector(|| "restore-cut".into()).child(
                            Button::new("cut-restore")
                                .primary()
                                .label(if version { "Restore version" } else { "Restore passage" })
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    // The project may have closed in the meantime.
                                    this.update(cx, |ws, cx| ws.restore_preview(&preview, window, cx)).ok();
                                }),
                        ),
                    )
                });
            dialog
                .title(title.clone())
                .w(px(660.))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("Outside exports and word counts · Select any part to copy"),
                        )
                        .child(Textarea::new(&input).readonly(true))
                        .child(div().text_sm().child(detail))
                        .when_some(diff.as_ref(), |body, diff| {
                            body.child(
                                div().text_xs().text_color(muted).child("Current draft (−) and restored draft (+)"),
                            )
                            .child(
                                div()
                                    .max_h(px(210.))
                                    .pr_3()
                                    .child(diff_view::prose(diff, cx))
                                    .overflow_y_scrollbar()
                                    .id("cut-diff"),
                            )
                        }),
                )
                .footer(footer)
        });
    }

    pub(super) fn confirm_delete_cut(
        &mut self,
        editor: &Entity<ProseEditor>,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cut) = editor.read(cx).annotations().get(id).filter(|a| a.is_cut()).cloned() else {
            return self.report("The scene or its cuts changed. Open Scene cuts again.".into(), cx);
        };
        let is_version = cut.kind == Kind::SceneVersion;
        let title = if is_version {
            format!("Delete version “{}”?", excerpt(&cut.body, 40))
        } else {
            "Delete this scene cut?".to_owned()
        };
        let description = if is_version {
            format!(
                "The saved version “{}” will be permanently removed from Scene cuts. This can’t be undone.",
                excerpt(&cut.body, 80)
            )
        } else {
            format!(
                "The saved passage “{}” will be permanently removed from Scene cuts. This can’t be undone.",
                excerpt(&cut.body, 80)
            )
        };
        let (ws, editor, id) = (cx.entity().downgrade(), editor.clone(), cut.id);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (ws, editor, id) = (ws.clone(), editor.clone(), id.clone());
            alert
                .confirm()
                .title(title.clone())
                .description(description.clone())
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    ws.update(cx, |ws, cx| {
                        if ws.annotated_editor(cx).as_ref() != Some(&editor) {
                            ws.report("The scene changed. Open Scene cuts again.".into(), cx);
                            return;
                        }
                        editor.update(cx, |e, cx| e.remove_annotation(&id, cx));
                        ws.report_info("Deleted scene cut".into(), None, cx);
                    })
                    .ok();
                    true
                })
        });
    }

    fn check_preview(&mut self, preview: &Preview, cx: &mut Context<Self>) -> bool {
        let editor = preview.editor.read(cx);
        let notes = editor.annotations();
        let id = &preview.cut.id;
        if self.annotated_editor(cx).as_ref() != Some(&preview.editor)
            || editor.text(cx) != preview.draft
            || notes.get(id) != Some(&preview.cut)
            || notes.restore_cut(id, &preview.draft) != preview.edit
        {
            self.report("The scene changed. Compare the cut again.".into(), cx);
            return false;
        }
        true
    }

    fn restore_preview(&mut self, preview: &Preview, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(edit) = &preview.edit else { return };
        if !self.check_preview(preview, cx) {
            return;
        }
        let op = if preview.cut.kind == Kind::SceneVersion {
            Self::keep_version(&preview.editor, "Before restoring", cx);
            if !self.save_to_leave(cx) {
                return;
            }
            Operation::Version
        } else {
            Operation::Insert(edit.range.start..edit.range.start + edit.text.len())
        };
        preview.editor.update(cx, |editor, cx| {
            editor.edit_cut(edit.clone(), op, window, cx);
            editor.focus(window, cx);
        });
    }
}
