//! The knowledge matrix's keyboard actions and the mouse wheel over its
//! headers: moving the selection, stepping the scrubber, opening and
//! setting states.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::records::KnowledgeState;

use super::{
    Activate, Cancel, FirstFact, FirstStep, KnowledgeView, LastFact, LastStep, MoveDown, MoveLeft, MoveRight, MoveUp,
    OpenCharacter, OpenFact, RemoveChange, Selection, SetBelievesFalse, SetForgot, SetKnows, SetSuspects, SetUnaware,
    StepBack, StepForward, StoryEvent, SwitchOrder,
};
use crate::binder::BinderRef;

impl KnowledgeView {
    /// The wheel over the headers scrolls the grid.
    pub(super) fn on_header_wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height());
        let max = self.grid_scroll.max_offset();
        let offset = self.grid_scroll.offset() + delta;
        let clamp = |v: Pixels, max: Pixels| v.min(px(0.)).max(-max);
        self.grid_scroll.set_offset(point(clamp(offset.x, max.x), clamp(offset.y, max.y)));
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn on_move_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<Self>) {
        match self.menu {
            Some(item) => self.menu = Some(item.saturating_sub(1)),
            None => self.select(Selection { row: self.selection.row.saturating_sub(1), ..self.selection }, cx),
        }
        cx.notify();
    }

    pub(super) fn on_move_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<Self>) {
        match self.menu {
            Some(item) => self.menu = Some((item + 1).min(self.menu_len() - 1)),
            None => self.select(Selection { row: self.selection.row + 1, ..self.selection }, cx),
        }
        cx.notify();
    }

    pub(super) fn on_move_left(&mut self, _: &MoveLeft, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_none() {
            let col = self.selection.col.and_then(|c| c.checked_sub(1));
            self.select(Selection { col, ..self.selection }, cx);
        }
    }

    pub(super) fn on_move_right(&mut self, _: &MoveRight, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_none() {
            let col = Some(self.selection.col.map_or(0, |c| c + 1));
            self.select(Selection { col, ..self.selection }, cx);
        }
    }

    pub(super) fn on_first_fact(&mut self, _: &FirstFact, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection { row: 0, ..self.selection }, cx);
    }

    pub(super) fn on_last_fact(&mut self, _: &LastFact, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection { row: usize::MAX, ..self.selection }, cx);
    }

    pub(super) fn on_activate(&mut self, _: &Activate, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(group_ix) = self.selected_group_index() {
            self.toggle_group(group_ix, cx);
            return;
        }
        match (self.menu, self.selection.col) {
            (Some(item), _) => self.pick_menu_item(item, cx),
            (None, None) => self.open_fact(cx),
            (None, Some(_)) => self.open_menu(cx),
        }
    }

    pub(super) fn on_cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    pub(super) fn on_step_forward(&mut self, _: &StepForward, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(self.step + 1, cx);
    }

    pub(super) fn on_step_back(&mut self, _: &StepBack, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(self.step.saturating_sub(1), cx);
    }

    pub(super) fn on_first_step(&mut self, _: &FirstStep, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(0, cx);
    }

    pub(super) fn on_last_step(&mut self, _: &LastStep, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(usize::MAX, cx);
    }

    pub(super) fn on_switch_order(&mut self, _: &SwitchOrder, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_order(cx);
    }

    pub(super) fn on_open_fact(&mut self, _: &OpenFact, _: &mut Window, cx: &mut Context<Self>) {
        self.open_fact(cx);
    }

    pub(super) fn open_fact(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        if let Some(fact) = self.selected_fact() {
            cx.emit(StoryEvent::Open(BinderRef::Fact(fact.id.clone())));
        }
    }

    pub(super) fn on_open_character(&mut self, _: &OpenCharacter, _: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let entity = self.selected_character().filter(|c| !c.missing && !c.is_reader());
        if let Some(id) = entity.and_then(|c| Slug::new(&c.who).ok()) {
            cx.emit(StoryEvent::Open(BinderRef::Entity(id)));
        }
    }

    pub(super) fn on_set_unaware(&mut self, _: &SetUnaware, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Unaware, cx);
    }

    pub(super) fn on_set_suspects(&mut self, _: &SetSuspects, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Suspects, cx);
    }

    pub(super) fn on_set_knows(&mut self, _: &SetKnows, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Knows, cx);
    }

    pub(super) fn on_set_believes_false(&mut self, _: &SetBelievesFalse, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::BelievesFalse, cx);
    }

    pub(super) fn on_set_forgot(&mut self, _: &SetForgot, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Forgot, cx);
    }

    pub(super) fn on_remove_change(&mut self, _: &RemoveChange, _: &mut Window, cx: &mut Context<Self>) {
        self.remove_change(cx);
    }
}
