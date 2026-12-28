//! Read-only View mode for a Codex entity dossier: clean typography, only
//! populated attributes, directly clickable references, in-place story-point
//! resolution (`View as of…`), and zero form chrome.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{
    AppearanceValue, FieldDef, FieldKind, NAME_KEY, Provenance, parse_appearance_table, parse_lexicon,
};
use serde_json::Value;

use super::{EntitySheet, Field, SheetMode, card, fields, provenance_badge};

mod values;

impl EntitySheet {
    /// Resolve `key` against the active `View as of…` preview if one is set,
    /// returning `(value, changed_from_base)`.
    pub(super) fn effective_value(&self, key: &str) -> (Option<Value>, bool) {
        if let Some(preview) = &self.preview
            && let Some(fv) = preview.resolved.fields.get(key)
        {
            return (fv.value.clone(), fv.changed);
        }
        (fields::get(&self.meta, key), false)
    }

    /// Whether a JSON value is non-empty for display in View mode.
    fn value_is_populated(def: &FieldDef, value: Option<&Value>) -> bool {
        let Some(val) = value else { return false };
        match def.kind {
            FieldKind::Appearance => AppearanceValue::from_json(val)
                .ok()
                .is_some_and(|a| !a.cleaned().is_empty()),
            FieldKind::Lexicon => parse_lexicon(val).ok().is_some_and(|t| !t.is_empty()),
            FieldKind::Travel => false,
            FieldKind::AppearanceTable => parse_appearance_table(val).ok().is_some_and(|t| !t.is_empty()),
            FieldKind::List => !fields::list_items(Some(val)).is_empty(),
            FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread => {
                !fields::ref_ids(Some(val)).is_empty()
            }
            FieldKind::Enum if def.multiple => !fields::ref_ids(Some(val)).is_empty(),
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Quantity
            | FieldKind::Enum
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Bool
            | FieldKind::Facts
            | FieldKind::Knowledge => match val {
                Value::Null => false,
                Value::String(s) => !s.trim().is_empty(),
                Value::Array(items) => !items.is_empty(),
                Value::Object(map) => !map.is_empty(),
                Value::Bool(_) | Value::Number(_) => true,
            },
        }
    }

