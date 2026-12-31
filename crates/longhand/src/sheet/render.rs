//! Drawing a Codex entity dossier: a structured full-pane canvas with a clear
//! masthead, carded key–value attributes, relational facts & knowledge tables,
//! and a Notes card with its own inline formatting toolbar.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, OutdentInline};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::Provenance;

use super::{CONTEXT, EntitySheet, EntitySheetEvent, FIELDS_CONTEXT, VIEW_CONTEXT, card, tab_moves_focus};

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
        .px_2()
        .py_0p5()
        .rounded(px(4.))
        .border_1()
        .border_color(border)
        .text_size(card::text_xs(cx))
        .text_color(fg)
        .when(provenance == Provenance::Agent, |this| this.bg(theme.warning.opacity(0.12)).font_semibold())
        .child(provenance.label())
}

impl EntitySheet {
    pub(super) fn render_stale_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.stale.is_empty() {
            return None;
        }
        let warning = cx.theme().warning;
        let scenes: Vec<String> = (self.stale.iter())
            .map(|s| if s.missing { format!("{} (deleted)", s.title) } else { s.title.clone() })
            .collect();
        let id = self.meta.id.clone();
        Some(
            h_flex()
                .debug_selector(|| "sheet-stale".into())
                .px_3()
                .py_1p5()
                .gap_2()
                .items_center()
                .rounded(px(5.))
                .bg(warning.opacity(0.1))
                .border_1()
                .border_color(warning.opacity(0.35))
                .text_size(card::text_xs(cx))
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
                        .tab_stop(false)
                        .label("Mark up to date")
                        .tooltip("It has been checked against these scenes")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(EntitySheetEvent::MarkUpToDate(id.clone())))),
                ),
        )
    }

    fn render_header(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, muted_bg, hover, border, input_border, ring, page_bg) = (
            theme.muted_foreground,
            theme.muted,
            theme.list_hover,
            theme.border,
            theme.input,
            theme.ring,
            theme.background,
        );
        let type_name = match (&self.type_label, &self.ty) {
            (Some(label), Some(_)) => label.clone(),
            (_, Some(ty)) => ty.name.clone(),
            (_, None) => format!("{} (type not found)", self.note.as_deref().unwrap_or(self.meta.kind.as_str())),
        };
        let type_icon = Icon::empty()
            .path(crate::assets::type_icon(self.ty.as_ref().and_then(|t| t.icon.as_deref())))
            .xsmall()
            .text_color(muted);
        let type_pill = match &self.type_picker {
            Some(picker) => {
                let chars = u16::try_from(type_name.chars().count()).unwrap_or(24).clamp(6, 28);
                let width = card::zpx(f32::from(chars) * 6.8 + 28., cx);
                h_flex()
                    .items_center()
                    .gap_1()
                    .pl_2()
                    .pr_0p5()
                    .rounded(px(4.))
                    .bg(muted_bg)
                    .border_1()
                    .border_color(border.opacity(0.8))
                    .hover(move |s| s.border_color(input_border).bg(hover.opacity(0.7)))
                    .child(type_icon)
                    .child(
                        div()
                            .debug_selector(|| "sheet-type".into())
                            .w(width)
                            .child(
                                Select::new(picker)
                                    .xsmall()
                                    .h_auto()
                                    .appearance(false)
                                    .px_1()
                                    .menu_width(px(220.))
                                    .text_size(card::text_xs(cx))
                                    .text_color(theme.foreground),
                            ),
                    )
                    .into_any_element()
            }
            None => h_flex()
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
                .child(type_name.clone())
                .into_any_element(),
        };
        let lead_summary = self.summary_index().and_then(|ix| self.render_lead_summary(ix, window, cx));
        if self.note.is_some() {
            let what = match &self.ty {
                Some(_) => format!("Note · {type_name} fields"),
                None => format!("Note · {type_name}"),
            };
            let note_pill = h_flex()
                .items_center()
                .gap_1p5()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .bg(muted_bg)
                .border_1()
                .border_color(border.opacity(0.7))
                .text_size(card::text_xs(cx))
                .text_color(muted)
                .child(
                    Icon::empty()
                        .path(crate::assets::type_icon(self.ty.as_ref().and_then(|t| t.icon.as_deref())))
                        .xsmall()
                        .text_color(muted),
                )
                .child(div().debug_selector(|| "sheet-note".into()).child(what));
            return v_flex()
                .w_full()
                .gap_2()
                .pb_4()
                .border_b_1()
                .border_color(border)
                .child(h_flex().items_center().child(note_pill))
                .child(
                    div()
                        .truncate()
                        .text_size(card::text_title(cx))
                        .line_height(relative(1.3))
                        .font_weight(FontWeight::BOLD)
                        .child(self.meta.name.clone()),
                )
                .children(lead_summary)
                .children(self.render_preview_controls(cx));
        }

        // Only unreviewed agent entries need a prominent badge on the dossier;
        // human/reviewed provenance and the raw ID live quietly in the inspector.
        let agent_badge = (self.meta.provenance == Provenance::Agent).then(|| provenance_badge(self.meta.provenance, cx));
        let top_right = h_flex().flex_wrap()
            .items_center()
            .gap_2()
            .children(agent_badge)
            .children(self.render_mode_toggle(cx));
        let stale = self.render_stale_banner(cx);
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

        let name_shell = div()
            .flex_1()
            .min_w_0()
            .ml(px(-6.))
            .px_1p5()
            .py(px(1.))
            .rounded(px(5.))
            .border_1()
            .border_color(if name_focused { ring } else { transparent_black() })
            .when(name_focused, move |d| d.bg(page_bg))
            .when(!name_focused, move |d| d.hover(move |s| s.bg(hover.opacity(0.55))))
            .child(
                Input::new(&self.name)
                    .appearance(false)
                    .bordered(false)
                    .p_0()
                    .h_auto()
                    .text_size(card::text_title(cx))
                    .line_height(relative(1.3))
                    .font_weight(FontWeight::BOLD),
            );

        v_flex()
            .w_full()
            .gap_1p5()
            .pb_3()
            .border_b_1()
            .border_color(border)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(type_pill)
                    .children(self.review_button(None, cx))
                    .child(top_right),
            )
            .child(
                h_flex()
                    .group(title_group)
                    .items_center()
                    .gap_1()
                    .child(name_shell)
                    .children(self.review_count("name",cx))
                    .children(name_track_btn)
                    .child(name_time_btn),
            )
            .children(self.render_field_changes(longhand_core::entity::NAME_KEY, cx))
            .children(self.render_world_breadcrumb(cx))
            .children(lead_summary)
            .children(self.render_preview_controls(cx))
            .children(stale)
    }
}

