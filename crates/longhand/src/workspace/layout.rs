//! Writing and Reviewing share the open documents. Only the panels, marks
//! and prose spacing change when the writer switches layouts.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

use super::Workspace;
use crate::bottom_panel::Tab;
use crate::inspector::InspectorTab;
use crate::ui_state::{Layout, LayoutState, Spacing};

mod spacing;

actions!(workspace, [WritingLayout, ReviewingLayout, SwitchLayout, LayoutSpacing]);

impl LayoutState {
    pub(super) fn tab(&self) -> Tab {
        self.bottom_tab.as_deref().and_then(Tab::from_key).unwrap_or(Tab::Review)
    }

    pub(super) fn inspector_tab(&self) -> InspectorTab {
        self.inspector_tab.as_deref().and_then(InspectorTab::from_key).unwrap_or_default()
    }
}

impl Workspace {
    pub(super) fn layout_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(
            cx.listener(|this, _: &WritingLayout, window, cx| this.switch_layout(Layout::Writing, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &ReviewingLayout, window, cx| this.switch_layout(Layout::Reviewing, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &SwitchLayout, window, cx| this.switch_layout(this.layout.other(), window, cx)),
        )
        .on_action(cx.listener(Self::on_layout_spacing))
    }

    /// Save the writer's choices, even while focus mode covers them.
    pub(super) fn current_layout(&self, cx: &App) -> LayoutState {
        let (binder, inspector, show_bottom_panel) = self.chosen_panels();
        let mut current = LayoutState {
            hide_binder: !binder,
            hide_inspector: !inspector,
            show_bottom_panel,
            bottom_tab: Some(self.bottom_panel.read(cx).tab().key().to_owned()),
            inspector_tab: Some(self.inspector.read(cx).tab().key().to_owned()),
            marks: self.chosen_marks(),
            spacing: Spacing::get(cx),
            ..LayoutState::default()
        };
        self.panels.save_to(&mut current);
        current
    }

    fn keep_places(&self, cx: &mut Context<Self>) {
        for editor in self.prose_editors(cx) {
            editor.update(cx, |editor, cx| editor.keep_place_on_reflow(cx));
        }
    }

    fn switch_layout(&mut self, layout: Layout, window: &mut Window, cx: &mut Context<Self>) {
        if layout == self.layout {
            return;
        }
        self.keep_places(cx);
        let current = self.current_layout(cx);
        let next = std::mem::replace(&mut self.other_layout, current);
        self.layout = layout;
        cx.set_global(layout);
        cx.set_global(next.spacing);
        self.marks = next.marks;
        self.show_binder = !next.hide_binder;
        self.show_inspector = !next.hide_inspector;
        self.show_bottom_panel = next.show_bottom_panel;
        self.panels.restore(&next, cx);
        self.pane.inspector_anyway = false;
        if let Some(beside) = self.beside.as_mut() {
            beside.inspector_anyway = false;
        }
        self.refocus_layout(cx);
        self.sync_marks(cx);
        self.inspector_dirty = true;

        let panel = self.bottom_panel.read(cx);
        let leaving_tab = !self.show_bottom_panel || panel.tab() != next.tab();
        let return_to_document = (leaving_tab && panel.focus_handle(cx).contains_focused(window, cx))
            || (!self.inspector_shown() && self.inspector.read(cx).contains_focus(window, cx))
            || (!self.show_binder
                && (self.binder.focus_handle(cx).contains_focused(window, cx)
                    || self.binder_filter.focus_handle(cx).contains_focused(window, cx)));
        self.bottom_panel.update(cx, |panel, cx| panel.set_tab(next.tab(), cx));
        self.inspector.update(cx, |inspector, cx| inspector.set_tab(next.inspector_tab(), cx));
        if self.show_bottom_panel {
            self.history_changed(cx);
        }
        if return_to_document {
            self.focus_open(window, cx);
        }
        self.persist_ui_state(cx);
        cx.refresh_windows();
    }

    fn set_layout_spacing(&self, spacing: Spacing, cx: &mut Context<Self>) {
        if spacing != Spacing::get(cx) {
            self.keep_places(cx);
            cx.set_global(spacing);
            self.persist_ui_state(cx);
            cx.refresh_windows();
        }
    }

    pub(super) fn render_layout(&self, cx: &App) -> impl IntoElement + use<> {
        let tip = format!("Switch to the {} layout", self.layout.other().label());
        div().debug_selector(|| "layout".into()).flex_none().child(
            Button::new("layout")
                .ghost()
                .xsmall()
                .label(self.layout.label())
                .tooltip(crate::keys::tooltip(&tip, &SwitchLayout, cx))
                .on_click(|_, window, cx| window.dispatch_action(SwitchLayout.boxed_clone(), cx)),
        )
    }
}
