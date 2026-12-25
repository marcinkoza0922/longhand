//! Location geography/politics breadcrumb and Distances & Travel section on
//! [`super::EntitySheet`].

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::StoryPoint;
use longhand_core::story::structured::{ValidityStatus, format_span_label, validity_at_point};
use longhand_core::story::timeline::Timeline;
use longhand_core::world::{
    Quantity, RouteKind, check_geometry, estimate_travel, format_duration_secs, location_context_at, polity_context_at,
};
use longhand_core::{Project, Slug};

use super::{Choice, ChoiceState, EntitySheet, EntitySheetEvent, card, choice_state};

/// One connected raw distance or travel route shown on a Location sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRouteRow {
    pub id: Slug,
    pub other_id: Slug,
    pub other_name: String,
    pub name: String,
    pub kind_label: String,
    pub is_raw: bool,
    pub distance_label: String,
    pub floor_summary: Option<String>,
    pub span_label: Option<String>,
    pub is_past: bool,
}

/// Precomputed geography, polity, and travel snapshot for an [`EntitySheet`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SheetTravel {
    pub is_location: bool,
    pub breadcrumb: Option<String>,
    pub routes: Vec<SheetRouteRow>,
    pub warnings: Vec<String>,
    /// Available destination locations as `(id, name)` for the inline add form.
    pub locations: Vec<(Slug, String)>,
}

impl SheetTravel {
    pub fn build(project: &Project, entity_id: &Slug, point: Option<&StoryPoint>) -> Self {
        Self::build_inner(project, entity_id, point, None)
    }

    pub fn build_with(
        project: &Project,
        entity_id: &Slug,
        point: Option<&StoryPoint>,
        timeline: &Timeline,
        reading: &[Slug],
    ) -> Self {
        Self::build_inner(project, entity_id, point, Some((timeline, reading)))
    }

