//! Appearance and species appearance-table field controls on Codex sheets.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{
    AppearanceTraitDef, AppearanceValue, FieldDef, ResolvedAppearanceTable, appearance_table_to_json,
    default_human_appearance_table, parse_appearance_table,
};

use super::{EntitySheet, EntitySheetEvent, card, fields};

impl EntitySheet {
    /// Update the resolved species appearance table used to label this sheet's
    /// Appearance summary.
    pub fn set_appearance_table(&mut self, table: ResolvedAppearanceTable, cx: &mut Context<Self>) {
        if self.appearance_table != table {
            self.appearance_table = table;
            cx.notify();
        }
    }

    /// Current resolved appearance table for this sheet.
    #[cfg(test)]
    pub fn appearance_table(&self) -> &ResolvedAppearanceTable {
        &self.appearance_table
    }

    /// Read the current [`AppearanceValue`] stored in field `ix`.
    pub fn appearance_value(&self, ix: usize) -> Option<(String, AppearanceValue)> {
        let field = self.fields.get(ix)?;
        let val = fields::get(&self.meta, &field.def.key)
            .and_then(|v| AppearanceValue::from_json(&v).ok())
            .unwrap_or_default();
        Some((field.def.label(), val))
    }

    /// Apply an edited [`AppearanceValue`] back into field `ix`.
    pub fn set_appearance(&mut self, ix: usize, value: AppearanceValue, cx: &mut Context<Self>) {
        let Some(key) = self.fields.get(ix).map(|f| f.def.key.clone()) else { return };
        self.apply(&key, value.to_json(), cx);
    }

    /// Index of the first `FieldKind::AppearanceTable` field on this sheet, if any.
    pub fn species_appearance_table_index(&self) -> Option<usize> {
        self.fields.iter().position(|f| f.def.kind == longhand_core::entity::FieldKind::AppearanceTable)
    }

    /// Read the current species appearance table stored in field `ix`.
    pub fn species_appearance_table(&self, ix: usize) -> Option<Vec<AppearanceTraitDef>> {
        let field = self.fields.get(ix)?;
        let traits = fields::get(&self.meta, &field.def.key)
            .and_then(|v| parse_appearance_table(&v).ok())
            .unwrap_or_default();
        Some(traits)
    }

    /// Apply an edited species appearance table back into field `ix`.
    pub fn set_species_appearance_table(
        &mut self,
        ix: usize,
        traits: Vec<AppearanceTraitDef>,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.fields.get(ix).map(|f| f.def.key.clone()) else { return };
        self.apply(&key, appearance_table_to_json(&traits), cx);
    }

    pub(super) fn render_appearance_field(&self, ix: usize, def: &FieldDef, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, chip_bg, hover) = (
            theme.muted_foreground,
            theme.border,
            theme.secondary.opacity(0.65),
            theme.list_hover,
        );
        let value = fields::get(&self.meta, &def.key)
            .and_then(|v| AppearanceValue::from_json(&v).ok())
            .unwrap_or_default()
            .cleaned();
        let table = &self.appearance_table;

