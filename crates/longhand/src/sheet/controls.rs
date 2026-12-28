//! Drawing an entity dossier's key–value property rows: framed editable
//! controls with clear populated-vs-empty contrast, wrapping inline list chips,
//! reference pickers, and read-only fields the type doesn't define.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{FieldDef, FieldKind};

use super::{Control, EntitySheet, EntitySheetEvent, Field, card, fields};

impl EntitySheet {
    pub(super) fn field_focused(&self, field: &Field, window: &Window, cx: &App) -> bool {
        let cal_focused =
            field.date_calendar.as_ref().is_some_and(|s| s.read(cx).focus_handle(cx).is_focused(window));
        cal_focused
            || match &field.control {
                Control::Line(input) => input.read(cx).focus_handle(cx).is_focused(window),
                Control::Long(input) => input.read(cx).focus_handle(cx).is_focused(window),
                Control::Choice(select) => select.read(cx).focus_handle(cx).is_focused(window),
                Control::RefSelect(select) => select.read(cx).focus_handle(cx).is_focused(window),
                Control::List(items) => items.iter().any(|item| item.input.read(cx).focus_handle(cx).is_focused(window)),
                Control::Bool | Control::Ref => false,
            }
    }

    pub(super) fn render_field(
        &self,
        ix: usize,
        field: &Field,
        is_first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Structured facts and knowledge render their own dossier section card.
        if field.def.kind == FieldKind::Facts {
            return match field.def.category.as_deref() {
                Some(category) => self.render_structured_facts_field(&field.def, category, cx),
                None => self.render_facts_field(&field.def, cx),
            };
        }
        if field.def.kind == FieldKind::Knowledge {
            return self.render_knowledge_field(&field.def, cx);
        }

        let theme = cx.theme();
        let (muted, danger, hover, ring, page_bg, border, input_border) = (
            theme.muted_foreground,
            theme.danger,
            theme.list_hover,
            theme.ring,
            theme.background,
            theme.border,
            theme.input,
        );
        let focused = self.field_focused(field, window, cx);
        let has_value = self.field_has_value(field);
        let row_group = SharedString::from(format!("sheet-field-{}", field.def.key));

        let shell = |content: AnyElement, _dim_empty: bool| {
            let idle_border = if has_value { input_border } else { input_border.opacity(0.85) };
            div()
                .w_full()
                .rounded(px(4.))
                .border_1()
                .border_color(if focused { ring } else { idle_border })
                .bg(page_bg)
                .when(!focused, move |d| {
                    d.hover(move |s| s.border_color(input_border))
                })
                .child(content)
                .into_any_element()
        };

        let control = match &field.control {
            Control::Line(input) if matches!(field.def.kind, FieldKind::Date | FieldKind::Time) => {
                let choose = cx.listener(move |_, _, _, cx| cx.emit(EntitySheetEvent::ChooseDate(ix)));
                let button = SharedString::from(format!("sheet-choose-{}", field.def.key));
                let selector = button.to_string();
                let cal_selector = format!("sheet-calendar-{}", field.def.key);
                let cal_select = field.date_calendar.as_ref().map(|select| {
                    div()
                        .flex_none()
                        .w(card::zpx(116., cx))
                        .border_l_1()
                        .border_color(border.opacity(0.75))
                        .debug_selector(move || cal_selector.clone())
                        .child(
                            Select::new(select)
                                .xsmall()
                                .h_auto()
                                .appearance(false)
                                .px_1p5()
                                .menu_width(px(200.))
                                .text_size(card::text_xs(cx))
                                .text_color(muted)
                                .accessibility_label(format!("{} calendar", field.def.label())),
                        )
                });
                let row = h_flex()
                    .items_center()
                    .gap_0p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(!has_value && !focused, |d| d.opacity(0.8))
                            .child(
                                Input::new(input)
                                    .small()
                                    .appearance(false)
                                    .bordered(false)
                                    .text_size(card::text_sm(cx))
                                    .aria_label(field.def.label()),
                            ),
                    )
                    .children(cal_select)
                    .child(
                        div()
                            .flex_none()
                            .px_0p5()
                            .border_l_1()
                            .border_color(border.opacity(0.6))
                            .debug_selector(move || selector.clone())
                            .child(
                                Button::new(button)
                                    .ghost()
                                    .xsmall()
                                    .tab_stop(false)
                                    .icon(assets::IconName::CalendarDays)
                                    .text_color(muted)
                                    .tooltip("Choose a date…")
                                    .on_click(choose),
                            ),
                    );
                shell(row.into_any_element(), false)
            }
            Control::Line(input) => shell(
                Input::new(input)
                    .small()
                    .appearance(false)
                    .bordered(false)
                    .text_size(card::text_sm(cx))
                    .aria_label(field.def.label())
                    .into_any_element(),
                true,
            ),
            Control::Long(input) => shell(
                Textarea::new(input)
                    .small()
                    .appearance(false)
                    .bordered(false)
                    .text_size(card::text_sm(cx))
                    .into_any_element(),
                true,
            ),
            Control::Choice(select) => {
                let is_empty = select.read(cx).selected_value().and_then(Option::as_ref).is_none();
                shell(
                    Select::new(select)
                        .small()
                        .h_auto()
                        .min_h(card::zpx(28., cx))
                        .appearance(false)
                        .px_2()
                        .menu_width(px(220.))
                        .text_size(card::text_sm(cx))
                        .when(is_empty, |s| s.text_color(muted))
                        .into_any_element(),
                    is_empty,
                )
            }
            Control::Bool => {
                let checked = matches!(fields::get(&self.meta, &field.def.key), Some(serde_json::Value::Bool(true)));
                let key = field.def.key.clone();
                let label = field.def.label();
                h_flex()
                    .min_h(card::zpx(28., cx))
                    .items_center()
                    .child(
                        Checkbox::new(SharedString::from(format!("sheet-bool-{key}")))
                            .debug_selector(move || format!("sheet-bool-{key}"))
                            .checked(checked)
                            .accessibility_label(label)
                            .when(!field.def.help.is_empty(), |c| {
                                c.label(field.def.help.clone()).text_size(card::text_xs(cx)).text_color(muted)
                            })
                            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                                this.set_bool(ix, *on, cx);
                            })),
                    )
                    .into_any_element()
            }
            Control::List(items) => self.render_list(ix, &field.def, items, window, cx).into_any_element(),
            Control::RefSelect(select) => self.render_ref_select(ix, select, &field.def, cx),
            Control::Ref if field.def.kind == FieldKind::Appearance => self.render_appearance_field(ix, &field.def, cx),
            Control::Ref if field.def.kind == FieldKind::AppearanceTable => {
                self.render_appearance_table_field(ix, &field.def, cx)
            }
            Control::Ref if field.def.kind == FieldKind::Lexicon => self.render_lexicon_field(ix, &field.def, cx),
            Control::Ref => self.render_ref(ix, &field.def, cx).into_any_element(),
        };

        let show_inline_help = focused && !field.def.help.is_empty();
        let label = div()
            .id(SharedString::from(format!("sheet-label-{}", field.def.key)))
            .w(card::zpx(card::KEY_COL_WIDTH, cx))
            .flex_none()
            .pr_3()
            .pt(px(5.))
            .text_size(card::text_xs(cx))
            .font_medium()
            .text_color(if has_value { muted } else { muted.opacity(0.75) })
            .truncate()
            .when(!field.def.help.is_empty(), |d| {
                use gpui_kit::component::tooltip::ManagedTooltipExt as _;
                d.managed_tooltip(crate::keys::tip(field.def.help.clone()))
            })
            .child(field.def.label());

        let timed = self.draft.is_none() && !field.def.kind.is_codex_only();
        let has_changes = !self.changes_for_field(&field.def.key).is_empty()
            || self.editing_change.as_ref().is_some_and(|d| d.field == field.def.key);
        let is_tracked = self.knowledge.tracked_fields.contains_key(&(field.def.key.clone(), None));
        let canonical = self.draft.is_none() && longhand_core::story::is_canonical_field(&field.def);
        let raw_has_value = fields::get(&self.meta, &field.def.key).is_some();

        let track_btn = canonical
            .then(|| self.render_track_fact_button(&field.def.key, None, raw_has_value, cx))
            .flatten()
            .map(|btn| {
                div()
                    .flex_none()
                    .when(!focused && !is_tracked, |el| {
                        el.invisible().group_hover(row_group.clone(), |s| s.visible())
                    })
                    .child(btn)
            });
        let time_btn = timed.then(|| {
            div()
                .flex_none()
                .when(!focused && !has_changes, |el| {
                    el.invisible().group_hover(row_group.clone(), |s| s.visible())
                })
                .child(self.render_time_button(&field.def.key, cx))
        });

        let utility_actions = h_flex()
            .w(px(48.))
            .flex_none()
            .items_center()
            .justify_end()
            .gap_0p5()
            .pt(px(2.))
            .children(track_btn)
            .children(time_btn);

        let value_col = v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_1p5()
                    .child(div().flex_1().min_w_0().child(control))
                    .child(utility_actions),
            )
            .children(self.render_field_preview_badge(&field.def.key, cx))
            .children(self.date_shown(field, cx).map(|shown| match shown {
                Ok(date) => div().text_size(card::text_xs(cx)).text_color(muted).child(date),
                Err(why) => div().text_size(card::text_xs(cx)).text_color(danger).child(why),
            }))
            .children(field.error.clone().map(|e| div().text_size(card::text_xs(cx)).text_color(danger).child(e)))
            .when(show_inline_help, |this| {
                this.child(div().text_size(card::text_xs(cx)).text_color(muted).child(field.def.help.clone()))
            })
            .children(self.render_field_changes(&field.def.key, cx));

        h_flex()
            .group(row_group)
            .w_full()
            .min_w_0()
            .items_start()
            .px_3()
            .py_1()
            .when(!is_first, |el| el.border_t_1().border_color(card::row_divider(cx)))
            .hover(move |s| s.bg(hover.opacity(0.32)))
            .child(self.field_review(field, label, cx))
            .child(value_col)
            .into_any_element()
    }

    fn render_list(
        &self,
        ix: usize,
        def: &FieldDef,
        items: &[super::ListItem],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (border, input_border, hover, ring, page_bg, muted_bg, muted) = (
            theme.border,
            theme.input,
            theme.list_hover,
            theme.ring,
            theme.background,
            theme.muted,
            theme.muted_foreground,
        );
        let label = def.label();
        let chips = items.iter().map(|item| {
            let uid = item.uid;
            let key = def.key.clone();
            let focused = item.input.read(cx).focus_handle(cx).is_focused(window);
            let value = item.input.read(cx).value();
            let min_chars = if focused { 10 } else { 4 };
            let chars = u16::try_from(value.chars().count()).unwrap_or(12).clamp(min_chars, 36);
            let input_width = card::zpx(f32::from(chars) * 7.6 + 18., cx);
            let chip_group = SharedString::from(format!("list-chip-{ix}-{uid}"));
            h_flex()
                .group(chip_group.clone())
                .items_center()
                .rounded(px(4.))
                .border_1()
                .border_color(if focused { ring } else { border })
                .bg(if focused { page_bg } else { muted_bg })
                .when(!focused, move |d| d.hover(move |s| s.border_color(input_border).bg(hover.opacity(0.65))))
                .child(
                    div().w(input_width).min_w(card::zpx(48., cx)).max_w(card::zpx(300., cx)).child(
                        Input::new(&item.input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .text_size(card::text_sm(cx))
                            .aria_label(label.clone()),
                    ),
                )
                .child(
                    div()
                        .flex_none()
                        .pr_0p5()
                        .when(!focused, |el| el.opacity(0.55).group_hover(chip_group, |s| s.opacity(1.0)))
                        .child(
                            Button::new(SharedString::from(format!("list-{ix}-remove-{uid}")))
                                .debug_selector(move || format!("sheet-list-remove-{key}-{uid}"))
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(IconName::Close)
                                .tooltip("Remove")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.remove_list_item(ix, uid, cx);
                                })),
                        ),
                )
        });
        let add_key = def.key.clone();
        let add_tip = format!("Add {}", label.to_lowercase());
        h_flex()
            .min_h(px(28.))
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .children(chips)
            .child(
                Button::new(SharedString::from(format!("list-{ix}-add")))
                    .debug_selector(move || format!("sheet-list-add-{add_key}"))
                    .outline()
                    .xsmall()
                    .px_2()
                    .icon(IconName::Plus)
                    .label("Add")
                    .text_color(muted)
                    .tooltip(add_tip)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.add_list_item(ix, window, cx);
                    })),
            )
    }

    pub(super) fn render_others(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = if self.ty.is_some() {
            "Not part of the type; kept as they are."
        } else {
            "There is no such type; fields are kept as they are."
        };
        let header = card::section_header(
            "Other fields",
            Some(self.others.len()),
            Some(div().text_size(card::text_xs(cx)).text_color(muted).child(note).into_any_element()),
            !self.others.is_empty(),
            cx,
        );
        let rows = self.others.iter().enumerate().map(|(pos, (label, text))| {
            h_flex()
                .w_full()
                .items_start()
                .px_3()
                .py_1p5()
                .when(pos > 0, |el| el.border_t_1().border_color(card::row_divider(cx)))
                .child(
                    div()
                        .w(card::zpx(card::KEY_COL_WIDTH, cx))
                        .flex_none()
                        .pr_3()
                        .pt(px(2.))
                        .text_size(card::text_xs(cx))
                        .font_medium()
                        .text_color(muted)
                        .truncate()
                        .child(label.clone()),
                )
                .child(div().flex_1().min_w_0().text_size(card::text_sm(cx)).child(text.clone()))
        });
        card::section_card(cx).child(header).child(v_flex().w_full().children(rows))
    }
}
