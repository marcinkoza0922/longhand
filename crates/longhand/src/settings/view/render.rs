//! Drawing a settings view: the search field, the list of pages, and the
//! rows (name, description, manual link, control, reset button), or the
//! search's matches with their pages.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::controls::{default_label, value_label};
use super::{CONTEXT, FieldInput, ROW_CONTEXT, SettingsEvent, SettingsView};
use crate::fuzzy;
use crate::keys;
use crate::settings::registry::{Control, Setting};

/// The width of the rows' column.
const MEASURE: f32 = 760.;
/// Reserve the widest field and a separate slot for Reset on every row.
const FIELD_WIDTH: f32 = 280.;
const RESET_WIDTH: f32 = 56.;

impl SettingsView {
    #[expect(clippy::too_many_arguments, reason = "row rendering takes index, setting, search context, manual flag, window, and context")]
    fn render_row(
        &mut self,
        ix: usize,
        setting: &'static Setting,
        page: Option<&'static str>,
        positions: &[usize],
        show_manual: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self.rows.entry(setting.key).or_insert_with(|| cx.focus_handle()).clone();
        let value = self.value(setting, cx);
        let modified = self.is_changed(setting, cx);
        let read_only = self.read_only(cx);
        let control = self.render_control(ix, setting, value.as_ref(), read_only, window, cx);
        let theme = cx.theme();
        let (muted, accent) = (theme.muted_foreground, theme.blue);
        let style = HighlightStyle { color: Some(accent), font_weight: Some(FontWeight::BOLD), ..Default::default() };
        let ranges = fuzzy::highlight_ranges(setting.name, positions, setting.name.len());
        let name = StyledText::new(setting.name).with_highlights(ranges.into_iter().map(|r| (r, style)));
        let title = h_flex()
            .flex_wrap()
            .min_h(px(28.))
            .items_center()
            .gap_1p5()
            .child(div().font_semibold().child(name))
            .when(modified, |this| this.child(div().text_xs().text_color(accent).child("Changed")))
            .children(page.map(|p| div().text_xs().text_color(muted).child(format!("{p} › {}", setting.group))));
        let manual = show_manual.then(|| manual_title(setting.manual)).flatten().map(|title| {
            Button::new(("settings-manual", ix))
                .ghost()
                .xsmall()
                .compact()
                .text_color(theme.muted_foreground)
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(format!("Manual: {title}"))
                        .child(Icon::empty().path(assets::IconName::ArrowUpRight.path()).xsmall()),
                )
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::OpenManual(setting.manual))))
        });
        let overridden = self.source.overridden(setting.key, cx).map(|note| {
            div()
                .id(("settings-overridden", ix))
                .text_sm()
                .text_color(theme.warning)
                .cursor_pointer()
                .hover(|this| this.underline())
                .child(note)
                .tooltip(keys::tip(format!("Open it in {}", self.scope.other().title())))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::OpenOther(setting.key.to_owned()))))
        });
        let under = match setting.control {
            Control::Rules { .. } => Some(self.render_rules(setting, read_only, cx)),
            Control::Guidelines => Some(self.render_guidelines(setting, value.as_ref(), read_only, cx)),
            Control::Multiline { .. } => match self.fields.get(setting.key).map(|f| &f.input) {
                Some(FieldInput::Lines(input)) => Some(div().mt_2().w_full().child(Textarea::new(input).small().disabled(read_only)).into_any_element()),
                _ => None,
            },
            Control::Templates => if read_only { None } else { self.source.templates() },
            Control::World => if read_only { None } else { self.source.world() },
            Control::Fields
            | Control::Levels
            | Control::Folder
            | Control::Cover
            | Control::Switch
            | Control::Choice(_)
            | Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Date
            | Control::Key
            | Control::Theme { .. }
            | Control::Font { .. }
            | Control::Options { .. } => None,
        };
        let error = self.errors.get(setting.key).cloned();
        let reset = (modified && !read_only).then(|| {
            Button::new(("settings-reset", ix))
                .ghost()
                .xsmall()
                .label("Reset")
                .tooltip(if setting.key == "manuscript.stage" { "Reset stage".into() } else { format!("Back to the default: {}", default_label(setting)) })
                .on_click(cx.listener(move |this, _, _, cx| this.reset(setting, cx)))
        });
        let active = focus.contains_focused(window, cx) || self.row_dropdown_open(setting.key, cx);
        // The world editor has its own focus indicators for each field.
        let world = matches!(setting.control, Control::World);
        let theme = cx.theme();
        div()
            .id(("settings-row", ix))
            .key_context(ROW_CONTEXT)
            .track_focus(&focus)
            .px_3()
            .py_2()
            .rounded_md()
            .when(active && !world, |this| this.bg(theme.list_active))
            .child(
                h_flex()
                    .when(active && world, |header| header.rounded_md().bg(theme.list_active))
                    .flex_wrap()
                    .gap_x_4()
                    .gap_y_2()
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(200.))
                            .gap_0p5()
                            .child(title)
                            .when_some(matches!(setting.key, "manuscript.stage" | "manuscript.numbering_scope").then(|| self.source.inherited(setting.key, cx)).flatten(), |column, inherited| {
                                column.child(div().text_xs().text_color(muted).child(inherited))
                            })
                            .when(!setting.description.is_empty(), |column| {
                                column.child(div().text_sm().text_color(muted).child(setting.description))
                            })
                            .children(overridden)
                            .children(error.map(|e| div().text_sm().text_color(theme.danger).child(e)))
                            .children(manual.map(|m| h_flex().pt_0p5().child(m))),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .w(px(FIELD_WIDTH + RESET_WIDTH))
                            .max_w_full()
                            .items_start()
                            .child(h_flex().flex_1().min_w_0().min_h(px(28.)).child(control))
                            .child(h_flex().flex_none().w(px(RESET_WIDTH)).h(px(28.)).justify_end().children(reset)),
                    ),
            )
            .children(under)
            .into_any_element()
    }

    fn render_control(
        &mut self,
        ix: usize,
        setting: &'static Setting,
        value: Option<&toml::Value>,
        read_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &setting.control {
            Control::Switch => {
                let on = value.and_then(toml::Value::as_bool).unwrap_or(false);
                Switch::new(("settings-switch", ix))
                    .checked(on)
                    .disabled(read_only)
                    .accessibility_label(setting.name)
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        this.write(setting, Some(toml::Value::Boolean(*checked)), cx);
                    }))
                    .into_any_element()
            }
            Control::Choice(_) | Control::Theme { .. } | Control::Font { .. } | Control::Options { .. } => {
                self.render_dropdown(setting, read_only)
            }
            Control::Rules { .. }
            | Control::Guidelines
            | Control::Multiline { .. }
            | Control::Templates
            | Control::World => div().into_any_element(),
            Control::Fields | Control::Levels => Button::new(("settings-open-schemas", ix))
                .outline()
                .small()
                .label("Open Schemas")
                .disabled(read_only)
                .on_click(cx.listener(|this, _, window, cx| this.show_page("Schemas", window, cx)))
                .into_any_element(),
            Control::Folder => Button::new(("settings-folder", ix))
                .outline()
                .small()
                .max_w(px(270.))
                .child(div().truncate().child(value_label(setting, value)))
                .disabled(read_only)
                .on_click(cx.listener(move |this, _, _, cx| this.choose_folder(setting, cx)))
                .into_any_element(),
            Control::Cover => {
                let name = value.and_then(toml::Value::as_str);
                let file = self.source.project_root(cx).and_then(|root| Some(root.join(name?)));
                crate::export::cover::control(
                    name.zip(file.as_deref()), read_only,
                    cx.listener(move |this, _, _, cx| this.choose_cover(setting, cx)),
                    cx.listener(move |this, _, _, cx| this.write(setting, None, cx)),
                    cx,
                )
            }
            Control::Date => {
                let input = match self.fields.get(setting.key).map(|f| &f.input) {
                    Some(FieldInput::Line(input)) => Input::new(input).small().disabled(read_only).into_any_element(),
                    _ => div().into_any_element(),
                };
                div().w(px(140.)).child(input).into_any_element()
            }
            Control::Number(range) => {
                let unit = range.unit;
                let input = match self.fields.get(setting.key).map(|f| &f.input) {
                    Some(FieldInput::Line(input)) => Input::new(input).small().disabled(read_only).into_any_element(),
                    _ => div().into_any_element(),
                };
                h_flex()
                    .gap_2()
                    .child(div().w(px(96.)).child(input))
                    .when(!unit.is_empty(), |this| {
                        this.child(div().text_sm().text_color(cx.theme().muted_foreground).child(unit))
                    })
                    .into_any_element()
            }
            Control::Text { .. } | Control::Line { .. } | Control::Lines { .. } => {
                let input = match self.fields.get(setting.key).map(|f| &f.input) {
                    Some(FieldInput::Line(input)) => Input::new(input).small().disabled(read_only).into_any_element(),
                    Some(FieldInput::Lines(input)) => Textarea::new(input).small().disabled(read_only).into_any_element(),
                    None => div().into_any_element(),
                };
                div().w_full().child(input).into_any_element()
            }
            Control::Key => {
                let focus = self.key_fields.entry(setting.key).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone();
                let recording = focus.is_focused(window);
                let theme = cx.theme();
                let label = if recording { "Press a key…".to_owned() } else { value_label(setting, value) };
                div()
                    .id(("settings-key", ix))
                    .track_focus(&focus)
                    .min_w(px(120.))
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .border_1()
                    .border_color(if recording { theme.ring } else { theme.input })
                    .text_sm()
                    .text_center()
                    .when(recording, |this| this.text_color(theme.muted_foreground))
                    .child(label)
                    .when(!read_only, |this| {
                        this.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| this.activate(setting, window, cx)))
                    })
                    .into_any_element()
            }
        }
    }

    /// Under the search's matches: none matched (search the manual), and the
    /// other scope's matches.
    fn render_search_footer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let query = self.query.trim().to_owned();
        if query.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let mut footer = v_flex().gap_2().px_3().py_3();
        if self.hits.is_empty() {
            footer = footer.child(div().text_color(theme.muted_foreground).child("No setting matches."));
            let q = query.clone();
            footer = footer.child(
                Button::new("settings-search-manual")
                    .ghost()
                    .small()
                    .label(format!("Search the manual for “{query}”"))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::SearchManual(q.clone())))),
            );
        }
        if let Some(matches) = self.render_bindings_matches(cx) {
            footer = footer.child(matches);
        }
        if !self.other_hits.is_empty() {
            let names: Vec<&str> = self.other_hits.iter().take(3).map(|h| h.setting.name).collect();
            let count = self.other_hits.len();
            let label = format!(
                "{count} {} in {}: {}{}",
                if count == 1 { "match" } else { "matches" },
                self.scope.other().title(),
                names.join(", "),
                if count > names.len() { ", …" } else { "" }
            );
            footer = footer.child(
                Button::new("settings-other")
                    .ghost()
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::OpenOther(query.clone())))),
            );
        }
        Some(footer.into_any_element())
    }
}

