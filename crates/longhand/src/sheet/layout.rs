//! Sheet layout, lead summary, dossier section cards (Details, Facts &
//! Distances, Knowledge, Other fields), and quick-add actions for empty
//! optional sections.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{AppearanceValue, FieldKind, parse_appearance_table};

use super::{Control, EntitySheet, EntitySheetEvent, Field, card, fields};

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
            FieldKind::Lexicon | FieldKind::Travel => fields::get(&self.meta, &field.def.key)
                .and_then(|v| longhand_core::entity::parse_lexicon(&v).ok())
                .is_some_and(|t| !t.is_empty()),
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

    /// Whether field `ix` is currently drawn in the Details section.
    ///
    /// Type attributes stay visible in a fixed key–value table; only empty
    /// Facts and Knowledge sections stay out of the way until populated
    /// (reachable via the quick-add strip below).
    pub(super) fn is_field_visible(&self, ix: usize) -> bool {
        if Some(ix) == self.summary_index() {
            return false;
        }
        let Some(field) = self.fields.get(ix) else { return false };
        match field.def.kind {
            FieldKind::Facts | FieldKind::Knowledge => self.note.is_none() && self.field_has_value(field),
            FieldKind::Travel => false,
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
            | FieldKind::Lexicon => true,
        }
    }

    pub(super) fn has_travel_field(&self) -> bool {
        self.fields.iter().any(|f| f.def.kind == FieldKind::Travel)
    }

    /// Whether Location's Distances section is currently drawn.
    pub(super) fn is_distances_visible(&self) -> bool {
        self.travel.is_location
            && self.has_travel_field()
            && self.note.is_none()
            && (!self.travel.routes.is_empty() || !self.travel.warnings.is_empty() || self.route_draft.is_some())
    }

    fn distances_hideable(&self) -> bool {
        self.travel.is_location
            && self.has_travel_field()
            && self.note.is_none()
            && self.travel.routes.is_empty()
            && self.travel.warnings.is_empty()
            && self.route_draft.is_none()
    }

    pub(super) fn has_visible_details(&self) -> bool {
        self.fields.iter().enumerate().any(|(ix, _)| self.is_field_visible(ix))
            || self.is_distances_visible()
            || !self.others.is_empty()
    }

    fn has_hidden_facts(&self) -> bool {
        self.note.is_none()
            && self
                .fields
                .iter()
                .enumerate()
                .any(|(ix, f)| f.def.kind == FieldKind::Facts && !self.is_field_visible(ix))
    }

    fn has_hidden_knowledge(&self) -> bool {
        self.note.is_none()
            && self
                .fields
                .iter()
                .enumerate()
                .any(|(ix, f)| f.def.kind == FieldKind::Knowledge && !self.is_field_visible(ix))
    }

    /// Promote the `summary` field right beneath the title inside a lightly
    /// framed overview well.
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
        let theme = cx.theme();
        let (border, input_border, ring, page_bg, group_box, muted) = (
            theme.border,
            theme.input,
            theme.ring,
            theme.background,
            theme.group_box,
            theme.muted_foreground,
        );
        let control = match &field.control {
            Control::Long(input) => Textarea::new(input)
                .small()
                .appearance(false)
                .bordered(false)
                .text_size(card::text_sm(cx))
                .into_any_element(),
            Control::Line(input) => Input::new(input)
                .small()
                .appearance(false)
                .bordered(false)
                .text_size(card::text_sm(cx))
                .aria_label(field.def.label())
                .into_any_element(),
            Control::Choice(_) | Control::RefSelect(_) | Control::Bool | Control::List(_) | Control::Ref => return None,
        };
        let show_time = focused || !changes.is_empty() || editing_change;
        let row_group: SharedString = "sheet-summary-row".into();
        let time_btn = div()
            .flex_none()
            .pr_1()
            .pt(px(2.))
            .when(!show_time, |el| el.invisible().group_hover(row_group.clone(), |s| s.visible()))
            .child(self.render_time_button(&field.def.key, cx));
        let shell = h_flex()
            .w_full()
            .items_start()
            .gap_1()
            .rounded(px(5.))
            .border_1()
            .border_color(if focused {
                ring
            } else if has_value {
                border.opacity(0.85)
            } else {
                border.opacity(0.65)
            })
            .bg(if focused { page_bg } else { group_box })
            .when(!focused, move |d| d.hover(move |s| s.border_color(input_border)))
            .child(div().flex_1().min_w_0().px_1().py_0p5().child(control))
            .child(time_btn);
        let show_help = focused && !field.def.help.is_empty();
        Some(
            v_flex()
                .group(row_group)
                .mt_1()
                .gap_1()
                .child(shell)
                .children(self.render_field_preview_badge(&field.def.key, cx))
                .when(show_help, |el| el.child(div().text_size(card::text_xs(cx)).text_color(muted).child(field.def.help.clone())))
                .children(self.render_field_changes(&field.def.key, cx))
                .into_any_element(),
        )
    }

    /// Render structured sections as distinct dossier cards:
    /// collapsible Details (key–value table), Facts & Distances cards,
    /// Knowledge card, and Other fields card.
    pub(super) fn render_details_sections(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut attr_indices = Vec::new();
        let mut fact_indices = Vec::new();
        let mut knowledge_indices = Vec::new();
        for (ix, field) in self.fields.iter().enumerate() {
            if !self.is_field_visible(ix) {
                continue;
            }
            match field.def.kind {
                FieldKind::Facts => fact_indices.push(ix),
                FieldKind::Knowledge => knowledge_indices.push(ix),
                FieldKind::Travel => {}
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
                | FieldKind::Lexicon => attr_indices.push(ix),
            }
        }

        let mut cards: Vec<AnyElement> = Vec::new();

        // Card 1: Details (collapsible key–value property table).
        if !attr_indices.is_empty() {
            let total = attr_indices.len();
            let filled = attr_indices
                .iter()
                .filter(|&&ix| self.fields.get(ix).is_some_and(|f| self.field_has_value(f)))
                .count();
            let theme = cx.theme();
            let (muted, hover, border, group_box) =
                (theme.muted_foreground, theme.list_hover, theme.border, theme.group_box);
            let chevron = if self.fields_collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
            let tip = if self.fields_collapsed { "Show details" } else { "Hide details" };
            let badge_text = format!("{filled} / {total}");

            let header = h_flex()
                .id("sheet-fields-toggle")
                .debug_selector(|| "sheet-fields-toggle".into())
                .w_full()
                .min_h(card::zpx(32., cx))
                .px_3()
                .py_1()
                .gap_2()
                .items_center()
                .justify_between()
                .bg(group_box)
                .when(!self.fields_collapsed, |el| el.border_b_1().border_color(border.opacity(0.85)))
                .cursor_pointer()
                .hover(move |s| s.bg(hover.opacity(0.55)))
                .tooltip(crate::keys::tip(tip))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.fields_collapsed = !this.fields_collapsed;
                    cx.notify();
                }))
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(Icon::new(chevron).xsmall().text_color(muted))
                        .child(div().text_size(card::text_xs(cx)).font_semibold().text_color(theme.foreground).child("Details")),
                )
                .child(card::count_pill(badge_text, cx));

            let mut detail_card = card::section_card(cx).child(header);
            if !self.fields_collapsed {
                let rows = attr_indices.into_iter().enumerate().filter_map(|(pos, ix)| {
                    let f = self.fields.get(ix)?;
                    Some(self.render_field(ix, f, pos == 0, window, cx).into_any_element())
                });
                detail_card = detail_card.child(v_flex().w_full().children(rows));
            }
            cards.push(detail_card.into_any_element());
        }

        // Card 2+: Populated Facts sections & Location Distances.
        for ix in fact_indices {
            if let Some(f) = self.fields.get(ix) {
                cards.push(self.render_field(ix, f, true, window, cx).into_any_element());
            }
        }
        if self.is_distances_visible()
            && let Some(dist) = self.render_distances_section(cx)
        {
            cards.push(dist);
        }

        // Card 3: Knowledge.
        for ix in knowledge_indices {
            if let Some(f) = self.fields.get(ix) {
                cards.push(self.render_field(ix, f, true, window, cx).into_any_element());
            }
        }

        // Card 4: Unknown / Other fields.
        if !self.others.is_empty() {
            cards.push(self.render_others(cx).into_any_element());
        }

        v_flex().w_full().gap_3().children(cards).into_any_element()
    }

    /// Quiet action strip for adding a fact, knowledge entry, or distance when
    /// those optional sections are currently empty and hidden.
    pub(super) fn render_quick_add_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let show_add_fact = self.has_hidden_facts();
        let show_add_knowledge = self.has_hidden_knowledge();
        let show_add_distance = self.distances_hideable();
        if !show_add_fact && !show_add_knowledge && !show_add_distance {
            return None;
        }
        let muted = cx.theme().muted_foreground;
        let entity = self.meta.id.clone();

        Some(
            h_flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .when(show_add_fact, |el| {
                    let entity = entity.clone();
                    el.child(
                        Button::new("sheet-quick-add-fact")
                            .debug_selector(|| "sheet-quick-add-fact".into())
                            .outline()
                            .xsmall()
                            .tab_stop(false)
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
                .when(show_add_knowledge, |el| {
                    let entity = entity.clone();
                    el.child(
                        Button::new("sheet-quick-add-knowledge")
                            .debug_selector(|| "sheet-quick-add-knowledge".into())
                            .outline()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Plus)
                            .label("Add knowledge…")
                            .text_color(muted)
                            .tooltip("Record what this character knows, suspects, or misunderstands")
                            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                                cx.emit(EntitySheetEvent::OpenFactBuilder {
                                    entity: Some(entity.clone()),
                                    category: None,
                                    as_knowledge: true,
                                });
                            })),
                    )
                })
                .when(show_add_distance, |el| {
                    el.child(
                        Button::new("sheet-quick-add-distance")
                            .debug_selector(|| "sheet-quick-add-distance".into())
                            .outline()
                            .xsmall()
                            .tab_stop(false)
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
