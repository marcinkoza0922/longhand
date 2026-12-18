//! Drawing the scene editor, text column and mark gutter.

use gpui_kit::component::input::Editor;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    GUTTER_RIGHT, ProseKind, SceneEditor, SceneEditorEvent, TEXT_PADDING, marks,
    paragraph_spacing, prose_column_width, prose_font, prose_size,
};


impl SceneEditor {
    /// Auto-size vertically to full wrapped content inside a parent combined
    /// view (with Up/Down boundary crossing for multi-scene reading views).
    /// Implies `embedded = true`.
    pub fn set_inline(&mut self, inline: bool) {
        self.inline = inline;
        self.inline_boundaries = inline;
        if inline {
            self.embedded = true;
        }
    }

    /// Auto-size vertically to full wrapped content inside a single-document
    /// container such as an entity sheet (keeps normal Up/Down line movement).
    /// Keeps `embedded = true`.
    pub fn set_inline_document(&mut self, inline: bool) {
        self.inline = inline;
        self.inline_boundaries = false;
        self.embedded = true;
    }

    /// The active caret bounds in window coordinates after layout, if available.
    pub fn caret_bounds(&self, cx: &App) -> Option<Bounds<Pixels>> {
        self.state.read(cx).prepaint_caret_geometry().map(|g| g.cursor_bounds())
    }

    /// Measured or estimated pixel height for inline stacking.
    pub fn inline_height(&self, cx: &App) -> f32 {
        use longhand_core::num::LossyFrom as _;
        let (size, line_height) = prose_size(cx);
        let row_px = f32::from(size) * line_height;
        let min_h = row_px * 1.5 + 16.;
        let measured = self.state.read(cx).content_height_f64();
        if measured > 0. {
            (f32::lossy_from(measured) + 16.).max(min_h)
        } else {
            let lines = self.text.lines().count().max(1);
            (f32::lossy_from(lines) * row_px + 24.).max(min_h)
        }
    }

    /// Set the cursor to the very end of the text and focus the editor.
    pub fn focus_at_end(&self, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.text.len();
        self.focus(window, cx);
        self.set_cursor(len, window, cx);
    }

    /// Set the cursor to `offset` and focus the editor.
    pub fn focus_at(&self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.focus(window, cx);
        self.set_cursor(offset, window, cx);
    }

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
    fn on_inline_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.inline || self.modal.mode != super::modal::Mode::Insert {
            return;
        }
        if event.keystroke.modifiers.modified() {
            return;
        }
        let cursor = self.cursor(cx);
        match event.keystroke.key.as_str() {
            "up" if self.text.get(..cursor).is_none_or(|before| !before.contains('\n')) => {
                cx.stop_propagation();
                cx.emit(SceneEditorEvent::BoundaryUp);
            }
            "down" if self.text.get(cursor..).is_none_or(|after| !after.contains('\n')) => {
                cx.stop_propagation();
                cx.emit(SceneEditorEvent::BoundaryDown);
            }
            _ => {}
        }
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
        if !self.inline {
            self.sync_typewriter(window, cx);
        }
        let key_context = self.key_context(cx);

        let root = v_flex()
            .size_full()
            .key_context(key_context)
            .capture_key_down(cx.listener(Self::on_modal_key_down))
            .when(self.inline && self.inline_boundaries, |this| {
                this.capture_key_down(cx.listener(Self::on_inline_key_down))
            });
        let root = Self::diagnostic_actions(root, cx);
        let root = Self::prose_key_actions(root, cx);
        let root = Self::clipboard_actions(root, cx);
        let root = self.draft_actions(root, cx);
        let root = Self::revision_actions(root, cx);
        let root = Self::context_menu_actions(root, cx);
        let root = Self::to_codex_actions(root, cx);
        let this = cx.entity().downgrade();
        let column = prose_column_width(self.focus_mode, window, cx);
        // The title is an ordinary input, outside the prose and modal keys.
        let prose = Self::annotation_actions(Self::modal_actions(root, cx), cx)
            .on_action(cx.listener(Self::on_toggle_italic))
            .on_action(cx.listener(Self::on_toggle_bold))
            .on_action(cx.listener(Self::on_scene_break))
            .on_action(cx.listener(Self::on_toggle_quote))
            .on_action(cx.listener(Self::on_go_to_entity))
            .on_action(cx.listener(Self::on_go_to_entity_to_side))
            .capture_action(cx.listener(Self::on_backspace));
        if self.inline {
            let height = self.inline_height(cx);
            if (height - self.inline_height).abs() > 0.5 {
                self.inline_height = height;
                cx.emit(SceneEditorEvent::HeightChanged);
            }
            return v_flex()
                .w_full()
                .h(px(height))
                .relative()
                .child(
                    div()
                        .id("inline-scene-text")
                        .relative()
                        .size_full()
                        .on_mouse_move(cx.listener(Self::on_pointer_move))
                        .on_hover(cx.listener(Self::on_text_hover))
                        .child(
                            prose.child(
                                Editor::new(&self.state)
                                    .appearance(false)
                                    .bordered(false)
                                    .h_full()
                                    .px(px(TEXT_PADDING))
                                    .py_2()
                                    .font_family(prose_font(cx))
                                    .text_size(prose_size(cx).0)
                                    .line_height(relative(prose_size(cx).1))
                                    .context_menu(move |menu, _, cx| {
                                        this.upgrade().map_or(menu, |editor| editor.read(cx).context_menu(cx))
                                    }),
                            ),
                        )
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(px(GUTTER_RIGHT - marks::GUTTER_WIDTH))
                                .w(px(marks::GUTTER_WIDTH))
                                .child(self.render_gutter(cx)),
                        )
                        .child(div().absolute().top_0().bottom_0().left_0().right_0().child(self.render_caret_marks(cx))),
                )
                .children(self.render_card(window, cx));
        }
        v_flex().size_full()
            .when(!self.embedded && !self.focus_mode && self.kind == ProseKind::Formatted, |this| {
                this.child(self.toolbar(cx))
            })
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
                    .when(!self.embedded, |this| this.child(crate::page::backdrop(column, cx)))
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
