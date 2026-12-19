//! Sheet layout, progressive disclosure for empty fields, lead summary,
//! and multi-band grouping (attributes, facts/distances, knowledge).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{
    AppearanceValue, FIRST_NAME_KEY, FieldKind, LAST_NAME_KEY, entity_composed_name, parse_appearance_table,
};

use super::{Control, EntitySheet, EntitySheetEvent, Field, fields};

impl EntitySheet {
    /// Index of the `summary` field, promoted to the header beneath the title.
    pub(super) fn summary_index(&self) -> Option<usize> {
        self.fields
            .iter()
            .position(|f| f.def.key == "summary" && matches!(f.def.kind, FieldKind::Longtext | FieldKind::Text))
    }

    /// Whether `field` currently holds any content to show.
    pub(super) fn field_has_value(&self, field: &Field) -> bool {
        match field.def.kind {
            FieldKind::Facts => match field.def.category.as_deref() {
                Some(cat) => self.knowledge.structured_sections.get(cat).is_some_and(|v| !v.is_empty()),
                None => !self.knowledge.subject_facts.is_empty(),
            },
            FieldKind::Knowledge => !self.knowledge.knowledge.is_empty(),
            FieldKind::List => {
                fields::get(&self.meta, &field.def.key).is_some()
                    || matches!(&field.control, Control::List(items) if !items.is_empty())
            }
            FieldKind::Appearance => fields::get(&self.meta, &field.def.key)
                .and_then(|v| AppearanceValue::from_json(&v).ok())
                .is_some_and(|a| !a.cleaned().is_empty()),
            FieldKind::AppearanceTable => fields::get(&self.meta, &field.def.key)
                .and_then(|v| parse_appearance_table(&v).ok())
                .is_some_and(|t| !t.is_empty()),
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Quantity
            | FieldKind::Enum
            | FieldKind::Ref
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Bool
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread => fields::get(&self.meta, &field.def.key).is_some(),
        }
    }

    pub(super) fn preview_changes_field(&self, key: &str) -> bool {
        self.preview.as_ref().and_then(|p| p.resolved.fields.get(key)).is_some_and(|fv| fv.changed)
    }

    /// `first_name` and `last_name` are tucked behind "Show empty fields" when
    /// they are empty or simply mirror the entry's title, unless they carry
    /// timed changes, tracking, errors, or active focus.
    fn is_redundant_name_part(&self, field: &Field, window: &Window, cx: &App) -> bool {
        if self.note.is_some() || !matches!(field.def.key.as_str(), FIRST_NAME_KEY | LAST_NAME_KEY) {
            return false;
        }
        if self.revealed_fields.contains(&field.def.key)
            || field.error.is_some()
            || !self.changes_for_field(&field.def.key).is_empty()
            || self.editing_change.as_ref().is_some_and(|d| d.field == field.def.key)
            || self.knowledge.tracked_fields.contains_key(&(field.def.key.clone(), None))
            || self.preview_changes_field(&field.def.key)
            || self.field_focused(field, window, cx)
        {
            return false;
        }
        !self.field_has_value(field)
            || entity_composed_name(&self.meta).as_deref() == Some(self.meta.name.as_str())
    }

    /// Whether a non-summary field would stay visible without `show_empty_fields`.
    fn field_visible_at_rest(&self, ix: usize, window: &Window, cx: &App) -> bool {
        if Some(ix) == self.summary_index() {
            return false;
        }
        let Some(field) = self.fields.get(ix) else { return false };
        if self.is_redundant_name_part(field, window, cx) {
            return false;
        }
        self.field_has_value(field)
            || field.def.kind == FieldKind::Time
            || field.error.is_some()
            || !self.changes_for_field(&field.def.key).is_empty()
            || self.editing_change.as_ref().is_some_and(|d| d.field == field.def.key)
            || self.preview_changes_field(&field.def.key)
            || self.revealed_fields.contains(&field.def.key)
            || self.field_focused(field, window, cx)
    }

    /// Whether field `ix` is currently drawn in the Details section.
    pub(super) fn is_field_visible(&self, ix: usize, window: &Window, cx: &App) -> bool {
        if Some(ix) == self.summary_index() {
            return false;
        }
        self.show_empty_fields || self.field_visible_at_rest(ix, window, cx)
    }

    /// Whether Location's Distances section is currently drawn.
    pub(super) fn is_distances_visible(&self) -> bool {
        self.travel.is_location
            && self.note.is_none()
            && (self.show_empty_fields
                || !self.travel.routes.is_empty()
                || !self.travel.warnings.is_empty()
                || self.route_draft.is_some())
    }

    fn distances_hideable(&self) -> bool {
        self.travel.is_location
            && self.note.is_none()
            && self.travel.routes.is_empty()
            && self.travel.warnings.is_empty()
            && self.route_draft.is_none()
    }

    /// Count of non-summary fields (plus Distances) hidden at rest.
    pub(super) fn hideable_fields_count(&self, window: &Window, cx: &App) -> usize {
        let summary_ix = self.summary_index();
        let fields = self
            .fields
            .iter()
            .enumerate()
            .filter(|(ix, _)| Some(*ix) != summary_ix && !self.field_visible_at_rest(*ix, window, cx))
            .count();
        fields + usize::from(self.distances_hideable())
    }

