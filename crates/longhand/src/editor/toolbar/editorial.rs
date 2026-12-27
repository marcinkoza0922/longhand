//! Passage actions for the current draft pane, separate from manuscript formatting.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{SceneEditor, button, control, group};
use crate::editor::annotations::{AddComment, AddProvisionalText, AddTodoText, MarkAsProvisional, MarkAsTodo};
use crate::editor::annotations::AddSuggestion;
use crate::workspace::{NewFinding,AddToFinding};
use crate::editor::{highlight, marks::MarkKind};

impl SceneEditor {
    pub(in crate::editor) fn suggesting_button(&self, cx: &Context<Self>) -> Button {
        let focus = self.state.read(cx).focus_handle(cx);
        let active = self.suggesting();
        let switch = if active { "icons/toggle-right.svg" } else { "icons/toggle-left.svg" };
        Button::new("suggesting").debug_selector(|| "suggesting".into()).small().outline().tab_stop(false)
            .child(Icon::empty().path(switch).small())
            .toggled(active)
            .label(if active { "Suggesting" } else { "Editing" })
            .when(active, |b| b.primary())
            .disabled(!self.can_suggest())
            .tooltip(if active { "Switch to Editing" } else { "Switch to Suggesting" })
            .on_click(move |_, window, cx| {
                focus.focus(window, cx);
                window.dispatch_action(Box::new(crate::workspace::suggesting::Suggesting), cx);
            })
    }

    pub(super) fn editorial_toolbar(&self, compact: bool, cx: &Context<Self>) -> Div {
        let focus = self.state.read(cx).focus_handle(cx);
        let enabled = self.annotations.enabled() && !self.read_only;
        let prose = self.selected_prose(cx);
        let selected = prose.scene;
        let comment = button("editorial-comment", MarkKind::Comment.icon(), "Add comment…", &AddComment, &focus, cx)
            .disabled(!enabled || !prose.comment)
            .when(!prose.comment, |b| b.tooltip("Place the cursor on a word or select text"))
            .when(!compact, |b| b.label("Comment…"));
        let bar = h_flex()
            .debug_selector(|| "editorial-toolbar".into())
            .flex_none()
            .w_full()
            .flex_wrap()
            .justify_center()
            .gap_1()
            .p_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .child(self.suggesting_button(cx))
            .child(control("editorial-comment", comment));
        let bar = if self.suggesting() {
            let feedback = |id, icon, title, action: &dyn Action| {
                control(id, button(id, icon, title, action, &focus, cx).label(title).disabled(!enabled))
            };
            bar.child(feedback("editorial-suggest", MarkKind::Suggestion.icon(), "Suggest change…", &AddSuggestion))
                .child(feedback("editorial-report", IconName::CircleAlert, "Report issue…", &NewFinding))
                .child(feedback("editorial-add", IconName::Plus, "Add to issue…", &AddToFinding))
        } else {
            self.editing_controls(bar, &focus, enabled, selected, compact, cx)
        };
        bar.child(group(cx).child(highlight::controls(
            focus, enabled, self.highlighting(cx), Some(cx.weak_entity()), self.highlight_target(cx).1, compact, cx,
        )))
    }

    fn editing_controls(&self, bar: Div, focus: &FocusHandle, enabled: bool, selected: bool, compact: bool, cx: &Context<Self>) -> Div {
        let editor=cx.weak_entity();
        let target=focus.clone();
        let more=Button::new("editorial-more").small().ghost().label("More").dropdown_caret(true)
            .disabled(!enabled)
            .dropdown_menu(move |menu,_,cx|{
                let handle=menu.focus_handle(cx);
                editor.update(cx,|e,cx|e.keep_selection_with(Some(handle),cx)).ok();
                menu.action_context(target.clone())
                    .menu("Suggest change…", Box::new(AddSuggestion))
                    .menu("Report issue…", Box::new(NewFinding))
                    .menu("Add to issue…",Box::new(AddToFinding))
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
        bar.child(marks).child(more)
    }
}
