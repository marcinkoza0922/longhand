//! Drawing an entity sheet: the top formatting toolbar, a calm header and
//! collapsible properties block on the sheet, and the prose under them.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, OutdentInline};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::Provenance;

use super::{CONTEXT, EntitySheet, EntitySheetEvent, FIELDS_CONTEXT, tab_moves_focus};

/// Who wrote a record, as sheets show it in their header: an unreviewed
/// (`agent`) one stands out.
pub(crate) fn provenance_badge(provenance: Provenance, cx: &App) -> Div {
    let theme = cx.theme();
    let (fg, border) = match provenance {
        Provenance::Agent => (theme.warning, theme.warning),
        Provenance::Confirmed => (theme.success, theme.border),
        Provenance::Human => (theme.muted_foreground, theme.border),
    };
    div()
        .px_1p5()
        .rounded(px(3.))
        .border_1()
        .border_color(border)
        .text_color(fg)
        .when(provenance == Provenance::Agent, |this| this.bg(theme.warning.opacity(0.12)).font_semibold())
        .child(provenance.label())
}

impl EntitySheet {
    fn filled_fields_count(&self) -> usize {
        let summary_ix = self.summary_index();
        let defined = self
            .fields
            .iter()
            .enumerate()
            .filter(|(ix, f)| Some(*ix) != summary_ix && self.field_has_value(f))
            .count();
        let distances = usize::from(self.travel.is_location && self.note.is_none() && !self.travel.routes.is_empty());
        defined + distances + self.others.len()
    }

