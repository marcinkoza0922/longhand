//! Lexicon field summary and controls on Codex sheets.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{FieldDef, LexiconEntry, lexicon_to_json, parse_lexicon};

use super::{EntitySheet, EntitySheetEvent, card, fields};

/// Maximum entries shown in the compact sheet summary before collapsing into `+N more`.
const PREVIEW_LIMIT: usize = 8;

impl EntitySheet {
    /// Index of the lexicon field with key `key`, if present on this sheet.
    pub fn lexicon_index(&self, key: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.def.key == key && f.def.kind == longhand_core::entity::FieldKind::Lexicon)
    }

    /// Read the current lexicon entries stored in field `ix`.
    pub fn lexicon(&self, ix: usize) -> Option<(String, Vec<LexiconEntry>)> {
        let field = self.fields.get(ix)?;
        let entries = fields::get(&self.meta, &field.def.key)
            .and_then(|v| parse_lexicon(&v).ok())
            .unwrap_or_default();
        Some((field.def.label(), entries))
    }

    /// Apply edited lexicon entries back into field `ix`.
    pub fn set_lexicon(&mut self, ix: usize, entries: Vec<LexiconEntry>, cx: &mut Context<Self>) {
        let Some(key) = self.fields.get(ix).map(|f| f.def.key.clone()) else { return };
        self.apply(&key, lexicon_to_json(&entries), cx);
    }

    pub(super) fn render_lexicon_field(&self, ix: usize, def: &FieldDef, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, chip_bg, hover) = (
            theme.muted_foreground,
            theme.border,
            theme.secondary.opacity(0.65),
            theme.list_hover,
        );
        let entries = fields::get(&self.meta, &def.key)
            .and_then(|v| parse_lexicon(&v).ok())
            .unwrap_or_default();

        let text_xs = card::text_xs(cx);
        let empty = entries.is_empty();
        let button_label = if empty { "Add words…" } else { "Edit…" };
        let row_group = SharedString::from(format!("sheet-lexicon-{}", def.key));

        let mut chips: Vec<AnyElement> = entries
            .iter()
            .take(PREVIEW_LIMIT)
            .map(|entry| {
                let meaning = (!entry.meaning.is_empty()).then(|| truncate_meaning(&entry.meaning, 36));
                h_flex()
                    .gap_1()
                    .px_1p5()
                    .py_0p5()
                    .rounded(px(4.))
                    .bg(chip_bg)
                    .border_1()
                    .border_color(border)
                    .text_size(text_xs)
                    .child(div().font_medium().child(entry.term.clone()))
                    .children(meaning.map(|m| div().text_color(muted).child(format!("— {m}"))))
                    .into_any_element()
            })
            .collect();

        if entries.len() > PREVIEW_LIMIT {
            chips.push(
                div()
                    .px_1p5()
                    .py_0p5()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(border.opacity(0.6))
                    .text_size(text_xs)
                    .text_color(muted)
                    .child(format!("+{} more", entries.len() - PREVIEW_LIMIT))
                    .into_any_element(),
            );
        }

        h_flex()
            .id(SharedString::from(format!("sheet-lexicon-card-{}", def.key)))
            .group(row_group)
            .w_full()
            .min_h(px(28.))
            .items_center()
            .justify_between()
            .gap_2()
            .rounded(px(4.))
            .cursor_pointer()
            .when(!empty, move |d| d.hover(move |s| s.bg(hover.opacity(0.45))))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(EntitySheetEvent::EditLexicon { field_index: ix });
            }))
            .child(if empty {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new(SharedString::from(format!("sheet-edit-lexicon-{}", def.key)))
                            .debug_selector(|| "sheet-edit-lexicon".into())
                            .outline()
                            .xsmall()
                            .px_2()
                            .icon(IconName::Plus)
                            .label(button_label)
                            .text_color(muted)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::EditLexicon { field_index: ix });
                            })),
                    )
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(h_flex().flex_wrap().gap_1().children(chips))
                    .into_any_element()
            })
            .when(!empty, |el| {
                el.child(
                    div().flex_none().child(
                        Button::new(SharedString::from(format!("sheet-edit-lexicon-{}", def.key)))
                            .debug_selector(|| "sheet-edit-lexicon".into())
                            .outline()
                            .xsmall()
                            .tab_stop(false)
                            .label(button_label)
                            .text_color(muted)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::EditLexicon { field_index: ix });
                            })),
                    ),
                )
            })
            .into_any_element()
    }
}

fn truncate_meaning(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() { format!("{}…", head.trim_end()) } else { head }
}
