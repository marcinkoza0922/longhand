//! Drawing an entity sheet's property rows: borderless-at-rest controls,
//! wrapping inline list chips, reference chips, and read-only fields the type
//! doesn't define.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{FieldDef, FieldKind};

use super::{Control, EntitySheet, EntitySheetEvent, Field, fields};

/// Width of the label column in read-only "Other fields" rows.
const OTHER_LABEL_WIDTH: f32 = 140.;

impl EntitySheet {
    pub(super) fn field_focused(&self, field: &Field, window: &Window, cx: &App) -> bool {
        let cal_focused =
            field.date_calendar.as_ref().is_some_and(|s| s.read(cx).focus_handle(cx).is_focused(window));
        cal_focused
            || match &field.control {
                Control::Line(input) => input.read(cx).focus_handle(cx).is_focused(window),
                Control::Long(input) => input.read(cx).focus_handle(cx).is_focused(window),
                Control::Choice(select) => select.read(cx).focus_handle(cx).is_focused(window),
                Control::List(items) => items.iter().any(|item| item.input.read(cx).focus_handle(cx).is_focused(window)),
                Control::Bool | Control::Ref => false,
            }
    }

    pub(super) fn render_field(
        &self,
        ix: usize,
        field: &Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Structured facts and knowledge render their own header + inline Add action.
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
        let (muted, danger, hover, ring, page_bg) =
            (theme.muted_foreground, theme.danger, theme.list_hover, theme.ring, theme.background);
        let focused = self.field_focused(field, window, cx);
        let has_value = self.field_has_value(field);
        let row_group = SharedString::from(format!("sheet-field-{}", field.def.key));

        let shell = |content: AnyElement, dim_empty: bool| {
            div()
                .w_full()
                .ml(px(-8.))
                .rounded(px(4.))
                .border_1()
                .border_color(if focused { ring } else { transparent_black() })
                .when(focused, move |d| d.bg(page_bg))
                .when(!focused, move |d| d.hover(move |s| s.bg(hover.opacity(0.65))))
                .when(dim_empty && !has_value && !focused, |d| d.opacity(0.58))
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
                        .w(px(116.))
                        .debug_selector(move || cal_selector.clone())
                        .child(
                            Select::new(select)
                                .xsmall()
                                .appearance(false)
                                .px_1()
                                .menu_width(px(200.))
                                .text_color(muted)
                                .accessibility_label(format!("{} calendar", field.def.label())),
                        )
                });
                let row = h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(!has_value && !focused, |d| d.opacity(0.58))
                            .child(
                                Input::new(input)
                                    .small()
                                    .appearance(false)
                                    .bordered(false)
                                    .aria_label(field.def.label()),
                            ),
                    )
                    .children(cal_select)
                    .child(
                        div().flex_none().pr_0p5().debug_selector(move || selector.clone()).child(
                            Button::new(button)
                                .ghost()
                                .xsmall()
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
                    .aria_label(field.def.label())
                    .into_any_element(),
                true,
            ),
            Control::Long(input) => shell(
                Textarea::new(input)
                    .small()
                    .appearance(false)
                    .bordered(false)
                    .into_any_element(),
                true,
            ),
            Control::Choice(select) => {
                let is_empty = select.read(cx).selected_value().and_then(Option::as_ref).is_none();
                shell(
                    Select::new(select)
                        .small()
                        .appearance(false)
                        .px_2()
                        .menu_width(px(220.))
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
                    .py_0p5()
                    .items_center()
                    .child(
                        Checkbox::new(SharedString::from(format!("sheet-bool-{key}")))
                            .debug_selector(move || format!("sheet-bool-{key}"))
                            .checked(checked)
                            .accessibility_label(label)
                            .when(!field.def.help.is_empty(), |c| {
                                c.label(field.def.help.clone()).text_xs().text_color(muted)
                            })
                            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                                this.set_bool(ix, *on, cx);
                            })),
                    )
                    .into_any_element()
            }
            Control::List(items) => self.render_list(ix, &field.def, items, window, cx).into_any_element(),
            Control::Ref if field.def.kind == FieldKind::Appearance => self.render_appearance_field(ix, &field.def, cx),
            Control::Ref if field.def.kind == FieldKind::AppearanceTable => {
                self.render_appearance_table_field(ix, &field.def, cx)
            }
            Control::Ref => self.render_ref(ix, &field.def, cx).into_any_element(),
        };

        let show_inline_help = focused && !field.def.help.is_empty();
        let label = div()
            .id(SharedString::from(format!("sheet-label-{}", field.def.key)))
            .text_xs()
            .font_medium()
            .text_color(muted)
            .truncate()
            .when(!field.def.help.is_empty(), |d| d.tooltip(crate::keys::tip(field.def.help.clone())))
            .child(field.def.label());

        let timed = !field.def.kind.is_codex_only();
        let has_changes = !self.changes_for_field(&field.def.key).is_empty()
            || self.editing_change.as_ref().is_some_and(|d| d.field == field.def.key);
        let is_tracked = self.knowledge.tracked_fields.contains_key(&(field.def.key.clone(), None));
        let canonical = longhand_core::story::is_canonical_field(&field.def);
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

        let header = h_flex()
            .w_full()
            .items_center()
            .gap_1()
            .child(div().flex_1().min_w_0().child(label))
            .children(track_btn)
            .children(time_btn);

        v_flex()
            .group(row_group)
            .w_full()
            .min_w_0()
            .gap_0p5()
            .child(header)
            .child(control)
            .children(self.render_field_preview_badge(&field.def.key, cx))
            .children(self.date_shown(field, cx).map(|shown| match shown {
                Ok(date) => div().text_xs().text_color(muted).child(date),
                Err(why) => div().text_xs().text_color(danger).child(why),
            }))
            .children(field.error.clone().map(|e| div().text_xs().text_color(danger).child(e)))
            .when(show_inline_help, |this| {
                this.child(div().text_xs().text_color(muted).child(field.def.help.clone()))
            })
            .children(self.render_field_changes(&field.def.key, cx))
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
        let (border, hover, ring, page_bg, secondary, muted) = (
            theme.border,
            theme.list_hover,
            theme.ring,
            theme.background,
            theme.secondary,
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
            let input_width = px(f32::from(chars) * 7.6 + 18.);
            let chip_group = SharedString::from(format!("list-chip-{ix}-{uid}"));
            h_flex()
                .group(chip_group.clone())
                .items_center()
                .rounded(px(4.))
                .border_1()
                .border_color(if focused { ring } else { border.opacity(0.45) })
                .bg(if focused { page_bg } else { secondary.opacity(0.35) })
                .when(!focused, move |d| d.hover(move |s| s.bg(hover.opacity(0.65))))
                .child(
                    div().w(input_width).min_w(px(48.)).max_w(px(300.)).child(
                        Input::new(&item.input)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .aria_label(label.clone()),
                    ),
                )
                .child(
                    div()
                        .flex_none()
                        .pr_0p5()
                        .when(!focused, |el| el.opacity(0.45).group_hover(chip_group, |s| s.opacity(1.0)))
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
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .children(chips)
            .child(
                Button::new(SharedString::from(format!("list-{ix}-add")))
                    .debug_selector(move || format!("sheet-list-add-{add_key}"))
                    .ghost()
                    .xsmall()
                    .px_1p5()
                    .icon(IconName::Plus)
                    .label("Add")
                    .text_color(muted)
                    .tooltip(add_tip)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.add_list_item(ix, window, cx);
                    })),
            )
    }

    /// The name to show for a referenced id, and whether the entity exists.
    pub(super) fn ref_label(&self, id: &str) -> (SharedString, bool) {
        match Slug::new(id).ok().and_then(|slug| self.cards.get(&slug)) {
            Some(card) => (card.name.clone().into(), true),
            None => (format!("{id} (missing)").into(), false),
        }
    }

    fn render_ref(&self, ix: usize, def: &FieldDef, cx: &mut Context<Self>) -> impl IntoElement {
        let ids = self.ref_ids(ix);
        let label_for = |id: &str| {
            if def.kind == FieldKind::Ref {
                return self.ref_label(id);
            }
            let label = self.fields.get(ix).and_then(|f| f.targets.iter().find(|(key, _)| key == id));
            match label {
                Some((_, name)) => (name.clone().into(), true),
                None => (format!("{id} (missing)").into(), false),
            }
        };
        let theme = cx.theme();
        let (danger, border, muted, secondary) = (theme.danger, theme.border, theme.muted_foreground, theme.secondary);
        let pick = cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_ref(ix, window, cx));
        if def.multiple {
            let chips = ids.into_iter().enumerate().map(|(n, id)| {
                let (label, found) = label_for(&id);
                let open = id.clone();
                let remove = id.clone();
                h_flex()
                    .items_center()
                    .gap_0p5()
                    .pl_1p5()
                    .pr_0p5()
                    .rounded(px(4.))
                    .bg(secondary.opacity(0.45))
                    .border_1()
                    .border_color(border.opacity(0.5))
                    .when(def.kind == FieldKind::Enum, |chip| {
                        chip.child(div().text_sm().when(!found, |d| d.text_color(danger)).child(label.clone()))
                    })
                    .when(def.kind != FieldKind::Enum, |chip| {
                        chip.child(
                            Button::new(SharedString::from(format!("ref-{ix}-open-{n}")))
                                .ghost()
                                .xsmall()
                                .label(label)
                                .when(!found, |this| this.text_color(danger))
                                .tooltip("Open")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_ref(ix, &open, cx))),
                        )
                    })
                    .child(
                        Button::new(SharedString::from(format!("ref-{ix}-remove-{n}")))
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Close)
                            .tooltip("Remove")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_ref(ix, &remove, cx))),
                    )
            });
            h_flex().flex_wrap().items_center().gap_1p5().children(chips).child(
                Button::new(SharedString::from(format!("ref-{ix}-add")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add…")
                    .text_color(muted)
                    .tooltip("Choose a value to add")
                    .on_click(pick),
            )
        } else {
            let current = ids.into_iter().next();
            let is_none = current.is_none();
            let (label, found) = match &current {
                Some(id) => label_for(id),
                None => ("None".into(), true),
            };
            h_flex()
                .ml(px(-8.))
                .items_center()
                .gap_1()
                .child(
                    Button::new(SharedString::from(format!("ref-{ix}")))
                        .ghost()
                        .small()
                        .px_2()
                        .label(label)
                        .when(is_none, |this| this.text_color(muted).opacity(0.58))
                        .when(!found, |this| this.text_color(danger))
                        .tooltip("Choose…")
                        .on_click(pick),
                )
                .children(current.map(|id| {
                    Button::new(SharedString::from(format!("ref-{ix}-open")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .icon(IconName::ExternalLink)
                        .text_color(muted)
                        .tooltip("Open")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_ref(ix, &id, cx)))
                }))
        }
    }

    pub(super) fn render_others(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = if self.ty.is_some() {
            "Not part of the type; kept as they are."
        } else {
            "There is no such type; fields are kept as they are."
        };
        v_flex()
            .gap_1()
            .pt_1()
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(cx.theme().foreground).font_semibold().child("Other fields"))
                    .child(div().text_color(muted).child(note)),
            )
            .children(self.others.iter().map(|(label, text)| {
                h_flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .w(px(OTHER_LABEL_WIDTH))
                            .flex_none()
                            .pt(px(2.))
                            .text_xs()
                            .text_color(muted)
                            .truncate()
                            .child(label.clone()),
                    )
                    .child(div().flex_1().min_w_0().text_sm().child(text.clone()))
            }))
    }
}
