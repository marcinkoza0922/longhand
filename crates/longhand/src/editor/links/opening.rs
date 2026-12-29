//! Opening the entry that a linked name in the text is about, from the
//! keyboard, a direct `Ctrl+click` on the name in prose, or its card: in this
//! pane, or in the other (`docs/design/ui/side-by-side.md`).

use gpui_kit::*;
use longhand_core::Slug;

use super::Target;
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

    /// Direct `Ctrl+click` (or `⌘+click` on macOS) on an underlined Codex name
    /// in prose opens the entry immediately without waiting for the hover card.
    /// Holding `Shift` opens it in the other pane.
    pub(in crate::editor) fn on_link_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left || !event.modifiers.secondary(cx) || !self.visibility.links() {
            return;
        }
        if self.open_web_at(event.position, cx) {
            cx.stop_propagation();
            window.prevent_default();
            return;
        }
        match self.target_at_point(event.position, cx) {
            Some(Target::Entity { id, .. }) => {
                cx.stop_propagation();
                window.prevent_default();
                self.open_linked(id, event.modifiers.shift, cx);
            }
            Some(target @ Target::Ambiguous { .. }) => {
                cx.stop_propagation();
                window.prevent_default();
                self.show_card(target, cx);
            }
            _ => {}
        }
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
