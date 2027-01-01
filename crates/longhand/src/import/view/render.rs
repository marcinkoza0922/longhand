//! Switch between the two import surfaces when they cannot both fit.

use super::*;

impl ImportView {
    pub(super) fn buttons(&self, cx: &mut Context<Self>) -> Div {
        let scenes_count = self.plan.scene_count();
        let import_label = match scenes_count {
            _ if self.new_project => "Create project…".to_owned(),
            _ if self.plan.flat => "Import".to_owned(),
            0 => "Import".to_owned(),
            1 => "Import 1 scene".to_owned(),
            n => format!("Import {} scenes", format_count(n)),
        };
        let buttons = h_flex()
            .gap_2()
            .justify_end()
            .child(
                Button::new("import-cancel")
                    .label("Cancel")
                    .tooltip(crate::keys::tooltip("Close without importing", &Cancel, cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ImportViewEvent::Cancel))),
            )
            .child(
                Button::new("import-ok")
                    .primary()
                    .label(import_label)
                    .disabled(!self.ready())
                    .tooltip(match scenes_count {
                        _ if !self.batch.valid() => "Remove unreadable files before importing".into(),
                        0 => "There are no scenes to import yet".into(),
                        _ if self.new_project => {
                            crate::keys::tooltip("Choose a folder for the new project", &Import, cx)
                        }
                        _ => crate::keys::tooltip("Add the documents shown", &Import, cx),
                    })
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ImportViewEvent::Import))),
            );
        buttons
            .flex_none()
            .flex_wrap()
            .debug_selector(|| "import-buttons".into())
    }
}

impl Render for ImportView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reflow.managed() {
            self.width = self.reflow.width;
        }
        let compact = self.compact(window);
        if compact && self.rules_focus.contains_focused(window, cx) {
            self.preview = false;
        }
        let preview = compact && self.preview;
        let result = (!compact || preview).then(|| {
            let width = if preview {
                self.width
            } else {
                self.width - px(RULES_WIDTH)
            };
            div()
                .flex_none()
                .w(width)
                .h_full()
                .flex()
                .child(self.render_result(cx))
                .into_any_element()
        });
        let switch = Button::new("import-switch")
            .debug_selector(move || {
                if preview {
                    "import-edit".into()
                } else {
                    "import-preview".into()
                }
            })
            .outline()
            .small()
            .label(if preview { "Edit rules" } else { "Preview" })
            .on_click(cx.listener(|this, _, window, cx| {
                this.preview = !this.preview;
                this.focus(window, cx);
                cx.notify();
            }));
        tab_moves_focus(
            v_flex()
                .relative()
                .when(!self.reflow.managed(), |d| {
                    d.child(crate::page::measure_width(self.width, cx, |this, width| {
                        this.width = width
                    }))
                })
                .id("import-view")
                .key_context(CONTEXT)
                // A tab stop, so Tab goes from the view into the rules.
                .track_focus(&self.focus.clone().tab_stop(true))
                .size_full()
                .on_action(cx.listener(Self::on_import))
                .on_action(cx.listener(Self::on_confirm))
                .on_action(cx.listener(Self::on_cancel))
                .on_action(cx.listener(Self::on_focus_rules))
                .on_action(cx.listener(Self::on_leave_field))
                .on_action(cx.listener(Self::on_scroll_up))
                .on_action(cx.listener(Self::on_scroll_down))
                .on_action(cx.listener(Self::on_page_up))
                .on_action(cx.listener(Self::on_page_down))
                .on_action(cx.listener(Self::on_top))
                .on_action(cx.listener(Self::on_bottom))
                .when(compact, |root| {
                    root.child(h_flex().flex_none().px_4().py_2().child(switch))
                })
                .child(
                    h_flex()
                        .flex_1()
                        .min_h_0()
                        .when(!preview, |row| {
                            row.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .flex()
                                    .child(self.render_rules(compact, cx)),
                            )
                        })
                        .child(self.reflow.column(crate::page::reflow::Side::Trailing, result)),
                )
                .when(compact, |root| root.child(self.buttons(cx).px_4().py_2())),
        )
    }
}