    fn render_header(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, hover, warning) = (theme.muted_foreground, theme.list_hover, theme.warning);
        let type_name = match (&self.type_label, &self.ty) {
            (Some(label), Some(_)) => label.clone(),
            (_, Some(ty)) => ty.name.clone(),
            (_, None) => format!("{} (type not found)", self.note.as_deref().unwrap_or(self.meta.kind.as_str())),
        };
        let type_icon = Icon::empty()
            .path(crate::assets::type_icon(self.ty.as_ref().and_then(|t| t.icon.as_deref())))
            .xsmall()
            .text_color(muted);
        let type_display = match &self.type_picker {
            Some(picker) => {
                let chars = u16::try_from(type_name.chars().count()).unwrap_or(24).clamp(6, 28);
                let width = px(f32::from(chars) * 6.8 + 28.);
                div()
                    .debug_selector(|| "sheet-type".into())
                    .w(width)
                    .rounded(px(4.))
                    .hover(move |s| s.bg(hover))
                    .child(
                        Select::new(picker)
                            .xsmall()
                            .appearance(false)
                            .px_1()
                            .menu_width(px(220.))
                            .text_color(theme.foreground),
                    )
                    .into_any_element()
            }
            None => div().font_medium().child(type_name.clone()).into_any_element(),
        };
        let title_font = crate::editor::prose_font(cx);
        let lead_summary = self.summary_index().and_then(|ix| self.render_lead_summary(ix, window, cx));
        if self.note.is_some() {
            let what = match &self.ty {
                Some(_) => format!("Note · {type_name} fields"),
                None => format!("Note · {type_name}"),
            };
            return v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .text_color(muted)
                        .child(type_icon)
                        .child(div().debug_selector(|| "sheet-note".into()).child(what)),
                )
                .child(
                    div()
                        .truncate()
                        .font_family(title_font)
                        .text_size(px(26.))
                        .line_height(relative(1.4))
                        .font_weight(FontWeight::BOLD)
                        .child(self.meta.name.clone()),
                )
                .children(lead_summary)
                .children(self.render_preview_controls(cx));
        }
        // Only unreviewed agent entries need a prominent badge on the sheet;
        // human/reviewed provenance and the raw ID live quietly in the inspector.
        let agent_badge = (self.meta.provenance == Provenance::Agent).then(|| provenance_badge(self.meta.provenance, cx));
        let stale = (!self.stale.is_empty()).then(|| {
            let scenes: Vec<String> = (self.stale.iter())
                .map(|s| if s.missing { format!("{} (deleted)", s.title) } else { s.title.clone() })
                .collect();
            let id = self.meta.id.clone();
            h_flex()
                .debug_selector(|| "sheet-stale".into())
                .mt_1()
                .px_2p5()
                .py_1p5()
                .gap_2()
                .rounded(px(4.))
                .bg(warning.opacity(0.1))
                .border_1()
                .border_color(warning.opacity(0.3))
                .text_xs()
                .text_color(warning)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(format!("● Scenes changed since this was written: {}", scenes.join(", "))),
                )
                .child(
                    Button::new("sheet-mark-up-to-date")
                        .outline()
                        .xsmall()
                        .label("Mark up to date")
                        .tooltip("It has been checked against these scenes")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(EntitySheetEvent::MarkUpToDate(id.clone())))),
                )
        });
        let name_focused = self.name.read(cx).focus_handle(cx).is_focused(window);
        let name_tracked = self
            .knowledge
            .tracked_fields
            .contains_key(&(longhand_core::entity::NAME_KEY.to_owned(), None));
        let name_timed = !self.changes_for_field(longhand_core::entity::NAME_KEY).is_empty()
            || self.editing_change.as_ref().is_some_and(|d| d.field == longhand_core::entity::NAME_KEY);
        let title_group: SharedString = "sheet-title-row".into();
        let name_track_btn = self
            .render_track_fact_button(longhand_core::entity::NAME_KEY, None, !self.meta.name.trim().is_empty(), cx)
            .map(|btn| {
                div()
                    .flex_none()
                    .when(!name_focused && !name_tracked, |el| {
                        el.invisible().group_hover(title_group.clone(), |s| s.visible())
                    })
                    .child(btn)
            });
        let name_time_btn = div()
            .flex_none()
            .when(!name_focused && !name_timed, |el| {
                el.invisible().group_hover(title_group.clone(), |s| s.visible())
            })
            .child(self.render_time_button(longhand_core::entity::NAME_KEY, cx));

        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .text_color(muted)
                    .child(type_icon)
                    .child(type_display)
                    .children(agent_badge.map(|b| div().ml_auto().child(b))),
            )
            .child(
                h_flex()
                    .group(title_group)
                    .items_center()
                    .gap_1()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.name)
                                .appearance(false)
                                .bordered(false)
                                .p_0()
                                .h_auto()
                                .font_family(title_font)
                                .text_size(px(26.))
                                .line_height(relative(1.4))
                                .font_weight(FontWeight::BOLD),
                        ),
                    )
                    .children(name_track_btn)
                    .child(name_time_btn),
            )
            .children(self.render_field_changes(longhand_core::entity::NAME_KEY, cx))
            .children(self.render_world_breadcrumb(cx))
            .children(lead_summary)
            .children(self.render_preview_controls(cx))
            .children(stale)
    }

    fn render_fields_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, hover) = (theme.muted_foreground, theme.list_hover);
        let filled = self.filled_fields_count();
        let chevron = if self.fields_collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
        let summary = (self.fields_collapsed && filled > 0).then(|| format!("· {filled}"));
        let tip = if self.fields_collapsed { "Show details" } else { "Hide details" };
        h_flex().child(
            h_flex()
                .id("sheet-fields-toggle")
                .debug_selector(|| "sheet-fields-toggle".into())
                .items_center()
                .gap_1()
                .px_1()
                .py_0p5()
                .ml(px(-4.))
                .rounded(px(4.))
                .text_xs()
                .text_color(muted)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .tooltip(crate::keys::tip(tip))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.fields_collapsed = !this.fields_collapsed;
                    cx.notify();
                }))
                .child(Icon::new(chevron).xsmall())
                .child(div().font_medium().child("Details"))
                .children(summary.map(|s| div().text_color(muted.opacity(0.8)).child(s))),
        )
    }
}

