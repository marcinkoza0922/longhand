//! Drawing the scene editor: the formatting toolbar (rendered view), the
//! text column and the mark gutter.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Editor;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    GUTTER_RIGHT, InsertSceneBreak, SceneEditor, TEXT_PADDING, ToggleBold, ToggleItalic, ToggleQuote, ViewMode, marks,
    paragraph_spacing, prose_column_width, prose_font, prose_size,
};

fn toolbar_button(
    id: &'static str,
    icon: assets::IconName,
    tooltip: &'static str,
    action: impl Action + Clone,
    cx: &App,
) -> Button {
    let dispatch = action.boxed_clone();
    Button::new(id)
        .ghost()
        .small()
        .icon(icon)
        .tooltip(crate::keys::tooltip(tooltip, &action, cx))
        .on_click(move |_, window, cx| window.dispatch_action(dispatch.boxed_clone(), cx))
}

impl SceneEditor {
    /// The desk beside the sheet: a click there puts the keyboard in the
    /// text without moving the cursor, and the wheel scrolls the sheet.
    fn desk_side(&self, id: &'static str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity().downgrade();
        crate::page::desk_side(id, move |window, cx| {
            this.update(cx, |this, cx| this.focus(window, cx)).ok(); // gone with its window
        })
        .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
            let (size, line_height) = prose_size(cx);
            let delta = event.delta.pixel_delta(size * line_height).y;
            this.state.update(cx, |state, cx| state.scroll_by_y_f64(f64::from(delta), cx));
        }))
    }
}

impl Render for SceneEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_modal(cx);
        #[expect(clippy::float_cmp, reason = "detects a changed setting: any difference counts")]
        if self.paragraph_spacing != paragraph_spacing(cx)
            || self.title_rows != self.title_rows(cx)
            || self.draft_size != (prose_size(cx).0, prose_size(cx).1.to_bits(), prose_font(cx))
        {
            self.sync_spacing(cx);
        }
        self.sync_typewriter(window, cx);
        let key_context = self.key_context(cx);
        let theme = cx.theme();
        let toolbar = h_flex()
            .debug_selector(|| "format-toolbar".into())
            .flex_none()
            .justify_center()
            .gap_1()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .when(self.title.is_some(), |bar| bar
                .child(Button::new("fmt-style").ghost().small().label("Style…")
                    .on_click(|_,w,cx| w.dispatch_action(Box::new(super::draft::ChooseStyle), cx)))
                .child(Button::new("fmt-panel").ghost().small().label("Format…")
                    .on_click(|_,w,cx| w.dispatch_action(Box::new(super::draft::DraftFormat), cx))))
            .child(toolbar_button("fmt-italic", assets::IconName::Italic, "Italic", ToggleItalic, cx))
            .child(toolbar_button("fmt-bold", assets::IconName::Bold, "Bold", ToggleBold, cx))
            .child(toolbar_button("fmt-break", assets::IconName::SeparatorHorizontal, "Insert a scene break", InsertSceneBreak, cx))
            .child(toolbar_button("fmt-quote", assets::IconName::TextQuote, "Block quote", ToggleQuote, cx));

        let root = v_flex()
            .size_full()
            .key_context(key_context)
            .capture_key_down(cx.listener(Self::on_modal_key_down));
        let root = Self::diagnostic_actions(root, cx);
        let root = Self::prose_key_actions(root, cx);
        let root = Self::clipboard_actions(root, cx);
        let root = self.draft_actions(root, cx);
        let root = Self::revision_actions(root, cx);
        let root = Self::context_menu_actions(root, cx);
        let root = Self::to_codex_actions(root, cx);
        let this = cx.entity().downgrade();
        let column = prose_column_width(self.focus_mode, cx);
        // The title is an ordinary input, outside the prose and modal keys.
        let prose = Self::annotation_actions(Self::modal_actions(root, cx), cx)
            .on_action(cx.listener(Self::on_toggle_italic))
            .on_action(cx.listener(Self::on_toggle_bold))
            .on_action(cx.listener(Self::on_scene_break))
            .on_action(cx.listener(Self::on_toggle_quote))
            .on_action(cx.listener(Self::on_go_to_entity))
            .on_action(cx.listener(Self::on_go_to_entity_to_side))
            .capture_action(cx.listener(Self::on_backspace));
        v_flex().size_full()
            .when(self.view == ViewMode::Rendered && !self.focus_mode, |this| this.child(toolbar))
            .child(
                div()
                    .id("scene-text")
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .flex()
                    .justify_center()
                    .on_mouse_move(cx.listener(Self::on_pointer_move))
                    .on_hover(cx.listener(Self::on_text_hover))
                    .capture_any_mouse_down(cx.listener(Self::on_ruler_mouse_down))
                    .capture_any_mouse_down(cx.listener(Self::on_typewriter_mouse_down))
                    .capture_any_mouse_up(cx.listener(Self::on_typewriter_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_typewriter_mouse_up))
                    .child(crate::page::backdrop(column, cx))
                    .child(self.desk_side("desk-left", cx))
                    .child(
                    div().debug_selector(|| "sheet".into()).relative().h_full().w_full().max_w(column).child(
                        prose.child(Editor::new(&self.state)
                            .appearance(false)
                            .bordered(false)
                            .h_full()
                            .px(px(TEXT_PADDING))
                            .py_4()
                            .font_family(prose_font(cx))
                            .text_size(prose_size(cx).0)
                            .line_height(relative(prose_size(cx).1))
                            .context_menu(move |menu, _, cx| {
                                this.upgrade().map_or(menu, |editor| editor.read(cx).context_menu(cx))
                            })),
                    )
                    // After the editor, so it lays out from this frame's text.
                    .children(self.render_title(cx))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(GUTTER_RIGHT - marks::GUTTER_WIDTH))
                            .w(px(marks::GUTTER_WIDTH))
                            .child(self.render_gutter(cx)),
                    )
                    // Empty revision marks, over the text.
                    .child(div().absolute().top_0().bottom_0().left_0().right_0().child(self.render_caret_marks(cx))),
                )
                .child(self.desk_side("desk-right", cx)),
            )
            .children(self.render_card(window, cx))
    }
}
