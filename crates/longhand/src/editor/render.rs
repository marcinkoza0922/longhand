//! Drawing the scene editor, text column and mark gutter.

use gpui_kit::component::input::Editor;
use gpui_kit::component::{Size as ComponentSize, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Outer vertical padding around an inline editor (`Editor::py`).
const INLINE_PAD_Y: f32 = 8.;

/// Total vertical padding between the inline editor frame and its text viewport
/// (outer `INLINE_PAD_Y` plus the editor's own `Size::Medium` vertical inset).
fn inline_vertical_padding() -> f32 {
    INLINE_PAD_Y * 2. + f32::from(ComponentSize::Medium.input_py()) * 2.
}

use super::{
    GUTTER_RIGHT, ProseKind, SceneEditor, SceneEditorEvent, TEXT_PADDING, images, marks,
    paragraph_spacing, prose_column_width, prose_font, prose_size,
};


impl SceneEditor {
    pub(crate) fn prepare_panel_reflow(&mut self, width: Pixels, cx: &mut Context<Self>) {
        self.toolbar_width_hint = Some(width);
        self.prepare_zoom(cx);
        cx.notify();
    }

    pub(crate) fn move_sheet(&mut self, offset: Pixels, cx: &mut Context<Self>) {
        if self.sheet_offset != offset {
            self.sheet_offset = offset;
            cx.notify();
        }
    }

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

    /// Grow with the observations until the card fills its pane, then scroll.
    pub fn set_card_body(&mut self) {
        self.set_inline_document(true);
        self.bounded_inline = true;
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
        let pad_y = inline_vertical_padding();
        let min_h = (row_px * 1.5).ceil() + pad_y;
        let measured = self.state.read(cx).document_height_f64();
        if measured > 0. {
            (f32::lossy_from(measured).ceil() + pad_y).max(min_h)
        } else {
            let lines = self.text.lines().count().max(1);
            ((f32::lossy_from(lines) * row_px).ceil() + pad_y).max(min_h)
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
        let beyond = self.inline.then_some(0);
        if self.applied_beyond != Some(beyond) {
            self.applied_beyond = Some(beyond);
            self.state.update(cx, |state, cx| state.set_scroll_beyond_last_line(beyond, window, cx));
        }
        if !self.inline {
            self.sync_typewriter(window, cx);
        }
        let key_context = self.key_context(cx);

        let root = v_flex()
            .size_full()
            .key_context(key_context)
            .capture_key_down(cx.listener(Self::on_typewriter_key_down))
            .capture_key_down(cx.listener(Self::on_modal_key_down))
            .capture_key_down(cx.listener(Self::on_wrap_key_down))
            .when(self.inline && self.inline_boundaries, |this| {
                this.capture_key_down(cx.listener(Self::on_inline_key_down))
            });
        let root = Self::diagnostic_actions(root, cx);
        let root = Self::prose_key_actions(root, cx);
        let root = Self::clipboard_actions(root, cx);
        let root = self.draft_actions(root, cx);
        let root = Self::context_menu_actions(root, cx);
        let root = Self::to_codex_actions(root, cx);
        let this = cx.entity().downgrade();
        let column = prose_column_width(self.focus_mode, window, cx);
        // The title is an ordinary input, outside the prose and modal keys.
        let prose = Self::annotation_actions(Self::modal_actions(root, cx), cx)
            .on_action(cx.listener(Self::on_toggle_italic))
            .on_action(cx.listener(Self::on_toggle_bold))
            .on_action(cx.listener(Self::on_scene_break))
            .on_action(cx.listener(Self::on_toggle_visible_break))
            .on_action(cx.listener(Self::on_insert_image))
            .on_action(cx.listener(Self::on_insert_table))
            .on_action(cx.listener(Self::on_insert_grid))
            .on_action(cx.listener(Self::on_toggle_quote))
            .on_action(cx.listener(Self::on_go_to_entity))
            .on_action(cx.listener(Self::on_go_to_entity_to_side))
            .capture_action(cx.listener(Self::on_title_up))
            .capture_action(cx.listener(Self::on_backspace))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" if this.on_enter_on_image(window, cx) => cx.stop_propagation(),
                    "escape" if this.images.revealed_spread.is_some() => {
                        this.reconceal_spread_text(cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }));
        let prose = self.highlighter_actions(prose, cx);
        let page = crate::theme::document::theme(cx);
        let (paper, ink, selection, caret) = (page.background, page.foreground, page.selection, page.caret);
        let stroke = self.stroke_color(cx).or(Some(selection));
        let pointer = self.highlighting(cx).then(|| super::highlight::marker(Some(self.state.clone())));
        let mode = (self.suggesting() && (self.embedded || self.focus_mode)).then(|| {
            div().absolute().right_2().top_1().child(self.suggesting_button(cx))
        });
        if self.inline {
            let height = self.inline_height(cx);
            if (height - self.inline_height).abs() > 0.5 {
                self.inline_height = height;
                if self.bounded_inline && self.is_focused(window, cx) {
                    self.state.update(cx, |state, cx| state.reveal_cursor(cx));
                }
                cx.emit(SceneEditorEvent::HeightChanged);
            }
            return v_flex()
                .w_full()
                .h(px(height))
                .when(self.bounded_inline, |body| body.min_h_0().overflow_hidden())
                .relative()
                .child(
                    div()
                        .id("inline-scene-text")
                        .bg(paper)
                        .relative()
                        .size_full()
                        .when(self.ctrl_link_hover(), |this| this.cursor_pointer())
                        .on_modifiers_changed(cx.listener(Self::on_link_modifiers_changed))
                        .on_mouse_move(cx.listener(Self::on_pointer_move))
                        .on_hover(cx.listener(Self::on_text_hover))
                        .on_scroll(cx.listener(Self::on_typewriter_scroll))
                        .on_drop(cx.listener(Self::on_drop_images))
                        .capture_any_mouse_down(cx.listener(Self::on_link_mouse_down))
                        .capture_any_mouse_down(cx.listener(Self::on_typewriter_mouse_down))
                        .capture_any_mouse_up(cx.listener(Self::on_typewriter_mouse_up))
                        .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_typewriter_mouse_up))
                        .child(
                            prose.child(
                                Editor::new(&self.state)
                                    .readonly(self.read_only)
                                    .selection_color(stroke)
                                    .caret_color(Some(caret))
                                    .text_color(ink)
                                    .appearance(false)
                                    .bordered(false)
                                    .h_full()
                                    .px(px(if self.read_only { 12. } else { TEXT_PADDING }))
                                    .py(px(INLINE_PAD_Y))
                                    .font_family(prose_font(cx))
                                    .text_size(prose_size(cx).0)
                                    .line_height(relative(prose_size(cx).1))
                                    .context_menu(move |menu, _, cx| {
                                        this.upgrade().map_or(menu, |editor| editor.read(cx).context_menu(cx))
                                    }),
                            ).children(pointer),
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
                        .children(images::render_image_cards(self, cx.weak_entity(), cx)),
                )
                .children(mode)
                .children(self.suggestion_preview(cx))
                .children(self.render_image_popover(cx))
                .children(self.render_card(window, cx));
        }
        v_flex().size_full()
            .when(!self.embedded && !self.focus_mode && self.kind == ProseKind::Formatted, |this| {
                this.child(self.toolbar(window, cx))
            })
            .child(
                div()
                    .id("scene-text")
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .flex()
                    .justify_center()
                    .when(self.ctrl_link_hover(), |this| this.cursor_pointer())
                    .on_modifiers_changed(cx.listener(Self::on_link_modifiers_changed))
                    .on_mouse_move(cx.listener(Self::on_pointer_move))
                    .on_hover(cx.listener(Self::on_text_hover))
                    .on_drop(cx.listener(Self::on_drop_images))
                    .capture_any_mouse_down(cx.listener(Self::on_link_mouse_down))
                    .capture_any_mouse_down(cx.listener(Self::on_typewriter_mouse_down))
                    .capture_any_mouse_up(cx.listener(Self::on_typewriter_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_typewriter_mouse_up))
                    .when(!self.embedded, |this| this.child(crate::page::writing_page_at(column, self.sheet_offset, cx)))
                    .child(self.desk_side("desk-left", cx))
                    .child(
                    div().debug_selector(|| "sheet".into()).when(self.embedded, |d| d.bg(paper)).relative().left(self.sheet_offset).h_full().w_full().max_w(column).child(
                        prose.child(Editor::new(&self.state)
                            .readonly(self.read_only)
                            .selection_color(stroke)
                            .caret_color(Some(caret))
                            .text_color(ink)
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
                            })).children(pointer),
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
                    .children(images::render_image_cards(self, cx.weak_entity(), cx)),
                )
                .child(self.desk_side("desk-right", cx)),
            )
            .children(mode)
            .children(self.suggestion_preview(cx))
            .children(self.render_image_popover(cx))
            .children(self.render_card(window, cx))
    }
}