    fn build_inner(
        project: &Project,
        entity_id: &Slug,
        point: Option<&StoryPoint>,
        cached: Option<(&Timeline, &[Slug])>,
    ) -> Self {
        let Some(entity) = project.entity(entity_id) else {
            return Self::default();
        };
        let loc_slug = Slug::new("location").expect("location slug");
        let pol_slug = Slug::new("polity").expect("polity slug");
        let has_travel_field = project
            .resolved_entity_type(&entity.meta().kind)
            .is_some_and(|t| t.fields.iter().any(|f| f.kind == longhand_core::entity::FieldKind::Travel));
        let is_location = has_travel_field
            && project.entity_type_is_or_subtype_of(&entity.meta().kind, &loc_slug);
        let is_polity = project.entity_type_is_or_subtype_of(&entity.meta().kind, &pol_slug);
        if !is_location && !is_polity {
            return Self::default();
        }
        if is_polity {
            let breadcrumb = polity_context_at(project, entity_id, point).and_then(|ctx| {
                let mut parts = Vec::new();
                if !ctx.capitals.is_empty() {
                    let caps: Vec<&str> = ctx.capitals.iter().map(|(_, n)| n.as_str()).collect();
                    parts.push(format!("Capital: {}", caps.join(", ")));
                }
                if !ctx.parent_polities.is_empty() {
                    let parents: Vec<&str> = ctx.parent_polities.iter().map(|(_, n)| n.as_str()).collect();
                    parts.push(format!("Part of {}", parents.join(" › ")));
                }
                if !ctx.territories.is_empty() {
                    let n = ctx.territories.len();
                    parts.push(format!("Governs {n} {}", if n == 1 { "territory" } else { "territories" }));
                }
                (!parts.is_empty()).then(|| parts.join(" · "))
            });
            return Self { is_location: false, breadcrumb, ..Self::default() };
        }

        let breadcrumb = location_context_at(project, entity_id, point).and_then(|ctx| ctx.breadcrumb());
        let owned_story;
        let (timeline, reading) = match cached {
            Some(pair) => pair,
            None => {
                owned_story = (project.timeline(), project.reading_order());
                (&owned_story.0, owned_story.1.as_slice())
            }
        };
        let units = project.units();
        let hours = project.default_hours_per_day();

        let mut routes = Vec::new();
        for route in project.routes_for(entity_id) {
            let Some(other_id) = route.other_end(entity_id).cloned() else { continue };
            let other_name = project
                .entity(&other_id)
                .map_or_else(|| other_id.to_string(), |e| e.meta().name.clone());
            let status = validity_at_point(project, timeline, reading, route.valid.as_ref(), point);
            if point.is_some() && status == ValidityStatus::Future {
                continue;
            }
            let distance_label = route
                .length
                .as_ref()
                .map(|q| units.format(q))
                .or_else(|| route.min_time.clone())
                .unwrap_or_else(|| "—".into());
            let floor_summary = if status == ValidityStatus::Active {
                let est = estimate_travel(project, entity_id, &other_id, point, None);
                est.estimates
                    .iter()
                    .find(|m| m.floor_secs.is_some())
                    .and_then(|m| {
                        m.floor_secs.map(|s| format!("{} ≥ {}", m.mode_name, format_duration_secs(s, hours)))
                    })
            } else {
                None
            };
            routes.push(SheetRouteRow {
                id: route.id.clone(),
                other_id,
                other_name,
                name: route.display_name(),
                kind_label: route.kind.label().to_owned(),
                is_raw: route.kind == RouteKind::Raw,
                distance_label,
                floor_summary,
                span_label: format_span_label(project, route.valid.as_ref()),
                is_past: status == ValidityStatus::Past,
            });
        }
        routes.sort_by(|a, b| a.other_name.to_lowercase().cmp(&b.other_name.to_lowercase()).then(a.id.cmp(&b.id)));

        let warnings = check_geometry(project, point)
            .into_iter()
            .filter(|w| w.locations.contains(entity_id))
            .map(|w| w.message)
            .collect();

        let mut locations: Vec<(Slug, String)> = project
            .entities()
            .filter(|(id, e)| *id != entity_id && project.entity_type_is_or_subtype_of(&e.meta().kind, &loc_slug))
            .map(|(id, e)| (id.clone(), e.meta().name.clone()))
            .collect();
        locations.sort_by_key(|(_, n)| n.to_lowercase());

        Self { is_location: true, breadcrumb, routes, warnings, locations }
    }
}

/// Inline draft form for adding a raw distance or route from a Location sheet.
pub(super) struct RouteDraft {
    pub(super) target: Entity<ChoiceState>,
    pub(super) kind: Entity<ChoiceState>,
    pub(super) name: Entity<InputState>,
    pub(super) length: Entity<InputState>,
    pub(super) error: Option<String>,
}

impl EntitySheet {
    pub fn set_travel(&mut self, travel: SheetTravel, cx: &mut Context<Self>) {
        if self.travel != travel {
            self.travel = travel;
            cx.notify();
        }
    }

    pub(super) fn render_world_breadcrumb(&self, cx: &App) -> Option<AnyElement> {
        let text = self.travel.breadcrumb.as_ref()?;
        let muted = cx.theme().muted_foreground;
        Some(div().text_size(card::text_xs(cx)).text_color(muted).child(text.clone()).into_any_element())
    }