    pub(super) fn has_visible_details(&self, window: &Window, cx: &App) -> bool {
        self.fields.iter().enumerate().any(|(ix, _)| self.is_field_visible(ix, window, cx))
            || self.is_distances_visible()
            || !self.others.is_empty()
    }

    fn has_hidden_facts(&self, window: &Window, cx: &App) -> bool {
        !self.show_empty_fields
            && self.note.is_none()
            && self
                .fields
                .iter()
                .enumerate()
                .any(|(ix, f)| f.def.kind == FieldKind::Facts && !self.is_field_visible(ix, window, cx))
    }

    /// Whether a field is short enough to pair in the 2-column attribute grid.
    fn is_compact_field(&self, field: &Field) -> bool {
        if !self.changes_for_field(&field.def.key).is_empty()
            || self.editing_change.as_ref().is_some_and(|d| d.field == field.def.key)
        {
            return false;
        }
        match field.def.kind {
            FieldKind::Text
            | FieldKind::Number
            | FieldKind::Quantity
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Bool => true,
            FieldKind::Enum | FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread => {
                !field.def.multiple
            }
            FieldKind::Longtext
            | FieldKind::List
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable => false,
        }
    }

    /// Promote the `summary` field right beneath the title as a calm lead line.
    pub(super) fn render_lead_summary(
        &self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let field = self.fields.get(ix)?;
        let focused = self.field_focused(field, window, cx);
        let has_value = self.field_has_value(field);
        let changes = self.changes_for_field(&field.def.key);
        let editing_change = self.editing_change.as_ref().is_some_and(|d| d.field == field.def.key);
        if self.fields_collapsed && !has_value && !focused && changes.is_empty() && !editing_change {
            return None;
        }
        let theme = cx.theme();
        let (hover, ring, page_bg, muted, fg) =
            (theme.list_hover, theme.ring, theme.background, theme.muted_foreground, theme.foreground);
        let control = match &field.control {
            Control::Long(input) => Textarea::new(input)
                .small()
                .appearance(false)
                .bordered(false)
                .into_any_element(),
            Control::Line(input) => Input::new(input)
                .small()
                .appearance(false)
                .bordered(false)
                .aria_label(field.def.label())
                .into_any_element(),
            Control::Choice(_) | Control::Bool | Control::List(_) | Control::Ref => return None,
        };
        let show_time = focused || !changes.is_empty() || editing_change;
        let row_group: SharedString = "sheet-summary-row".into();
        let time_btn = div()
            .flex_none()
            .when(!show_time, |el| el.invisible().group_hover(row_group.clone(), |s| s.visible()))
            .child(self.render_time_button(&field.def.key, cx));
        let shell = div()
            .flex_1()
            .min_w_0()
            .ml(px(-8.))
            .rounded(px(4.))
            .border_1()
            .border_color(if focused { ring } else { transparent_black() })
            .when(focused, move |d| d.bg(page_bg))
            .when(!focused, move |d| d.hover(move |s| s.bg(hover.opacity(0.65))))
            .when(!has_value && !focused, |d| d.opacity(0.58))
            .when(has_value && !focused, move |d| d.text_color(fg.opacity(0.88)))
            .child(control);
        let show_help = focused && !field.def.help.is_empty();
        Some(
            v_flex()
                .group(row_group)
                .gap_0p5()
                .child(h_flex().items_start().gap_1().child(shell).child(time_btn))
                .children(self.render_field_preview_badge(&field.def.key, cx))
                .when(show_help, |el| el.child(div().text_xs().text_color(muted).child(field.def.help.clone())))
                .children(self.render_field_changes(&field.def.key, cx))
                .into_any_element(),
        )
    }

