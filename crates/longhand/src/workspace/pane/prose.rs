//! Manuscript controls in a pane title bar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Pane, Workspace};
use crate::manuscript::ManuscriptDoc;
use crate::workspace::drafting::{AssignHints, DraftPosition, NewDraftPeer, SplitInto, SplitMenu};
use crate::workspace::SplitScene;
use crate::workspace::{Doc, reading_mode::ReadingMode};

impl Workspace {
    pub(super) fn prose_header(
        &self,
        pane: &Pane,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let open = pane.open.as_ref()?;
        let (id, editor, child) = match &open.doc {
            Doc::Document(editor) => (open.document_id(), Some(editor.clone()), None),
            Doc::Manuscript(ManuscriptDoc::Reading(view)) => {
                let view = view.read(cx);
                (view.top_document(), view.active_editor(), view.header_child())
            }
            Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Research(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Import(_)
            | Doc::Manuscript(
                ManuscriptDoc::Corkboard(_) | ManuscriptDoc::Outline(_) | ManuscriptDoc::Threads(_),
            ) => {
                return None;
            }
        };
        if let Some(id) = id {
            let position = editor.map_or(DraftPosition::New, |editor| {
                let editor = editor.read(cx);
                editor.draft_position(&editor.selection(cx))
            });
            let hint = self.project.drafting_hint(id);
            let label = crate::workspace::drafting::label(hint);
            let split = SplitMenu::for_document(&self.project, id, position);
            let target = id.clone();
            let focus = pane.focus.clone();
            let button = Button::new("reading-header-new")
                .debug_selector(|| "reading-header-new".into())
                .icon(IconName::Plus)
                .accessibility_label(label.clone())
                .tooltip(crate::keys::tooltip(&label, &NewDraftPeer, cx))
                .when(width >= px(575.), |button| button.label(label))
                .on_click(cx.listener(move |ws, _, window, cx| {
                    if ws.pane.focus == focus && ws.draft_target(cx).as_ref() == Some(&target) {
                        ws.new_draft_peer(window, cx);
                    }
                }));
            let target = id.clone();
            let focus = pane.focus.clone();
            let action: &dyn Action = if split.peer { &SplitScene } else { &SplitInto };
            let cut = Button::new("reading-header-split")
                .debug_selector(|| "reading-header-split".into())
                .icon(IconName::Scissors)
                .accessibility_label(split.label())
                .tooltip(crate::keys::tooltip(&split.label(), action, cx))
                .when(width >= px(575.), |button| button.label("Split"))
                .on_click(cx.listener(move |ws, _, window, cx| {
                    if ws.pane.focus == focus && ws.split_place(cx).is_some_and(|(id, _)| id == target) {
                        if split.peer {
                            ws.split_drafting(longhand_core::project::drafting::Split::Peer, window, cx);
                        } else {
                            ws.choose_split(&SplitInto, window, cx);
                        }
                    }
                }));
            let workspace = cx.weak_entity();
            let target = id.clone();
            let focus = pane.focus.clone();
            let new =
                DropdownButton::new("draft-actions")
                    .outline().xsmall()
                    .disabled(position == DraftPosition::Unavailable)
                    .button(button)
                    .menu_accessibility_label("New options")
                    .dropdown_menu(move |mut menu, _, cx| {
                        let Some(ws) = workspace.upgrade() else { return menu };
                        let ws = ws.read(cx);
                        if ws.pane.focus != focus || ws.draft_target(cx).as_ref() != Some(&target) {
                            return menu;
                        }
                        let choices = ws.draft_choices(&target, cx);
                        for (label, action) in choices.new {
                            menu = menu.menu(label, action);
                        }
                        if choices.assign_hints {
                            menu = menu.separator().menu("Assign collation hints…", Box::new(AssignHints));
                        }
                        menu
                    });
            let workspace = cx.weak_entity();
            let target = id.clone();
            let focus = pane.focus.clone();
            let split = DropdownButton::new("split-actions")
                .outline().xsmall()
                .disabled(!split.enabled)
                .button(cut)
                .menu_accessibility_label("Split options")
                .dropdown_menu(move |mut menu, _, cx| {
                    let Some(ws) = workspace.upgrade() else { return menu };
                    let ws = ws.read(cx);
                    if ws.pane.focus == focus && ws.draft_target(cx).as_ref() == Some(&target) {
                        for (label, action) in ws.split_menu(cx).choices() {
                            menu = menu.menu(label, action);
                        }
                    }
                    menu
                });
            return Some(h_flex().flex_none().gap_1().child(new).child(split));
        }
        Some(
            h_flex()
                .flex_none()
                .gap_1()
                .when_some(child, |row, (level, name)| {
                    let label = format!("New {name}");
                    row.child(
                        Button::new("reading-header-new")
                            .debug_selector(|| "reading-header-new".into())
                            .xsmall()
                            .outline()
                            .icon(IconName::Plus)
                            .tooltip(label.clone())
                            .when(width >= px(430.), |button| button.label(label))
                            .on_click(cx.listener(move |ws, _, window, cx| {
                                ws.new_child_from_reader(&level, window, cx);
                            })),
                    )
                })
        )
    }

    pub(super) fn reading_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("reading-mode")
            .debug_selector(|| "open-reading-mode".into())
            .xsmall()
            .ghost()
            .icon(IconName::Glasses)
            .accessibility_label("Reading mode")
            .tooltip(crate::keys::tooltip("Reading mode", &ReadingMode, cx))
            .on_click(cx.listener(|ws, _, window, cx| {
                ws.on_reading_mode(&ReadingMode, window, cx)
            }))
    }
}