/// "Prose typography" for `appearance.md#prose-typography`: the heading of
/// the manual's section, or the chapter's title.
fn manual_title(location: &str) -> Option<String> {
    let (chapter, anchor) = crate::manual::locate(location)?;
    let chapter = crate::manual::chapters().get(chapter)?;
    match anchor {
        Some(anchor) => crate::manual::headings(chapter.source).into_iter().find(|h| h.anchor == anchor).map(|h| h.title),
        None => Some(chapter.title.clone()),
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visible = self.visible();
        for setting in &visible {
            match setting.control {
                Control::Number(_)
                | Control::Text { .. }
                | Control::Line { .. }
                | Control::Lines { .. }
                | Control::Multiline { .. }
                | Control::Date => {
                    self.sync_field(setting, window, cx);
                }
                Control::Choice(_) | Control::Options { .. } | Control::Theme { .. } | Control::Font { .. } => {
                    self.sync_dropdown(setting, window, cx);
                }
                Control::Levels
                | Control::Fields
                | Control::Templates
                | Control::World
                | Control::Folder
                | Control::Cover
                | Control::Switch
                | Control::Key
                | Control::Rules { .. }
                | Control::Guidelines => {}
            }
        }
        let searching = !self.query.trim().is_empty();
        let mut items: Vec<AnyElement> = Vec::new();
        self.row_items.clear();
        if !searching
            && crate::settings::registry::page_section(self.scope, self.page) == Some("All manuscripts")
        {
            items.push(
                div()
                    .px_3()
                    .pb_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Applies to all manuscripts in this project.")
                    .into_any_element(),
            );
        }
        if let Some(problem) = self.render_problem(cx) {
            items.push(div().pb_2().child(problem).into_any_element());
        }
        if let Some(notice) = self.notice.clone() {
            items.push(div().px_3().pb_2().text_sm().text_color(cx.theme().muted_foreground).child(notice).into_any_element());
        }
        let mut group = None;
        let mut last_manual: Option<&'static str> = None;
        for (ix, setting) in visible.iter().copied().enumerate() {
            if !searching && group != Some(setting.group) {
                group = Some(setting.group);
                last_manual = None;
                let first = ix == 0;
                items.push(
                    div()
                        .px_3()
                        .when(!first, |this| this.pt_4())
                        .pb_1()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().muted_foreground)
                        .child(setting.group.to_uppercase())
                        .into_any_element(),
                );
            }
            let show_manual = searching || last_manual != Some(setting.manual);
            last_manual = Some(setting.manual);
            let (page, positions) = match self.hits.get(ix).filter(|_| searching) {
                Some(hit) => (Some(setting.page), hit.positions.clone()),
                None => (None, Vec::new()),
            };
            self.row_items.push(items.len());
            let row = self.render_row(ix, setting, page, &positions, show_manual, window, cx);
            items.push(row);
        }
        if let Some(footer) = self.render_search_footer(cx) {
            items.push(footer);
        }
        // The rows are the list's own children, so it can scroll to one.
        let pane = if self.showing_bindings() {
            self.bindings_view(window, cx).into_any_element()
        } else if self.showing_schemas(cx)
            && let Some(schemas) = self.source.fields()
        {
            schemas
        } else {
            div()
                .relative()
                .size_full()
                .child(
                    v_flex()
                        .id("settings-list")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .px_4()
                        .py_3()
                        .gap_1()
                        .children(items.into_iter().map(|item| div().w_full().max_w(px(MEASURE)).child(item))),
                )
                .vertical_scrollbar(&self.scroll)
                .into_any_element()
        };
        let theme = cx.theme();
        v_flex()
            .id("settings")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &crate::workspace::Help, _, cx| {
                cx.emit(SettingsEvent::OpenManual("settings.md"));
            }))
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_back))
            .on_action(cx.listener(Self::on_leave_field))
            .size_full()
            .bg(theme.background)
            .child(self.render_header(cx))
            .child(h_flex().flex_1().min_h_0().items_start().child(self.render_pages(cx)).child(div().flex_1().h_full().min_w_0().child(pane)))
    }
}