    /// Clean read-only masthead for View mode: static type pill, Edit button,
    /// resolved title, world breadcrumb, resolved lead summary, preview bar,
    /// and stale banner.
    pub(super) fn render_view_header(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (muted, muted_bg, border, link) = (theme.muted_foreground, theme.muted, theme.border, theme.link);
        let type_name = match (&self.type_label, &self.ty) {
            (Some(label), Some(_)) => label.clone(),
            (_, Some(ty)) => ty.name.clone(),
            (_, None) => format!("{} (type not found)", self.meta.kind.as_str()),
        };
        let type_icon = Icon::empty()
            .path(crate::assets::type_icon(self.ty.as_ref().and_then(|t| t.icon.as_deref())))
            .xsmall()
            .text_color(muted);
        let type_pill = h_flex()
            .items_center()
            .gap_1p5()
            .px_2()
            .py_0p5()
            .rounded(px(4.))
            .bg(muted_bg)
            .border_1()
            .border_color(border.opacity(0.7))
            .text_size(card::text_xs(cx))
            .font_medium()
            .text_color(theme.foreground)
            .child(type_icon)
            .child(type_name);

        let agent_badge = (self.meta.provenance == Provenance::Agent).then(|| provenance_badge(self.meta.provenance, cx));
        let top_right = h_flex().flex_wrap()
            .items_center()
            .gap_2()
            .children(self.review_button(None, cx))
            .children(agent_badge)
            .children(self.render_mode_toggle(cx));

        let (display_name, base_name_note) = match &self.preview {
            Some(preview) if preview.resolved.name_changed => (
                preview.resolved.display_name.clone(),
                Some(format!("base: {}", self.meta.name)),
            ),
            _ => (self.meta.name.clone(), None),
        };
        let title_row = h_flex()
            .items_baseline()
            .flex_wrap()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "sheet-view-title".into())
                    .text_size(card::text_title(cx))
                    .line_height(relative(1.3))
                    .font_weight(FontWeight::BOLD)
                    .child(display_name),
            )
            .when_some(base_name_note, |el, note| {
                el.child(div().text_size(card::text_xs(cx)).text_color(link).child(format!("({note})")))
            });

        let name_changes = self.preview.is_none().then(|| self.render_view_changes(NAME_KEY, cx)).flatten();
        let lead_summary = self.summary_index().and_then(|ix| self.render_view_summary(ix, cx));

        v_flex()
            .w_full()
            .gap_1p5()
            .pb_3()
            .border_b_1()
            .border_color(border)
            .child(h_flex().items_center().flex_wrap().justify_between().gap_2().child(type_pill).child(top_right))
            .child(title_row)
            .children(name_changes)
            .children(self.render_world_breadcrumb(cx))
            .children(lead_summary)
            .children(self.render_preview_controls(cx))
            .children(self.render_stale_banner(cx))
    }

    fn render_view_summary(&self, ix: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let field = self.fields.get(ix)?;
        let (val, changed) = self.effective_value(&field.def.key);
        let text = val.as_ref().map(fields::scalar_text).unwrap_or_default();
        let has_text = !text.trim().is_empty();
        let changes = self.preview.is_none().then(|| self.render_view_changes(&field.def.key, cx)).flatten();
        if !has_text && !changed && changes.is_none() {
            return None;
        }
        let theme = cx.theme();
        let mut col = v_flex().mt_1().gap_1();
        if has_text {
            col = col.child(
                div()
                    .text_size(card::text_sm(cx))
                    .line_height(relative(1.5))
                    .text_color(theme.foreground.opacity(0.9))
                    .child(text),
            );
        } else if changed {
            col = col.child(div().text_size(card::text_xs(cx)).italic().text_color(theme.muted_foreground).child("Summary cleared"));
        }
        if changed
            && let Some(preview) = &self.preview
        {
            col = col.child(div().text_size(card::text_xs(cx)).text_color(theme.link).child(format!("as of {}", preview.label)));
        }
        col = col.children(changes);
        Some(self.field_review(field, col, cx))
    }

    /// Render the structured section cards in View mode: Details (only
    /// populated attributes), Facts & Distances, Knowledge, and Other fields.
    pub(super) fn render_view_sections(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let summary_ix = self.summary_index();
        let mut attr_indices = Vec::new();
        let mut fact_indices = Vec::new();
        let mut knowledge_indices = Vec::new();
        for (ix, field) in self.fields.iter().enumerate() {
            if Some(ix) == summary_ix {
                continue;
            }
            match field.def.kind {
                FieldKind::Facts if self.field_has_value(field) => fact_indices.push(ix),
                FieldKind::Knowledge if self.field_has_value(field) => knowledge_indices.push(ix),
                FieldKind::Facts | FieldKind::Knowledge | FieldKind::Travel => {}
                FieldKind::Text
                | FieldKind::Longtext
                | FieldKind::List
                | FieldKind::Number
                | FieldKind::Quantity
                | FieldKind::Enum
                | FieldKind::Ref
                | FieldKind::Date
                | FieldKind::Time
                | FieldKind::Bool
                | FieldKind::Scene
                | FieldKind::Section
                | FieldKind::Thread
                | FieldKind::Appearance
                | FieldKind::AppearanceTable
                | FieldKind::Lexicon => {
                    let (val, changed) = self.effective_value(&field.def.key);
                    let has_val = Self::value_is_populated(&field.def, val.as_ref());
                    let has_changes = self.preview.is_none() && !self.changes_for_field(&field.def.key).is_empty();
                    if has_val || changed || has_changes {
                        attr_indices.push(ix);
                    }
                }
            }
        }

        let mut cards: Vec<AnyElement> = Vec::new();

        if !attr_indices.is_empty() {
            let header = card::section_header("Details", None, None, true, cx);
            let rows: Vec<_> = attr_indices
                .into_iter()
                .enumerate()
                .filter_map(|(pos, ix)| {
                    let field = self.fields.get(ix)?;
                    Some(self.render_view_field(ix, field, pos == 0, cx))
                })
                .collect();
            cards.push(card::section_card(cx).child(header).child(v_flex().w_full().children(rows)).into_any_element());
        }

        for ix in fact_indices {
            if let Some(field) = self.fields.get(ix) {
                let el = match field.def.category.as_deref() {
                    Some(cat) => self.render_structured_facts_field(&field.def, cat, cx),
                    None => self.render_facts_field(&field.def, cx),
                };
                cards.push(el);
            }
        }
        if self.is_distances_visible()
            && let Some(dist) = self.render_distances_section(cx)
        {
            cards.push(dist);
        }
        for ix in knowledge_indices {
            if let Some(field) = self.fields.get(ix) {
                cards.push(self.render_knowledge_field(&field.def, cx));
            }
        }
        if !self.others.is_empty() {
            cards.push(self.render_others(cx).into_any_element());
        }

        if cards.is_empty() {
            return None;
        }
        Some(v_flex().w_full().gap_3().children(cards).into_any_element())
    }

    fn render_view_field(&self, ix: usize, field: &Field, is_first: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, link) = (theme.muted_foreground, theme.link);
        let (val, changed) = self.effective_value(&field.def.key);
        let has_val = Self::value_is_populated(&field.def, val.as_ref());

        let label = div()
            .id(SharedString::from(format!("sheet-view-label-{}", field.def.key)))
            .w(card::zpx(card::KEY_COL_WIDTH, cx))
            .flex_none()
            .pr_3()
            .pt(px(1.))
            .text_size(card::text_xs(cx))
            .font_medium()
            .text_color(muted)
            .truncate()
            .when(!field.def.help.is_empty(), |d| {
                use gpui_kit::component::tooltip::ManagedTooltipExt as _;
                d.managed_tooltip(crate::keys::tip(field.def.help.clone()))
            })
            .child(field.def.label());

        let value_el = match val.as_ref().filter(|_| has_val) {
            Some(v) => self.render_view_value(ix, &field.def, v, cx),
            None if changed => div().text_size(card::text_xs(cx)).italic().text_color(muted).child("Cleared").into_any_element(),
            None => div().text_size(card::text_xs(cx)).text_color(muted).child("—").into_any_element(),
        };

        let preview_tag = changed.then(|| {
            self.preview
                .as_ref()
                .map(|p| div().text_size(card::text_xs(cx)).text_color(link).child(format!("as of {}", p.label)))
        });
        let changes = self.preview.is_none().then(|| self.render_view_changes(&field.def.key, cx)).flatten();

        let value_col = v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(value_el)
            .children(preview_tag.flatten())
            .children(changes);

        h_flex()
            .debug_selector({
                let key = field.def.key.clone();
                move || format!("sheet-view-field-{key}")
            })
            .w_full()
            .min_w_0()
            .items_start()
            .px_3()
            .py_1p5()
            .when(!is_first, |el| el.border_t_1().border_color(card::row_divider(cx)))
            .child(self.field_review(field, label, cx))
            .child(value_col)
            .into_any_element()
    }

    /// Quiet read-only list of timed changes for `field_key` in View mode.
    fn render_view_changes(&self, field_key: &str, cx: &App) -> Option<Div> {
        let rows = self.changes_for_field(field_key);
        if rows.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let mut container = v_flex()
            .mt_0p5()
            .pl_2()
            .gap_0p5()
            .border_l_2()
            .border_color(border.opacity(0.75));
        for (_, change) in rows {
            let from = self.format_anchor(&change.from);
            let span_label = match &change.until {
                Some(until) => format!("From {from} until {}", self.format_anchor(until)),
                None => format!("From {from}"),
            };
            let value_text = self.format_change_value(&change.field, &change.value);
            let note = (!change.note.is_empty()).then(|| format!("— {}", change.note));
            container = container.child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .text_size(card::text_xs(cx))
                    .child(div().text_color(muted).child(span_label))
                    .child(div().text_color(muted).child("→"))
                    .child(div().font_medium().child(value_text))
                    .children(note.map(|n| div().text_color(muted).child(n))),
            );
        }
        Some(container)
    }

    /// Quiet fallback when a Codex entry in View mode has no populated details
    /// or notes yet.
    pub(super) fn render_view_empty(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        card::section_card(cx).child(
            v_flex()
                .w_full()
                .px_4()
                .py_6()
                .items_center()
                .gap_2p5()
                .child(div().text_size(card::text_sm(cx)).text_color(muted).child("No details or notes yet."))
                .child(
                    Button::new("sheet-view-empty-edit")
                        .debug_selector(|| "sheet-view-empty-edit".into())
                        .outline()
                        .small()
                        .icon(assets::IconName::Pencil)
                        .label("Edit entry")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.set_mode(SheetMode::Edit, window, cx);
                        })),
                ),
        )
    }
}
