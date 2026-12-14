//! The state menu: setting or removing the selected character's change at
//! the scrubber's step, and the menu under the selected cell that offers
//! the states.

use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::knowledge::Step;
use longhand_core::story::records::KnowledgeState;

use super::{Colors, KnowledgeView, StoryEvent, model};
use crate::story::colors::{state_color, state_icon};

impl KnowledgeView {
    /// Set the selected character's state at the current step, and ask the
    /// workspace to save the fact.
    pub(super) fn set_state(&mut self, state: KnowledgeState, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
        let (Some(fact), Some(who)) = (self.selected_fact(), self.selected_character()) else { return };
        let knowledge = &self.matrix.order(self.order).knowledge;
        if let Some(fact) = model::set_state(fact, &who.who, knowledge, self.step, state) {
            cx.emit(StoryEvent::SaveFact(fact));
        }
    }

    pub(super) fn remove_change(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
        let (Some(fact), Some(who)) = (self.selected_fact(), self.selected_character()) else { return };
        let knowledge = &self.matrix.order(self.order).knowledge;
        if let Some(fact) = model::remove_change(fact, &who.who, knowledge, self.step) {
            cx.emit(StoryEvent::SaveFact(fact));
        }
    }

    /// Whether the selected character has a change at the current step.
    pub(super) fn has_change_here(&self) -> bool {
        let (Some(fact), Some(who)) = (self.selected_fact(), self.selected_character()) else { return false };
        model::change_at(&self.matrix.order(self.order).knowledge, fact, &who.who, self.step).is_some()
    }

    pub(super) fn menu_len(&self) -> usize {
        KnowledgeState::ALL.len() + usize::from(self.has_change_here())
    }

    pub(super) fn open_menu(&mut self, cx: &mut Context<Self>) {
        let (Some(row), Some(col)) = (Some(self.selection.row), self.selection.col) else { return };
        if row >= self.matrix.facts.len() {
            return;
        }
        let state = self.matrix.cell(self.order, row, col, self.step).state;
        self.menu = Some(KnowledgeState::ALL.iter().position(|s| *s == state).unwrap_or(0));
        self.scroll_to_selection();
        cx.notify();
    }

    pub(super) fn pick_menu_item(&mut self, item: usize, cx: &mut Context<Self>) {
        match KnowledgeState::ALL.get(item) {
            Some(state) => self.set_state(*state, cx),
            None => self.remove_change(cx),
        }
    }

    /// The menu of states, under the selected cell.
    pub(super) fn render_menu(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let highlighted = self.menu.unwrap_or(0);
        let (Some(row), Some(col)) = (Some(self.selection.row), self.selection.col) else {
            return div().into_any_element();
        };
        let Some(who) = self.matrix.characters.get(col).map(|c| c.name.clone()) else {
            return div().into_any_element();
        };
        let current = self.matrix.cell(self.order, row, col, self.step).state;
        let at = match (self.current_step(), self.matrix.order(self.order).steps.get(self.step)) {
            (Some(Step::Start) | None, _) | (_, None) => "from the start".to_owned(),
            (Some(_), Some(info)) => format!("at {}", info.title),
        };
        let item = |ix: usize, key: String, icon: Option<(&'static str, Hsla)>, label: String, check: bool| {
            h_flex()
                .id(("knowledge-menu-item", ix))
                .debug_selector(move || format!("knowledge-menu-{ix}"))
                .px_2()
                .py_0p5()
                .mx_1()
                .gap_2()
                .rounded_sm()
                .text_sm()
                .cursor_pointer()
                .when(ix == highlighted, |this| this.bg(c.selected))
                .when(ix != highlighted, |this| this.hover(|s| s.bg(c.hover)))
                .child(div().w(px(14.)).text_xs().text_color(c.muted).child(key))
                .child(
                    div()
                        .w(px(16.))
                        .flex()
                        .justify_center()
                        .children(icon.map(|(i, color)| div().text_color(color).child(i))),
                )
                .child(div().flex_1().child(label))
                .when(check, |this| this.child(Icon::new(IconName::Check).xsmall().text_color(c.muted)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick_menu_item(ix, cx)))
        };
        let mut items: Vec<AnyElement> = KnowledgeState::ALL
            .iter()
            .enumerate()
            .map(|(ix, state)| {
                let icon = (state_icon(*state), state_color(*state, cx));
                item(ix, (ix + 1).to_string(), Some(icon), state.label().to_owned(), *state == current)
                    .into_any_element()
            })
            .collect();
        if self.has_change_here() {
            items.push(div().my_1().h(px(1.)).bg(c.border).into_any_element());
            let ix = KnowledgeState::ALL.len();
            items.push(item(ix, String::new(), None, "Remove the change here".into(), false).into_any_element());
        }
        let menu = v_flex()
            .id("knowledge-menu")
            .debug_selector(|| "knowledge-menu".into())
            .w(px(240.))
            .py_1()
            .bg(c.popover)
            .border_1()
            .border_color(c.border)
            .rounded_md()
            .shadow_lg()
            .text_color(c.fg)
            .occlude()
            .child(div().px_3().pt_0p5().pb_1().text_xs().text_color(c.muted).child(format!("{who}, {at}")))
            .children(items)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }));
        deferred(anchored().offset(point(px(0.), px(2.))).snap_to_window_with_margin(px(8.)).child(menu))
            .with_priority(1)
            .into_any_element()
    }
}