    pub(super) fn open_route_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let loc_choices: Vec<Choice> = self
            .travel
            .locations
            .iter()
            .map(|(id, name)| Choice::new(name.clone(), Some(id.to_string())))
            .collect();
        let default_loc = loc_choices.first().and_then(|c| c.value.clone());
        let kind_choices: Vec<Choice> = RouteKind::ALL
            .into_iter()
            .map(|k| Choice::new(k.label(), Some(k.key().to_owned())))
            .collect();
        let target = choice_state(loc_choices, default_loc, window, cx);
        let kind = choice_state(kind_choices, Some(RouteKind::Road.key().to_owned()), window, cx);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Route name (optional)"));
        let length = cx.new(|cx| InputState::new(window, cx).placeholder("Distance (e.g. 95 km, 20 leagues, 4.2 ly)"));
        length.update(cx, |i, cx| i.focus(window, cx));
        self.route_draft = Some(RouteDraft { target, kind, name, length, error: None });
        cx.notify();
    }

    fn submit_route_draft(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.route_draft else { return };
        let Some(to_str) = draft.target.read(cx).selected_value().cloned().flatten() else {
            draft.error = Some("Create another Location first.".into());
            cx.notify();
            return;
        };
        let Ok(to) = Slug::new(&to_str) else {
            draft.error = Some("Choose a valid destination.".into());
            cx.notify();
            return;
        };
        let kind_str = draft.kind.read(cx).selected_value().cloned().flatten().unwrap_or_else(|| "road".into());
        let kind = RouteKind::ALL.into_iter().find(|k| k.key() == kind_str).unwrap_or(RouteKind::Road);
        let name = draft.name.read(cx).value().trim().to_owned();
        let len_text = draft.length.read(cx).value().trim().to_owned();
        let length = match Quantity::parse_text(&len_text) {
            Ok(q) => q,
            Err(e) => {
                draft.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let from = self.meta.id.clone();
        self.route_draft = None;
        cx.emit(EntitySheetEvent::QuickAddRoute { from, to, kind, name, length });
        cx.notify();
    }

    pub(super) fn render_distances_section(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.travel.is_location || self.note.is_some() {
            return None;
        }
        let theme = cx.theme();
        let (muted, border, hover, accent, warning) =
            (theme.muted_foreground, theme.border, theme.list_hover, theme.accent, theme.warning);
        let view_mode = self.is_view_mode();

        let rows = self.travel.routes.iter().enumerate().map(|(ix, row)| {
            let other_id = row.other_id.clone();
            let del_id = row.id.clone();
            let badge_text = if row.is_raw { "Raw" } else { &row.name };
            let row_group = SharedString::from(format!("loc-route-group-{ix}"));
            h_flex()
                .id(SharedString::from(format!("loc-route-{ix}")))
                .group(row_group.clone())
                .w_full()
                .min_w_0()
                .items_center()
                .px_3()
                .py_1()
                .when(ix > 0, |el| el.border_t_1().border_color(card::row_divider(cx)))
                .when(row.is_past, |el| el.opacity(0.65))
                .hover(move |s| s.bg(hover.opacity(0.4)))
                .child(
                    h_flex()
                        .w(card::zpx(card::KEY_COL_WIDTH, cx))
                        .flex_none()
                        .pr_3()
                        .items_center()
                        .child(
                            div()
                                .px_1p5()
                                .py(px(1.))
                                .rounded(px(3.))
                                .bg(if row.is_raw { muted.opacity(0.14) } else { accent.opacity(0.12) })
                                .text_size(card::text_xs(cx))
                                .font_medium()
                                .text_color(if row.is_raw { muted } else { accent })
                                .truncate()
                                .child(badge_text.to_owned()),
                        ),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new(SharedString::from(format!("loc-route-dest-{ix}")))
                                        .ghost()
                                        .xsmall()
                                        .h_auto()
                                        .text_size(card::text_sm(cx))
                                        .tab_stop(false)
                                        .label(row.other_name.clone())
                                        .on_click(cx.listener(move |_, ev: &ClickEvent, _, cx| {
                                            let to_side = ev.modifiers().secondary(cx) || ev.modifiers().shift;
                                            cx.emit(EntitySheetEvent::OpenEntity { id: other_id.clone(), to_side });
                                        })),
                                )
                                .child(div().text_size(card::text_sm(cx)).font_medium().child(row.distance_label.clone()))
                                .when_some(row.floor_summary.clone(), |el, fl| {
                                    el.child(div().text_size(card::text_xs(cx)).text_color(muted).truncate().child(format!("· {fl}")))
                                }),
                        )
                        .when_some(row.span_label.clone(), |el, sp| {
                            el.child(div().flex_none().text_size(card::text_xs(cx)).text_color(muted).child(sp))
                        })
                        .when(!view_mode, |el| {
                            el.child(
                                div()
                                    .flex_none()
                                    .invisible()
                                    .group_hover(row_group, |s| s.visible())
                                    .child(
                                        Button::new(SharedString::from(format!("loc-route-del-{ix}")))
                                            .ghost()
                                            .xsmall()
                                            .tab_stop(false)
                                            .icon(IconName::Close)
                                            .tooltip("Delete distance / route")
                                            .on_click(cx.listener(move |_, _, _, cx| {
                                                cx.emit(EntitySheetEvent::DeleteRoute(del_id.clone()));
                                            })),
                                    ),
                            )
                        }),
                )
        });

        let warnings = self.travel.warnings.iter().map(|w| {
            div()
                .mx_3()
                .my_1p5()
                .px_2p5()
                .py_1p5()
                .rounded(px(4.))
                .bg(warning.opacity(0.12))
                .border_1()
                .border_color(warning.opacity(0.3))
                .text_size(card::text_xs(cx))
                .text_color(warning)
                .child(format!("⚠ {w}"))
        });

        let inline_form = self.route_draft.as_ref().filter(|_| !view_mode).map(|draft| {
            v_flex()
                .w_full()
                .gap_1p5()
                .p_3()
                .border_t_1()
                .border_color(border.opacity(0.75))
                .bg(theme.group_box)
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(div().w(px(150.)).child(Select::new(&draft.target).small()))
                        .child(div().w(px(145.)).child(Select::new(&draft.kind).small()))
                        .child(div().flex_1().min_w_0().child(Input::new(&draft.length).small())),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(div().flex_1().min_w_0().child(Input::new(&draft.name).small()))
                        .child(
                            Button::new("loc-route-submit")
                                .primary()
                                .xsmall()
                                .label("Add")
                                .on_click(cx.listener(|this, _, _, cx| this.submit_route_draft(cx))),
                        )
                        .child(
                            Button::new("loc-route-cancel")
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(IconName::Close)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.route_draft = None;
                                    cx.notify();
                                })),
                        ),
                )
                .when_some(draft.error.clone(), |el, err| {
                    el.child(div().text_xs().text_color(theme.danger).child(err))
                })
        });

        let is_open = self.route_draft.is_some();
        let header_actions = (!view_mode).then(|| {
            h_flex()
                .items_center()
                .gap_1()
                .when(!is_open, |el| {
                    el.child(
                        Button::new("loc-route-add")
                            .debug_selector(|| "loc-route-add".into())
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Plus)
                            .label("Add distance…")
                            .text_color(muted)
                            .on_click(cx.listener(|this, _, window, cx| this.open_route_draft(window, cx))),
                    )
                })
                .child(
                    Button::new("loc-open-world-settings")
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .label("Units and travel…")
                        .text_color(muted)
                        .tooltip("Configure custom units, coordinate frames, and travel modes")
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(EntitySheetEvent::OpenWorldSettings);
                        })),
                )
                .into_any_element()
        });

        let has_body = !self.travel.routes.is_empty() || !self.travel.warnings.is_empty() || inline_form.is_some();
        let header = card::section_header(
            "Distances",
            (!self.travel.routes.is_empty()).then_some(self.travel.routes.len()),
            header_actions,
            has_body,
            cx,
        );

        Some(
            card::section_card(cx)
                .child(header)
                .when(has_body, |el| el.child(v_flex().w_full().children(rows).children(warnings).children(inline_form)))
                .into_any_element(),
        )
    }
}
