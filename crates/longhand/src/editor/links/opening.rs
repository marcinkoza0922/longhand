//! Opening the entry that a linked name in the text is about, from the
//! keyboard or its card: in this pane, or in the other
//! (`docs/design/ui/side-by-side.md`).

use gpui_kit::*;
use longhand_core::Slug;

use super::super::{GoToEntity, GoToEntityToSide, SceneEditor, SceneEditorEvent};

impl SceneEditor {
    /// `GoToEntity`: open the entity named at the cursor (the start of the
    /// selection). On an ambiguous name, show its candidates instead.
    pub(in crate::editor) fn on_go_to_entity(&mut self, _: &GoToEntity, _: &mut Window, cx: &mut Context<Self>) {
        self.open_at_cursor(false, cx);
    }

    pub(in crate::editor) fn on_go_to_entity_to_side(
        &mut self,
        _: &GoToEntityToSide,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_at_cursor(true, cx);
    }

    fn open_at_cursor(&mut self, to_side: bool, cx: &mut Context<Self>) {
        let offset = self.state.read(cx).selected_range().start;
        if let Some(id) = self.mention_at(offset) {
            self.open_linked(id, to_side, cx);
        } else if let Some(target) = self.links.as_ref().and_then(|l| l.target_at(offset)) {
            self.hover.task = None;
            self.hover.card = Some(target);
            cx.notify();
        }
    }

    /// A click on a card: with `Ctrl` it opens to the side.
    pub(super) fn open_from_card(&mut self, id: Slug, click: &ClickEvent, cx: &mut Context<Self>) {
        let to_side = click.modifiers().secondary(cx);
        self.open_linked(id, to_side, cx);
    }

    fn open_linked(&mut self, id: Slug, to_side: bool, cx: &mut Context<Self>) {
        self.hide_card(cx);
        cx.emit(SceneEditorEvent::OpenEntity { id, to_side });
    }
}