    /// Render the visible fields grouped into clean bands:
    /// Attributes (2-col compact pairs + full-width wide fields),
    /// Facts & Distances, Knowledge, and Other fields.
    pub(super) fn render_details_sections(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut attr_indices = Vec::new();
        let mut fact_indices = Vec::new();
        let mut knowledge_indices = Vec::new();
        for (ix, field) in self.fields.iter().enumerate() {
            if !self.is_field_visible(ix, window, cx) {
                continue;
            }
            match field.def.kind {
                FieldKind::Facts => fact_indices.push(ix),
                FieldKind::Knowledge => knowledge_indices.push(ix),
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
                | FieldKind::AppearanceTable => attr_indices.push(ix),
            }
        }

        let mut bands: Vec<AnyElement> = Vec::new();

        // Band 1: Attributes (compact fields paired in 2 columns, wide fields full width).
        if !attr_indices.is_empty() {
            let mut rows: Vec<AnyElement> = Vec::new();
            let mut compact_run: Vec<usize> = Vec::new();
            let flush_compact = |run: &mut Vec<usize>,
                                 rows: &mut Vec<AnyElement>,
                                 this: &Self,
                                 window: &mut Window,
                                 cx: &mut Context<Self>| {
                if run.len() == 1 {
                    let ix = run.remove(0);
                    if let Some(f) = this.fields.get(ix) {
                        rows.push(this.render_field(ix, f, window, cx).into_any_element());
                    }
                    return;
                }
                let drained = std::mem::take(run);
                for pair in drained.chunks(2) {
                    if let [a, b] = pair
                        && let (Some(fa), Some(fb)) = (this.fields.get(*a), this.fields.get(*b))
                    {
                        rows.push(
                            h_flex()
                                .w_full()
                                .items_start()
                                .gap_6()
                                .child(div().flex_1().min_w_0().child(this.render_field(*a, fa, window, cx)))
                                .child(div().flex_1().min_w_0().child(this.render_field(*b, fb, window, cx)))
                                .into_any_element(),
                        );
                    } else if let [a] = pair
                        && let Some(fa) = this.fields.get(*a)
                    {
                        rows.push(
                            h_flex()
                                .w_full()
                                .items_start()
                                .gap_6()
                                .child(div().flex_1().min_w_0().child(this.render_field(*a, fa, window, cx)))
                                .child(div().flex_1().min_w_0())
                                .into_any_element(),
                        );
                    }
                }
            };
            for ix in attr_indices {
                if self.fields.get(ix).is_some_and(|f| self.is_compact_field(f)) {
                    compact_run.push(ix);
                } else {
                    flush_compact(&mut compact_run, &mut rows, self, window, cx);
                    if let Some(f) = self.fields.get(ix) {
                        rows.push(self.render_field(ix, f, window, cx).into_any_element());
                    }
                }
            }
            flush_compact(&mut compact_run, &mut rows, self, window, cx);
            bands.push(v_flex().w_full().gap_2p5().children(rows).into_any_element());
        }

        // Band 2: Connections, Facts & Distances.
        let show_distances = self.is_distances_visible();
        if !fact_indices.is_empty() || show_distances {
            let mut rows: Vec<AnyElement> = fact_indices
                .into_iter()
                .filter_map(|ix| self.fields.get(ix).map(|f| self.render_field(ix, f, window, cx).into_any_element()))
                .collect();
            if show_distances && let Some(dist) = self.render_distances_section(cx) {
                rows.push(dist);
            }
            bands.push(v_flex().w_full().gap_2().children(rows).into_any_element());
        }

        // Band 3: Knowledge.
        if !knowledge_indices.is_empty() {
            let rows: Vec<AnyElement> = knowledge_indices
                .into_iter()
                .filter_map(|ix| self.fields.get(ix).map(|f| self.render_field(ix, f, window, cx).into_any_element()))
                .collect();
            bands.push(v_flex().w_full().gap_2().children(rows).into_any_element());
        }

        // Band 4: Unknown / Other fields.
        if !self.others.is_empty() {
            bands.push(self.render_others(cx).into_any_element());
        }

        v_flex().w_full().gap_3p5().children(bands).into_any_element()
    }

    /// Quiet footer bar for revealing hidden empty fields or quickly adding
    /// a fact / distance without expanding the full form.
    pub(super) fn render_disclosure_footer(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hideable = self.hideable_fields_count(window, cx);
        if hideable == 0 && !self.show_empty_fields {
            return None;
        }
        let muted = cx.theme().muted_foreground;
        let (icon, label, tip) = if self.show_empty_fields {
            (IconName::ChevronUp, "Hide empty fields".to_owned(), "Hide fields with no value")
        } else {
            (
                IconName::ChevronDown,
                format!("Show empty fields ({hideable})"),
                "Show all fields defined for this type",
            )
        };
        let show_add_fact = self.has_hidden_facts(window, cx);
        let show_add_distance = !self.show_empty_fields && self.distances_hideable();
        let entity = self.meta.id.clone();

        Some(
            h_flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .pt_1()
                .ml(px(-6.))
                .child(
                    Button::new("sheet-more-fields")
                        .debug_selector(|| "sheet-more-fields".into())
                        .ghost()
                        .xsmall()
                        .icon(icon)
                        .label(label)
                        .text_color(muted)
                        .tooltip(tip)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.show_empty_fields = !this.show_empty_fields;
                            if !this.show_empty_fields {
                                this.revealed_fields.clear();
                            }
                            cx.notify();
                        })),
                )
                .when(show_add_fact, |el| {
                    let entity = entity.clone();
                    el.child(
                        Button::new("sheet-quick-add-fact")
                            .debug_selector(|| "sheet-quick-add-fact".into())
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .label("Add fact…")
                            .text_color(muted)
                            .tooltip("Add a relationship, affiliation, preference, or other fact")
                            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                                cx.emit(EntitySheetEvent::OpenFactBuilder {
                                    entity: Some(entity.clone()),
                                    category: None,
                                    as_knowledge: false,
                                });
                            })),
                    )
                })
                .when(show_add_distance, |el| {
                    el.child(
                        Button::new("sheet-quick-add-distance")
                            .debug_selector(|| "sheet-quick-add-distance".into())
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .label("Add distance…")
                            .text_color(muted)
                            .tooltip("Add a distance or travel route from this location")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_route_draft(window, cx);
                            })),
                    )
                })
                .into_any_element(),
        )
    }
}