        let text_xs = card::text_xs(cx);
        let text_micro = card::text_micro(cx);
        let mut chips: Vec<AnyElement> = Vec::new();
        let mut seen = Vec::new();
        for trait_def in &table.traits {
            if let Some(val) = value.traits.get(&trait_def.key) {
                seen.push(trait_def.key.as_str());
                chips.push(
                    h_flex()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(chip_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(text_xs)
                        .child(div().text_color(muted).child(format!("{}:", trait_def.display_label())))
                        .child(div().child(val.clone()))
                        .into_any_element(),
                );
            }
        }
        for (k, val) in &value.traits {
            if !seen.contains(&k.as_str()) {
                chips.push(
                    h_flex()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(chip_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(text_xs)
                        .child(div().text_color(muted).child(format!("{}:", longhand_core::entity::humanize(k))))
                        .child(div().child(val.clone()))
                        .into_any_element(),
                );
            }
        }
        for feat in &value.features {
            let text = feat.display();
            if !text.is_empty() {
                chips.push(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(chip_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(text_xs)
                        .child(text)
                        .into_any_element(),
                );
            }
        }

        let button_label = if chips.is_empty() { "Add appearance…" } else { "Edit…" };
        let table_note = table.is_custom.then(|| format!("Table: {}", table.source_name));
        let row_group = SharedString::from(format!("sheet-appearance-{}", def.key));
        let empty = chips.is_empty();
        h_flex()
            .id(SharedString::from(format!("sheet-appearance-card-{}", def.key)))
            .group(row_group.clone())
            .w_full()
            .min_h(px(28.))
            .items_center()
            .justify_between()
            .gap_2()
            .rounded(px(4.))
            .cursor_pointer()
            .when(!empty, move |d| d.hover(move |s| s.bg(hover.opacity(0.45))))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(EntitySheetEvent::EditAppearance { field_index: ix });
            }))
            .child(if empty {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new(SharedString::from(format!("sheet-edit-appearance-{}", def.key)))
                            .debug_selector(|| "sheet-edit-appearance".into())
                            .outline()
                            .xsmall()
                            .px_2()
                            .icon(IconName::Plus)
                            .label(button_label)
                            .text_color(muted)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::EditAppearance { field_index: ix });
                            })),
                    )
                    .children(table_note.map(|n| div().text_size(text_xs).text_color(muted.opacity(0.75)).child(n)))
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(h_flex().flex_wrap().gap_1().children(chips))
                    .children(table_note.map(|n| div().text_size(text_micro).text_color(muted).child(n)))
                    .into_any_element()
            })
            .when(!empty, |el| {
                el.child(
                    div()
                        .flex_none()
                        .child(
                            Button::new(SharedString::from(format!("sheet-edit-appearance-{}", def.key)))
                                .debug_selector(|| "sheet-edit-appearance".into())
                                .outline()
                                .xsmall()
                                .tab_stop(false)
                                .label(button_label)
                                .text_color(muted)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(EntitySheetEvent::EditAppearance { field_index: ix });
                                })),
                        ),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_appearance_table_field(&self, ix: usize, def: &FieldDef, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, chip_bg, hover) = (
            theme.muted_foreground,
            theme.border,
            theme.secondary.opacity(0.45),
            theme.list_hover,
        );
        let traits = fields::get(&self.meta, &def.key)
            .and_then(|v| parse_appearance_table(&v).ok())
            .unwrap_or_default();

        let button_label = if traits.is_empty() { "Customize table…" } else { "Edit table…" };
        let empty = traits.is_empty();
        let row_group = SharedString::from(format!("sheet-appearance-table-{}", def.key));
        let text_xs = card::text_xs(cx);
        let body = if empty {
            let defaults: Vec<String> = default_human_appearance_table()
                .into_iter()
                .map(|t| t.display_label())
                .collect();
            div()
                .flex_1()
                .min_w_0()
                .text_size(text_xs)
                .text_color(muted)
                .opacity(0.75)
                .child(format!("Human default ({})", defaults.join(", ")))
                .into_any_element()
        } else {
            h_flex()
                .flex_1()
                .min_w_0()
                .flex_wrap()
                .gap_1()
                .children(traits.iter().map(|t| {
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(chip_bg)
                        .border_1()
                        .border_color(border.opacity(0.5))
                        .text_size(text_xs)
                        .child(t.display_label())
                }))
                .into_any_element()
        };

        h_flex()
            .id(SharedString::from(format!("sheet-appearance-table-card-{}", def.key)))
            .group(row_group.clone())
            .w_full()
            .min_h(px(28.))
            .items_center()
            .justify_between()
            .gap_2()
            .rounded(px(4.))
            .cursor_pointer()
            .when(!empty, move |d| d.hover(move |s| s.bg(hover.opacity(0.45))))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(EntitySheetEvent::EditAppearanceTable { field_index: ix });
            }))
            .child(body)
            .child(
                div()
                    .flex_none()
                    .child(
                        Button::new(SharedString::from(format!("sheet-edit-appearance-table-{}", def.key)))
                            .debug_selector(|| "sheet-edit-appearance-table".into())
                            .outline()
                            .xsmall()
                            .tab_stop(false)
                            .label(button_label)
                            .text_color(muted)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::EditAppearanceTable { field_index: ix });
                            })),
                    ),
            )
            .into_any_element()
    }
}
