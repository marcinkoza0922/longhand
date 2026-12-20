//! Drawing time-spanned field change rows, inline editors, and the "View as
//! of…" preview banner on an entity sheet or typed note.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::NAME_KEY;
use longhand_core::story::field_facts::{change_anchor_to_span, is_canonical_field};

use super::ChangeDraft;
use crate::sheet::{EntitySheet, card, form_row, form_row_required};

impl EntitySheet {
    /// Small button to add a timed value on `field_key` (or show how many exist).
    pub(in crate::sheet) fn render_time_button(&self, field_key: &str, cx: &mut Context<Self>) -> Div {
        let count = self.changes_for_field(field_key).len();
        let key = field_key.to_owned();
        let id = SharedString::from(format!("sheet-time-add-{field_key}"));
        let selector = id.to_string();
        let tip = if count == 0 {
            "Add a value that changes over story time"
        } else {
            "Add another timed change"
        };
        let mut btn = Button::new(id)
            .ghost()
            .xsmall()
            .tab_stop(false)
            .icon(assets::IconName::Clock)
            .tooltip(tip)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_change_editor(key.clone(), None, window, cx);
            }));
        if count > 0 {
            btn = btn.label(count.to_string());
        }
        div().flex_none().debug_selector(move || selector.clone()).child(btn)
    }

    /// Preview control shown in the sheet header when this entry has any
    /// time-spanned changes.
    pub(in crate::sheet) fn render_preview_controls(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.meta.changes.is_empty() && self.preview.is_none() {
            return None;
        }
        let theme = cx.theme();
        let (muted, link, border) = (theme.muted_foreground, theme.link, theme.border);
        let count = self.meta.changes.len();
        let summary = if count == 1 { "1 timed change".to_owned() } else { format!("{count} timed changes") };

        let mut bar = h_flex()
            .mt_1()
            .px_2p5()
            .py_1()
            .gap_2()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(if self.preview.is_some() { link.opacity(0.4) } else { border.opacity(0.6) })
            .when(self.preview.is_some(), |d| d.bg(link.opacity(0.08)))
            .text_size(card::text_xs(cx));

        if let Some(preview) = &self.preview {
            let mut label = format!("Viewing as of {}", preview.label);
            if preview.resolved.name_changed {
                label.push_str(&format!(" · Name: {}", preview.resolved.display_name));
            }
            bar = bar
                .child(div().flex_1().min_w_0().font_medium().text_color(link).child(label))
                .child(
                    div().debug_selector(|| "sheet-preview-pick".into()).child(
                        Button::new("sheet-preview-pick")
                            .outline()
                            .xsmall()
                            .label("Change…")
                            .on_click(cx.listener(|this, _, window, cx| this.pick_preview_point(window, cx))),
                    ),
                )
                .child(
                    div().debug_selector(|| "sheet-preview-clear".into()).child(
                        Button::new("sheet-preview-clear")
                            .ghost()
                            .xsmall()
                            .label("Reset")
                            .on_click(cx.listener(|this, _, _, cx| this.set_preview(None, cx))),
                    ),
                );
        } else {
            bar = bar
                .child(div().flex_1().min_w_0().text_color(muted).child(summary))
                .child(
                    div().debug_selector(|| "sheet-preview-pick".into()).child(
                        Button::new("sheet-preview-pick")
                            .outline()
                            .xsmall()
                            .icon(assets::IconName::Clock)
                            .label("View as of…")
                            .on_click(cx.listener(|this, _, window, cx| this.pick_preview_point(window, cx))),
                    ),
                );
        }
        Some(bar)
    }

    /// Preview badge shown directly under a field when the active "View as of…"
    /// point resolves this field to a different value than its base value.
    pub(in crate::sheet) fn render_field_preview_badge(&self, field_key: &str, cx: &App) -> Option<Div> {
        let preview = self.preview.as_ref()?;
        let fv = preview.resolved.fields.get(field_key)?;
        if !fv.changed {
            return None;
        }
        let formatted = match &fv.value {
            Some(v) => self.format_change_value(field_key, v),
            None => "(cleared)".into(),
        };
        Some(
            div()
                .px_2()
                .text_size(card::text_xs(cx))
                .text_color(cx.theme().link)
                .child(format!("At {}: {formatted}", preview.label)),
        )
    }

    /// Render existing timed changes for `field_key` and (if open) the inline
    /// add/edit form for that field.
    pub(in crate::sheet) fn render_field_changes(&self, field_key: &str, cx: &mut Context<Self>) -> Option<Div> {
        let rows = self.changes_for_field(field_key);
        let editing = self.editing_change.as_ref().filter(|d| d.field == field_key);
        if rows.is_empty() && editing.is_none() {
            return None;
        }
        let theme = cx.theme();
        let (muted, border, hover) = (theme.muted_foreground, theme.border, theme.list_hover);
        let mut container = v_flex()
            .mt_0p5()
            .ml_1()
            .pl_2()
            .gap_1()
            .border_l_2()
            .border_color(border.opacity(0.8));

        for (ix, change) in rows {
            if editing.and_then(|d| d.index) == Some(ix) {
                continue;
            }
            let from = self.format_anchor(&change.from);
            let span_label = match &change.until {
                Some(until) => format!("From {from} until {}", self.format_anchor(until)),
                None => format!("From {from}"),
            };
            let value_text = self.format_change_value(&change.field, &change.value);
            let field_owned = change.field.clone();
            let note = (!change.note.is_empty()).then(|| format!("— {}", change.note));
            let canonical = field_key == NAME_KEY || self.field_def(field_key).is_none_or(is_canonical_field);
            let change_span = change_anchor_to_span(&change.from);
            let is_tracked = self
                .knowledge
                .tracked_fields
                .contains_key(&(field_key.to_owned(), Some(change_span.clone())));
            let row_group = SharedString::from(format!("sheet-change-group-{ix}"));
            let track_btn = canonical
                .then(|| self.render_track_fact_button(field_key, Some(change_span), true, cx))
                .flatten()
                .map(|btn| {
                    div()
                        .flex_none()
                        .when(!is_tracked, |el| el.invisible().group_hover(row_group.clone(), |s| s.visible()))
                        .child(btn)
                });
            let row_actions = h_flex()
                .flex_none()
                .items_center()
                .gap_0p5()
                .invisible()
                .group_hover(row_group.clone(), |s| s.visible())
                .child(
                    Button::new(SharedString::from(format!("sheet-change-edit-{ix}")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .label("Edit")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_change_editor(field_owned.clone(), Some(ix), window, cx);
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("sheet-change-remove-{ix}")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .icon(IconName::Close)
                        .tooltip("Remove timed change")
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_change(ix, cx))),
                );

            let row = h_flex()
                .debug_selector(move || format!("sheet-change-row-{ix}"))
                .group(row_group)
                .items_center()
                .gap_1p5()
                .px_1p5()
                .py_0p5()
                .rounded(px(4.))
                .hover(move |s| s.bg(hover.opacity(0.6)))
                .text_size(card::text_xs(cx))
                .child(div().text_color(muted).child(span_label))
                .child(div().text_color(muted).child("→"))
                .child(div().font_medium().child(value_text))
                .children(note.map(|n| div().text_color(muted).truncate().child(n)))
                .child(div().flex_1())
                .children(track_btn)
                .child(row_actions);
            container = container.child(row);
        }

        if let Some(draft) = editing {
            container = container.child(self.render_change_draft(draft, cx));
        }

        Some(container)
    }

    fn render_change_draft(&self, draft: &ChangeDraft, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (border, bg, danger, muted) = (theme.border, theme.secondary.opacity(0.45), theme.danger, theme.muted_foreground);
        let from_kind = draft.from_kind.read(cx).selected_value().cloned().flatten().unwrap_or_else(|| "date".into());
        let until_kind = draft.until_kind.read(cx).selected_value().cloned().flatten();

        let anchor_control = |kind: &str,
                              date_in: &Entity<InputState>,
                              cal_sel: Option<&Entity<crate::sheet::ChoiceState>>,
                              ev_sel: &Entity<crate::sheet::ChoiceState>,
                              sc_sel: &Entity<crate::sheet::ChoiceState>| {
            match kind {
                "event" => div().flex_1().min_w_0().child(Select::new(ev_sel).xsmall().menu_width(px(220.))).into_any_element(),
                "scene" => div().flex_1().min_w_0().child(Select::new(sc_sel).xsmall().menu_width(px(220.))).into_any_element(),
                _ => h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(Input::new(date_in).xsmall()))
                    .children(
                        cal_sel.map(|sel| {
                            div().w(px(130.)).flex_none().child(Select::new(sel).xsmall().menu_width(px(190.)))
                        }),
                    )
                    .into_any_element(),
            }
        };

        let value_row = if let Some(choice) = &draft.value_choice {
            div().flex_1().min_w_0().child(Select::new(choice).xsmall().menu_width(px(220.))).into_any_element()
        } else if let Some(input) = &draft.value_input {
            if let Some(cal) = &draft.value_cal {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(Input::new(input).xsmall()))
                    .child(div().w(px(130.)).flex_none().child(Select::new(cal).xsmall().menu_width(px(190.))))
                    .into_any_element()
            } else {
                div().flex_1().min_w_0().child(Input::new(input).xsmall()).into_any_element()
            }
        } else {
            div().text_xs().text_color(muted).child("(no value)").into_any_element()
        };

        let title = if draft.index.is_some() {
            "Edit timed value"
        } else if draft.field == NAME_KEY {
            "Add name over time"
        } else {
            "Add value over time"
        };

        v_flex()
            .debug_selector(|| "sheet-change-draft".into())
            .p_2()
            .gap_1p5()
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .child(div().text_xs().font_semibold().text_color(muted).child(title))
            .child(
                form_row_required("From", cx).child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(div().w(px(108.)).flex_none().child(Select::new(&draft.from_kind).xsmall()))
                        .child(anchor_control(
                            &from_kind,
                            &draft.from_date,
                            draft.from_cal.as_ref(),
                            &draft.from_event,
                            &draft.from_scene,
                        )),
                ),
            )
            .child(
                form_row("Until", cx).child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(div().w(px(124.)).flex_none().child(Select::new(&draft.until_kind).xsmall()))
                        .children(until_kind.as_deref().map(|k| {
                            anchor_control(
                                k,
                                &draft.until_date,
                                draft.until_cal.as_ref(),
                                &draft.until_event,
                                &draft.until_scene,
                            )
                        })),
                ),
            )
            .child(form_row("Value", cx).child(value_row))
            .child(form_row("Note", cx).child(div().flex_1().min_w_0().child(Input::new(&draft.note).xsmall())))
            .children(draft.error.clone().map(|e| div().text_xs().text_color(danger).child(e)))
            .child(
                h_flex()
                    .justify_end()
                    .gap_1p5()
                    .pt_0p5()
                    .child(
                        Button::new("sheet-change-cancel")
                            .ghost()
                            .xsmall()
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_change_editor(cx))),
                    )
                    .child(
                        div().debug_selector(|| "sheet-change-save".into()).child(
                            Button::new("sheet-change-save")
                                .primary()
                                .xsmall()
                                .label("Save")
                                .on_click(cx.listener(|this, _, _, cx| this.save_change_editor(cx))),
                        ),
                    ),
            )
    }
}
