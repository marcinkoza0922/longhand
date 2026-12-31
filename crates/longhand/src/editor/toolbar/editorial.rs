//! Passage actions for the current draft pane, separate from manuscript formatting.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{SceneEditor, button, control, group};
use crate::editor::annotations::{AddComment, AddProvisionalText, AddTodoText, MarkAsProvisional, MarkAsTodo};
use crate::editor::annotations::AddSuggestion;
use crate::workspace::{NewFinding,AddToFinding};
use crate::editor::marks::MarkKind;

const COMMENT: (&str, &dyn Action) = ("Add comment…", &AddComment);
const SUGGEST: (&str, &dyn Action) = ("Suggest change…", &AddSuggestion);
const REPORT: (&str, &dyn Action) = ("Report issue…", &NewFinding);
const ADD: (&str, &dyn Action) = ("Add to issue…", &AddToFinding);

impl SceneEditor {
    pub(in crate::editor) fn feedback_menu(&self, prose: crate::editor::ProseSelection) -> Vec<(SharedString, Box<dyn Action>)> {
        let entry = self.suggesting_in_entry();
        let passage = (prose.scene || entry) && prose.nonblank;
        [
            (prose.comment || entry && passage, COMMENT),
            (prose.scene || prose.insertion || entry, SUGGEST),
            (passage, REPORT),
            (passage, ADD),
        ]
        .into_iter()
        .filter(|(enabled, _)| *enabled)
        .map(|(_, (label, action))| (label.into(), action.boxed_clone()))
        .collect()
    }

    pub(in crate::editor) fn suggesting_button(&self, cx: &Context<Self>) -> Button {
        let focus = self.state.read(cx).focus_handle(cx);
        let active = self.suggesting();
        crate::choice_button::toolbar_toggle("suggesting", if active { "Suggesting" } else { "Editing" }, active)
            .w(rems(8.))
            .debug_selector(|| "suggesting".into())
            .tab_stop(false)
            .disabled(!self.can_suggest())
            .tooltip(if active { "Switch to Editing" } else { "Switch to Suggesting" })
            .on_click(move |_, window, cx| {
                focus.focus(window, cx);
                window.dispatch_action(Box::new(crate::workspace::suggesting::Suggesting), cx);
            })
    }

    pub(super) fn editorial_toolbar(&self, available: f32, cx: &Context<Self>) -> Div {
        let compact = available < super::NARROW;
        // Center the space reserved for the controls so wrapping either mode
        // leaves the mode button at the same horizontal position.
        const EDITORIAL_WIDTH: f32 = 48.;
        let focus = self.state.read(cx).focus_handle(cx);
        let enabled = self.annotations.enabled() && !self.read_only;
        let prose = self.selected_prose(cx);
        let selected = prose.scene;
        let comment = button("editorial-comment", MarkKind::Comment.icon(), COMMENT.0, COMMENT.1, &focus, cx)
            .disabled(!enabled || !prose.comment)
            .when(!prose.comment, |b| b.tooltip("Place the cursor on a word or select text"))
            .when(!compact, |b| b.label("Comment…"));
        let bar = h_flex()
            .debug_selector(|| "editorial-toolbar".into())
            .flex_none()
            .w_full()
            .flex_wrap()
            .justify_start()
            .gap_1()
            .p_1()
            .pl(rems(((available - EDITORIAL_WIDTH) / 2.).max(0.25)))
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .child(self.suggesting_button(cx))
            .child(control("editorial-comment", comment));
        let opacity = self.toolbar_motion.appearance();
        let bar = if self.suggesting() {
            let feedback = |id, icon, (title, action): (&'static str, &dyn Action)| {
                control(id, button(id, icon, title, action, &focus, cx).label(title).disabled(!enabled))
            };
            bar.child(feedback("editorial-suggest", MarkKind::Suggestion.icon(), SUGGEST).opacity(opacity))
                .child(feedback("editorial-report", IconName::CircleAlert, REPORT).opacity(opacity))
                .child(feedback("editorial-add", IconName::Plus, ADD).opacity(opacity))
        } else {
            self.editing_controls(bar, opacity, &focus, selected, compact, cx)
        };
        bar.child(group(cx).child(self.highlight_controls(focus, enabled, compact, cx)))
    }

    fn editing_controls(&self, bar: Div, opacity: f32, focus: &FocusHandle, selected: bool, compact: bool, cx: &Context<Self>) -> Div {
        let enabled = self.annotations.enabled() && !self.read_only;
        let editor=cx.weak_entity();
        let target=focus.clone();
        let more=Button::new("editorial-more").small().ghost().label("More").opacity(opacity).dropdown_caret(true)
            .disabled(!enabled)
            .dropdown_menu(move |menu,_,cx|{
                let handle=menu.focus_handle(cx);
                editor.update(cx,|e,cx|e.keep_selection_with(Some(handle),cx)).ok();
                menu.action_context(target.clone())
                    .menu(SUGGEST.0, SUGGEST.1.boxed_clone())
                    .menu(REPORT.0, REPORT.1.boxed_clone())
                    .menu(ADD.0, ADD.1.boxed_clone())
            });
        let todo: (&str, &dyn Action) = if selected {
            ("Mark as TODO…", &MarkAsTodo)
        } else {
            ("Add TODO text…", &AddTodoText)
        };
        let provisional: (&str, &dyn Action) = if selected {
            ("Mark as provisional…", &MarkAsProvisional)
        } else {
            ("Add provisional text…", &AddProvisionalText)
        };
        let marks = if compact {
            let editor = cx.weak_entity();
            let target = focus.clone();
            let menu = Button::new("editorial-mark")
                .small()
                .ghost()
                .label("Mark")
                .disabled(!enabled)
                .dropdown_caret(true)
                .dropdown_menu(move |menu, _, cx| {
                    let handle = menu.focus_handle(cx);
                    if let Some(editor) = editor.upgrade() {
                        editor.update(cx, |e, cx| e.keep_selection_with(Some(handle), cx));
                    }
                    menu.action_context(target.clone())
                        .menu_with_icon(todo.0, MarkKind::Todo.icon(), todo.1.boxed_clone())
                        .menu_with_icon(provisional.0, MarkKind::Provisional.icon(), provisional.1.boxed_clone())
                });
            group(cx).child(control("editorial-mark", menu))
        } else {
            let mark = |id, kind: MarkKind, label, (title, action): (&'static str, &dyn Action)| {
                control(id, button(id, kind.icon(), title, action, focus, cx).label(label).disabled(!enabled))
            };
            group(cx)
                .child(mark("editorial-todo", MarkKind::Todo, "TODO…", todo))
                .child(mark("editorial-provisional", MarkKind::Provisional, "Provisional…", provisional))
        };
        bar.child(marks.opacity(opacity)).child(more)
    }
}