impl Render for EntitySheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.calendars_dirty) {
            self.refresh_date_calendars(window, cx);
        }
        let focus_mode = self.body.read(cx).focus_mode();
        let width = crate::editor::prose_column_width(focus_mode, window, cx);
        let this = cx.entity().downgrade();
        let desk_side = |id| {
            let this = this.clone();
            crate::page::desk_side(id, move |window, cx| {
                this.update(cx, |this, cx| this.focus(window, cx)).ok(); // gone with its window
            })
        };
        let summary_ix = self.summary_index();
        let has_detail_fields = self.fields.iter().enumerate().any(|(ix, _)| Some(ix) != summary_ix)
            || (self.travel.is_location && self.note.is_none())
            || !self.others.is_empty();
        let has_visible_details = self.has_visible_details(window, cx);
        let show_form = !focus_mode || self.form_open;
        let toolbar = (!focus_mode).then(|| self.body.update(cx, |body, cx| body.toolbar(cx)));

        let header = div()
            .flex()
            .debug_selector(|| "entity-sheet-header".into())
            .flex_none()
            .justify_center()
            .key_context(FIELDS_CONTEXT)
            .child(desk_side("header-desk-left"))
            .child(div().w_full().max_w(width).px_6().pt_5().pb_1().child(self.render_header(window, cx)))
            .child(desk_side("header-desk-right"));

        let toggle = (has_detail_fields && (has_visible_details || self.fields_collapsed)).then(|| {
            div()
                .flex()
                .flex_none()
                .justify_center()
                .key_context(FIELDS_CONTEXT)
                .child(desk_side("toggle-desk-left"))
                .child(div().w_full().max_w(width).px_6().pt_1().pb_0p5().child(self.render_fields_toggle(cx)))
                .child(desk_side("toggle-desk-right"))
        });

        let footer = (!self.fields_collapsed).then(|| self.render_disclosure_footer(window, cx)).flatten();
        let fields = (has_detail_fields && !self.fields_collapsed && (has_visible_details || footer.is_some())).then(|| {
            let column = v_flex()
                .w_full()
                .max_w(width)
                .px_6()
                .gap_1()
                .when(has_visible_details, |col| col.child(self.render_details_sections(window, cx)))
                .children(footer);
            div()
                .id("entity-sheet-fields")
                .debug_selector(|| "entity-sheet-fields".into())
                .key_context(FIELDS_CONTEXT)
                .flex_none()
                .h_auto()
                .pb_2()
                .flex()
                .justify_center()
                .child(desk_side("fields-desk-left"))
                .child(column)
                .child(desk_side("fields-desk-right"))
        });

        let divider = div()
            .flex()
            .flex_none()
            .justify_center()
            .child(desk_side("divider-desk-left"))
            .child(
                div()
                    .w_full()
                    .max_w(width)
                    .px_6()
                    .pt_1()
                    .child(div().w_full().h(px(1.)).bg(cx.theme().border.opacity(0.6))),
            )
            .child(desk_side("divider-desk-right"));

        if std::mem::take(&mut self.scroll_to_caret) && !focus_mode {
            let this = cx.entity().downgrade();
            window.defer(cx, move |_, cx| {
                this.update(cx, |sheet, cx| {
                    sheet.scroll_caret_into_view(cx);
                    cx.notify();
                })
                .ok();
            });
        }

        let body_area = if focus_mode && !self.form_open {
            v_flex()
                .flex_1()
                .min_h_0()
                .relative()
                .child(crate::page::backdrop(width, cx))
                .child(div().flex_1().min_h_0().child(self.body.clone()))
                .into_any_element()
        } else {
            let prose_row = div()
                .flex()
                .flex_none()
                .justify_center()
                .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                    if this.body.read(cx).text_focused(window, cx)
                        && (!this.body.read(cx).focus_mode() || this.form_open)
                    {
                        window.focus_prev(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(desk_side("prose-desk-left"))
                .child(div().debug_selector(|| "sheet".into()).w_full().max_w(width).child(self.body.clone()))
                .child(desk_side("prose-desk-right"));

            let prose_tail = div()
                .id("entity-sheet-prose-tail")
                .debug_selector(|| "entity-sheet-prose-tail".into())
                .flex_1()
                .min_h(px(32.))
                .w_full()
                .flex()
                .justify_center()
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.body.update(cx, |body, cx| body.focus_at_end(window, cx));
                    }),
                )
                .child(desk_side("tail-desk-left"))
                .child(div().w_full().max_w(width))
                .child(desk_side("tail-desk-right"));

            v_flex()
                .flex_1()
                .min_h_0()
                .relative()
                .child(crate::page::backdrop(width, cx))
                .child(
                    div()
                        .id("entity-sheet-scroll")
                        .debug_selector(|| "entity-sheet-scroll".into())
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .child(
                            v_flex()
                                .w_full()
                                .min_h_full()
                                .when(show_form, |this| {
                                    this.child(tab_moves_focus(header))
                                        .children(toggle)
                                        .children(fields.map(tab_moves_focus))
                                        .child(divider)
                                })
                                .child(prose_row)
                                .child(prose_tail),
                        )
                        .vertical_scrollbar(&self.scroll),
                )
                .into_any_element()
        };

        v_flex()
            .size_full()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_focus_fields))
            .on_action(cx.listener(Self::on_focus_prose))
            .on_action(cx.listener(Self::on_focus_previous_field))
            .children(toolbar)
            .child(body_area)
    }
}
