//! Rendering individual field values in Codex View mode: plain text,
//! formatted dates and story times, wrapping pills, directly clickable
//! references, and read-only appearance summaries.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::*;
use longhand_core::entity::{AppearanceValue, FieldDef, FieldKind, parse_appearance_table};
use longhand_core::story::time::{Date, DateText, TimeSpec};
use serde_json::Value;

use crate::sheet::{EntitySheet, card, dates, fields};

impl EntitySheet {
    pub(super) fn render_view_value(&self, ix: usize, def: &FieldDef, val: &Value, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, muted_bg, border) = (theme.muted_foreground, theme.muted, theme.border);
        let text_sm = card::text_sm(cx);
        let text_xs = card::text_xs(cx);
        match def.kind {
            FieldKind::Text | FieldKind::Number => div().text_size(text_sm).child(fields::scalar_text(val)).into_any_element(),
            FieldKind::Longtext => {
                div().text_size(text_sm).line_height(relative(1.45)).child(fields::scalar_text(val)).into_any_element()
            }
            FieldKind::Quantity => div().text_size(text_sm).child(fields::quantity_text(val)).into_any_element(),
            FieldKind::Bool => {
                let text = if val.as_bool() == Some(true) { "Yes" } else { "No" };
                div().text_size(text_sm).child(text).into_any_element()
            }
            FieldKind::Date => div().text_size(text_sm).child(self.format_view_date(val)).into_any_element(),
            FieldKind::Time => div().text_size(text_sm).child(self.format_view_time(val)).into_any_element(),
            FieldKind::List => self.render_view_pills(fields::list_items(Some(val)), muted_bg, border, text_xs),
            FieldKind::Enum if def.multiple => self.render_view_pills(fields::ref_ids(Some(val)), muted_bg, border, text_xs),
            FieldKind::Enum => div().text_size(text_sm).child(fields::scalar_text(val)).into_any_element(),
            FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread => {
                self.render_view_refs(ix, def, val, cx)
            }
            FieldKind::Appearance => self.render_view_appearance(val, muted, muted_bg, border, text_xs),
            FieldKind::Lexicon | FieldKind::Travel => {
                let terms: Vec<String> = longhand_core::entity::parse_lexicon(val)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|e| e.term)
                    .collect();
                self.render_view_pills(terms, muted_bg, border, text_xs)
            }
            FieldKind::AppearanceTable => {
                let traits: Vec<String> =
                    parse_appearance_table(val).unwrap_or_default().into_iter().map(|t| t.display_label()).collect();
                self.render_view_pills(traits, muted_bg, border, text_xs)
            }
            FieldKind::Facts | FieldKind::Knowledge => div().into_any_element(),
        }
    }

    fn render_view_pills(&self, items: Vec<String>, muted_bg: Hsla, border: Hsla, text_xs: Pixels) -> AnyElement {
        h_flex()
            .flex_wrap()
            .gap_1p5()
            .children(items.into_iter().map(|item| {
                div()
                    .px_2()
                    .py_0p5()
                    .rounded(px(4.))
                    .bg(muted_bg)
                    .border_1()
                    .border_color(border)
                    .text_size(text_xs)
                    .child(item)
            }))
            .into_any_element()
    }

    fn render_view_refs(&self, ix: usize, def: &FieldDef, val: &Value, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (link, danger) = (theme.link, theme.danger);
        let text_xs = card::text_xs(cx);
        let ids = fields::ref_ids(Some(val));
        let is_entity = def.kind == FieldKind::Ref;
        let chips = ids.into_iter().enumerate().map(|(n, id)| {
            let (label, found) = if is_entity {
                self.ref_label(&id)
            } else {
                let target = self.fields.get(ix).and_then(|f| f.targets.iter().find(|(k, _)| k == &id));
                match target {
                    Some((_, name)) => (name.clone().into(), true),
                    None => (format!("{id} (missing)").into(), false),
                }
            };
            let tip = if is_entity {
                format!("Open {label} (Ctrl+click to open beside)")
            } else {
                format!("Open {label}")
            };
            let open_id = id.clone();
            Button::new(SharedString::from(format!("view-ref-{ix}-{n}")))
                .debug_selector({
                    let key = def.key.clone();
                    move || format!("sheet-view-ref-{key}-{n}")
                })
                .outline()
                .xsmall()
                .h_auto()
                .py_0p5()
                .text_size(text_xs)
                .label(label)
                .text_color(if found { link } else { danger })
                .tooltip(tip)
                .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                    let to_side = is_entity && (ev.modifiers().secondary(cx) || ev.modifiers().shift);
                    this.open_ref_to_side(ix, &open_id, to_side, cx);
                }))
        });
        h_flex().flex_wrap().items_center().gap_1p5().children(chips).into_any_element()
    }

    fn render_view_appearance(&self, val: &Value, muted: Hsla, muted_bg: Hsla, border: Hsla, text_xs: Pixels) -> AnyElement {
        let value = AppearanceValue::from_json(val).unwrap_or_default().cleaned();
        let mut chips: Vec<AnyElement> = Vec::new();
        let mut seen = Vec::new();
        for trait_def in &self.appearance_table.traits {
            if let Some(v) = value.traits.get(&trait_def.key) {
                seen.push(trait_def.key.as_str());
                chips.push(
                    h_flex()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(muted_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(text_xs)
                        .child(div().text_color(muted).child(format!("{}:", trait_def.display_label())))
                        .child(div().child(v.clone()))
                        .into_any_element(),
                );
            }
        }
        for (k, v) in &value.traits {
            if !seen.contains(&k.as_str()) {
                chips.push(
                    h_flex()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(muted_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(text_xs)
                        .child(div().text_color(muted).child(format!("{}:", longhand_core::entity::humanize(k))))
                        .child(div().child(v.clone()))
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
                        .bg(muted_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(text_xs)
                        .child(text)
                        .into_any_element(),
                );
            }
        }
        h_flex().flex_wrap().gap_1().children(chips).into_any_element()
    }

    fn format_view_date(&self, val: &Value) -> String {
        let raw = fields::date_text(val);
        let base = fields::date_base(Some(val));
        let cal = dates::calendar(base.as_ref());
        if Date::parse(&raw).is_ok() {
            let spec = TimeSpec { at: Some(DateText(raw.clone())), calendar: cal.clone(), ..TimeSpec::default() };
            if let Ok(span) = spec.resolve(&self.cards.calendars, None) {
                return self.cards.calendars.format(&span, cal.as_ref());
            }
        }
        raw
    }

    fn format_view_time(&self, val: &Value) -> String {
        if let Ok(spec) = serde_json::from_value::<TimeSpec>(val.clone()) {
            if spec.reference().is_none()
                && let Ok(span) = spec.resolve(&self.cards.calendars, None)
            {
                return self.cards.calendars.format(&span, spec.calendar.as_ref());
            }
            let is_document = |id: &str| self.story.scenes.iter().any(|(s, _)| s == id);
            return crate::story::time_text::format(&spec, is_document);
        }
        fields::scalar_text(val)
    }
}