impl Render for EntitySheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.calendars_dirty) {
            self.refresh_date_calendars(window, cx);
        }
        if std::mem::take(&mut self.refs_dirty) {
            self.refresh_ref_selects(window, cx);
        }
        let focus_mode = self.body.read(cx).focus_mode();
        let show_form = !focus_mode || self.form_open;

        if std::mem::take(&mut self.scroll_to_caret) && !focus_mode {
            let this = cx.entity().downgrade();
            let visit = self.scroll_visit;
            window.defer(cx, move |_, cx| {
                this.update(cx, |sheet, cx| {
                    if sheet.scroll_visit != visit { return; }
                    sheet.scroll_caret_into_view(cx);
                    cx.notify();
                })
                .ok();
            });
        }

        let body_area = if let Some(key)=&self.draft {
            self.render_draft(key.as_deref(),window,cx)
        } else if focus_mode && !self.form_open {
            let width = crate::editor::prose_column_width(focus_mode, window, cx);
            v_flex()
                .flex_1()
                .min_h_0()
                .relative()
                .child(crate::page::backdrop(width, cx))
                .child(div().flex_1().min_h_0().child(self.body.clone()))
                .into_any_element()
        } else if self.is_view_mode() {
            let header = div()
                .debug_selector(|| "entity-sheet-header".into())
                .w_full()
                .child(self.render_view_header(cx));
            let sections = self.render_view_sections(cx).map(|el| {
                div()
                    .debug_selector(|| "entity-sheet-view-sections".into())
                    .w_full()
                    .child(el)
            });
            let has_prose = !self.prose(cx).trim().is_empty();
            let notes_card = has_prose.then(|| {
                let notes_header = card::section_header("Notes", None, None, true, cx);
                let notes_body = div().debug_selector(|| "sheet".into()).w_full().child(self.body.clone());
                card::section_card(cx).child(notes_header).child(notes_body)
            });
            let has_summary = self.summary_index().is_some_and(|ix| {
                let Some(field) = self.fields.get(ix) else { return false };
                let (val, changed) = self.effective_value(&field.def.key);
                val.as_ref().is_some_and(|v| !super::fields::scalar_text(v).trim().is_empty()) || changed
            });
            let empty_card = (sections.is_none() && notes_card.is_none() && !has_summary)
                .then(|| self.render_view_empty(cx));

            let content = v_flex()
                .w_full()
                .max_w(card::zpx(card::DOSSIER_MAX_WIDTH, cx))
                .mx_auto()
                .min_h_full()
                .px_6()
                .py_4()
                .gap_3()
                .child(header)
                .children(sections)
                .children(notes_card)
                .children(empty_card);

            div()
                .id("entity-sheet-scroll")
                .debug_selector(|| "entity-sheet-scroll".into())
                .key_context(VIEW_CONTEXT)
                .track_focus(&self.view_focus)
                .on_action(cx.listener(Self::on_scroll_up))
                .on_action(cx.listener(Self::on_scroll_down))
                .on_action(cx.listener(Self::on_page_up))
                .on_action(cx.listener(Self::on_page_down))
                .flex_1()
                .min_h_0()
                .w_full()
                .bg(cx.theme().background)
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(content)
                .vertical_scrollbar(&self.scroll)
                .into_any_element()
        } else {
            let summary_ix = self.summary_index();
            let has_detail_fields = self.fields.iter().enumerate().any(|(ix, _)| Some(ix) != summary_ix)
                || (self.travel.is_location && self.note.is_none())
                || !self.others.is_empty();
            let has_visible_details = self.has_visible_details();

            let header = div()
                .debug_selector(|| "entity-sheet-header".into())
                .w_full()
                .key_context(FIELDS_CONTEXT)
                .child(self.render_header(window, cx));

            let footer = self.render_quick_add_bar(cx);
            let fields = (has_detail_fields && (has_visible_details || footer.is_some())).then(|| {
                v_flex()
                    .id("entity-sheet-fields")
                    .debug_selector(|| "entity-sheet-fields".into())
                    .key_context(FIELDS_CONTEXT)
                    .w_full()
                    .gap_3()
                    .when(has_visible_details, |col| col.child(self.render_details_sections(window, cx)))
                    .children(footer)
            });

            let notes_toolbar = (!focus_mode).then(|| {
                self.body.update(cx, |body, cx| body.inline_toolbar(window, cx)).into_any_element()
            });
            let notes_header = card::section_header("Notes", None, notes_toolbar, true, cx);
            let notes_body = div()
                .debug_selector(|| "sheet".into())
                .w_full()
                .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                    if this.body.read(cx).text_focused(window, cx)
                        && (!this.body.read(cx).focus_mode() || this.form_open)
                    {
                        window.focus_prev(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(self.body.clone());
            let notes_pad = div()
                .id("entity-sheet-notes-pad")
                .w_full()
                .h(px(20.))
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.body.update(cx, |body, cx| body.focus_at_end(window, cx));
                    }),
                );
            let notes_card = card::section_card(cx).child(notes_header).child(notes_body).child(notes_pad);

            let prose_tail = div()
                .id("entity-sheet-prose-tail")
                .debug_selector(|| "entity-sheet-prose-tail".into())
                .flex_1()
                .min_h(px(28.))
                .w_full()
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.body.update(cx, |body, cx| body.focus_at_end(window, cx));
                    }),
                );

            let content = v_flex()
                .w_full()
                .max_w(card::zpx(card::DOSSIER_MAX_WIDTH, cx))
                .mx_auto()
                .min_h_full()
                .px_6()
                .py_4()
                .gap_3()
                .when(show_form, |this| {
                    this.child(tab_moves_focus(header))
                        .children(fields.map(tab_moves_focus))
                })
                .child(notes_card)
                .child(prose_tail);

            div()
                .id("entity-sheet-scroll")
                .debug_selector(|| "entity-sheet-scroll".into())
                .flex_1()
                .min_h_0()
                .w_full()
                .bg(cx.theme().background)
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(content)
                .vertical_scrollbar(&self.scroll)
                .into_any_element()
        };

        v_flex()
            .when(self.draft.is_none(),|d|d.size_full())
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_toggle_edit_mode))
            .on_action(cx.listener(Self::on_focus_fields))
            .on_action(cx.listener(Self::on_focus_prose))
            .on_action(cx.listener(Self::on_focus_previous_field))
            .child(body_area)
    }
}
