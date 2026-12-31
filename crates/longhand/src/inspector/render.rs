//! Drawing the inspector: its collapsible sections, link rows and inline
//! links, form fields, and the `Render` that picks what to show for the
//! subject.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{CONTEXT, Colors, Inspector, InspectorEvent, Section, Subject};
use crate::binder::BinderRef;
use crate::empty_state::{Empty, Room};
use crate::workspace::ToggleInspector;

/// Options controlling a collapsible section's header and default state.
#[derive(Default)]
pub(super) struct SectionOpts {
    pub detail: Option<String>,
    pub tooltip: Option<&'static str>,
    /// Show a subtle warning highlight on the count/header (e.g. stale/conflict).
    pub alert: bool,
    /// If true and the writer has not explicitly collapsed the section, start it open.
    pub expand_when_alert: bool,
}

impl Inspector {
    #[cfg(test)]
    pub(crate) fn focus_group_for_shot(&self, key: &str, window: &mut Window, cx: &mut App) -> bool {
        let (handle, expanded) = self.shot_headers.get(key).expect("visible inspector heading");
        handle.focus(window, cx);
        *expanded
    }

    /// The next focus handle in drawing order.
    pub(super) fn next_stop(&mut self, cx: &mut Context<Self>) -> FocusHandle {
        let handle = match self.stops.get(self.next_stop) {
            Some(handle) => handle.clone(),
            None => {
                let handle = cx.focus_handle().tab_stop(true);
                self.stops.push(handle.clone());
                handle
            }
        };
        self.next_stop += 1;
        handle
    }

    pub(super) fn card_name(&self, id: &Slug) -> String {
        self.cards.get(id).map(|c| c.name.clone()).unwrap_or_else(|| format!("{id} (missing)"))
    }

    /// A section: a header that toggles it, then its body unless collapsed.
    pub(super) fn section(
        &mut self,
        section: Section,
        detail: Option<String>,
        c: Colors,
        cx: &mut Context<Self>,
        body: impl FnOnce(&mut Self, &mut Context<Self>) -> AnyElement,
    ) -> AnyElement {
        self.section_with(section, SectionOpts { detail, ..SectionOpts::default() }, c, cx, body)
    }

    /// A section with optional tooltip, warning emphasis and auto-expand override.
    pub(super) fn section_with(
        &mut self,
        section: Section,
        opts: SectionOpts,
        c: Colors,
        cx: &mut Context<Self>,
        body: impl FnOnce(&mut Self, &mut Context<Self>) -> AnyElement,
    ) -> AnyElement {
        let expand_when_alert = opts.alert && opts.expand_when_alert;
        let collapsed = self.is_collapsed(section, expand_when_alert);
        let handle = self.next_stop(cx);
        #[cfg(test)]
        self.shot_headers.insert(section.key().into(), (handle.clone(), !collapsed));
        let chevron = if collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
        let tip = match opts.tooltip {
            Some(extra) => extra,
            None if collapsed => "Show this section",
            None => "Hide this section",
        };
        let detail_color = if opts.alert { c.warning } else { c.muted };
        let header = h_flex()
            .id((ElementId::from("inspector-section"), section.key()))
            .debug_selector(|| format!("section-{}", section.key()))
            .tooltip(crate::keys::tip(tip))
            .track_focus(&handle)
            .gap_1()
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .text_xs()
            .font_semibold()
            .text_color(c.muted)
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(Icon::new(chevron).xsmall())
            .child(div().flex_1().min_w_0().truncate().child(section.title().to_uppercase()))
            .children(opts.detail.map(|d| div().flex_none().font_normal().text_color(detail_color).child(d)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if section == Section::RelatedMaterial || this.tab == super::InspectorTab::Story {
                    let opening = this.is_collapsed(section, expand_when_alert);
                    this.disclosure.entry(section).or_default().toggle(opening, window, cx);
                }
                this.toggle_section(section, expand_when_alert, cx);
            }));
        let content = (!collapsed).then(|| body(self, cx));
        if section == Section::RelatedMaterial || self.tab == super::InspectorTab::Story {
            let id = if section == Section::RelatedMaterial {
                "related-reveal".into()
            } else {
                format!("{}-reveal", section.key())
            };
            return v_flex().child(header).children(self.disclosure.entry(section).or_default().body(content, id, true)).into_any_element();
        }
        v_flex().gap_1p5().child(header).children(content).into_any_element()
    }

    /// A row that opens `target`: clickable, a tab stop, Enter or Space.
    pub(super) fn link_row(
        &mut self,
        selector: String,
        target: BinderRef,
        label: String,
        trailing: Option<String>,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.next_stop(cx);
        let ix = self.next_stop;
        // A long name wraps rather than being cut off; what is beside it
        // keeps at most half the row.
        h_flex()
            .id(("inspector-row", ix))
            .debug_selector(move || selector)
            .track_focus(&handle)
            .items_start()
            .gap_2()
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .text_sm()
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(div().flex_1().min_w_0().child(label))
            .children(trailing.map(|t| {
                div().flex_shrink_0().max_w(relative(0.5)).pt(px(2.)).text_xs().text_color(c.muted).child(t)
            }))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(InspectorEvent::Open(target.clone()))))
            .into_any_element()
    }

    /// An inline link to an entity, inside running text.
    pub(super) fn inline_link(&mut self, selector: String, id: Slug, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let name = self.card_name(&id);
        self.inline_link_to(selector, BinderRef::Entity(id), name, c, cx)
    }

    /// An inline link to anything, inside running text.
    pub(super) fn inline_link_to(
        &mut self,
        selector: String,
        target: BinderRef,
        name: String,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.next_stop(cx);
        let ix = self.next_stop;
        div()
            .id(("inspector-row", ix))
            .debug_selector(move || selector)
            .track_focus(&handle)
            .px_1p5()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .bg(c.hover.opacity(0.45))
            .text_color(c.fg)
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(name)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(InspectorEvent::Open(target.clone()))))
            .into_any_element()
    }

    /// A "Show all N…" / "Show fewer" toggle for a capped list.
    pub(super) fn list_toggle(
        &mut self,
        list_key: &'static str,
        total: usize,
        unit: &'static str,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let expanded = self.expanded_lists.contains(list_key);
        let label = if expanded {
            "Show fewer".to_owned()
        } else {
            format!("Show all {total} {unit}")
        };
        h_flex()
            .px_1()
            .pt_0p5()
            .child(
                div().debug_selector(move || format!("inspector-expand-{list_key}")).child(
                    Button::new(SharedString::from(format!("inspector-expand-{list_key}")))
                        .ghost()
                        .xsmall()
                        .text_color(c.muted)
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.expanded_lists.remove(list_key) {
                                this.expanded_lists.insert(list_key.to_owned());
                            }
                            cx.notify();
                        })),
                ),
            )
            .into_any_element()
    }
}

/// Stack inspector sections with subtle hairline separators between them.
pub(super) fn section_stack(sections: Vec<AnyElement>, c: Colors) -> AnyElement {
    let mut stack = v_flex().gap_3();
    for (ix, item) in sections.into_iter().enumerate() {
        if ix == 0 {
            stack = stack.child(item);
        } else {
            stack = stack.child(div().border_t_1().border_color(c.border.opacity(0.55)).pt_2p5().child(item));
        }
    }
    stack.into_any_element()
}

/// Keep the collapse button beside the editor, before the tabs or title.
pub(super) fn header(c: Colors, cx: &App) -> Div {
    let hide = div().debug_selector(|| "inspector-hide".into()).flex_none().child(
        Button::new("inspector-hide")
            .ghost()
            .xsmall()
            .icon(IconName::PanelRightClose)
            .tooltip(crate::keys::tooltip("Hide inspector", &ToggleInspector, cx))
            .on_click(|_, window, cx| window.dispatch_action(ToggleInspector.boxed_clone(), cx)),
    );
    h_flex()
        .flex_none()
        .h(px(36.))
        .px_1()
        .gap_0p5()
        .items_center()
        .border_b_1()
        .border_color(c.border)
        .child(hide)
}

impl Render for Inspector {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for motion in self.disclosure.values_mut() {
            motion.sample(window, cx);
        }
        self.review.sample_motion(window, cx);
        self.next_stop = 0;
        #[cfg(test)]
        {
            self.shot_headers.clear();
        }
        let c = Colors::new(cx);
        let subject = self.subject.clone();
        let header = match &subject {
            Subject::Scene(info) => self.render_scene_header(info, c, cx),
            Subject::Entity(_) => {
                let mut tabs = h_flex().flex_1().min_w_0().h_full().gap_0p5();
                let count = self.review.open_count();
                for tab in [super::InspectorTab::Details, super::InspectorTab::Review] {
                    let button = crate::choice_button::tab(tab.key(), tab.label(), self.tab == tab, cx)
                        .when(tab == super::InspectorTab::Review && count > 0, |b| b.child(count.to_string()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.switch_tab(tab, cx);
                            this.focus.focus(window, cx);
                        }));
                    tabs = tabs.child(button);
                }
                header(c, cx).child(tabs).into_any_element()
            }
            Subject::None | Subject::Section(_) | Subject::Record(_) | Subject::Finding(_) => {
                let label = match &subject {
                    Subject::Section(info) => info.level.as_str(),
                    Subject::Entity(_) => "Entry",
                    Subject::Record(info) => info.kind,
                    Subject::Finding(_) => "Issue",
                    Subject::None | Subject::Scene(_) => "Inspector",
                };
                header(c, cx)
                    .pr_3()
                    .text_xs()
                    .font_medium()
                    .text_color(c.muted)
                    .child(div().flex_1().min_w_0().truncate().child(label.to_owned()))
                    .into_any_element()
            }
        };
        let body = match &subject {
            Subject::Section(info) => {
                let blocks = vec![
                    v_flex()
                        .gap_2()
                        .px_1()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(div().font_semibold().child(info.title.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.muted)
                                        .child(format!("{} · {}", info.level, crate::manuscript::cards::words(info.words))),
                                ),
                        )
                        .child(field(
                            "Synopsis",
                            div()
                                .debug_selector(|| "inspector-section-synopsis".into())
                                .child(Textarea::new(&self.synopsis).small().aria_label("Synopsis")),
                            None,
                            c,
                        ))
                        .child(field(
                            "Author",
                            div()
                                .debug_selector(|| "inspector-section-author".into())
                                .child(Input::new(&self.author).small().aria_label("Author")),
                            None,
                            c,
                        ))
                        .child(self.render_section_threads_field(info, c, cx))
                        .into_any_element(),
                ];
                section_stack(blocks, c)
            }
            Subject::None => div().pt_2().child(Empty::Inspector.render(Room::Section, cx)).into_any_element(),
            Subject::Scene(info) => self.render_scene(info, c, cx),
            Subject::Entity(_) if self.tab==super::InspectorTab::Review=>self.render_review(c,cx),
            Subject::Entity(info) => self.render_entity(info, c, cx),
            Subject::Record(info) => self.render_record(info, c, cx),
            Subject::Finding(info) => self.render_finding(info, c, cx),
        };
        let theme = cx.theme();
        v_flex()
            .id("inspector")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_previous_tab))
            .size_full()
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .child(header)
            .child(
                div().flex_1().min_h_0().child(
                    if self.tab==super::InspectorTab::Review && matches!(subject,Subject::Scene(_)|Subject::Entity(_)) {
                        body
                    } else {
                        v_flex().size_full().px_2().pt_2().pb_3().text_color(c.fg).child(body).overflow_y_scrollbar().into_any_element()
                    },
                ),
            )
    }
}

/// A labelled form field, with a note under it (an error, say).
pub(super) fn field(label: &'static str, control: impl IntoElement, note: Option<(SharedString, Hsla)>, c: Colors) -> Div {
    field_with_tooltip(label, None, control, note, c)
}

/// A labelled form field with an optional tooltip shown from a small info icon
/// beside the label, and a note under the control (an error, say).
pub(super) fn field_with_tooltip(
    label: &'static str,
    tooltip: Option<&'static str>,
    control: impl IntoElement,
    note: Option<(SharedString, Hsla)>,
    c: Colors,
) -> Div {
    let label_row = h_flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(c.muted)
        .child(label)
        .children(tooltip.map(|tip| {
            div()
                .id(SharedString::from(format!("field-tip-{label}")))
                .debug_selector(move || format!("field-tip-{label}"))
                .flex_none()
                .flex()
                .items_center()
                .text_color(c.muted)
                .hover(|s| s.text_color(c.fg))
                .tooltip(crate::keys::tip(tip))
                .child(Icon::new(IconName::Info).xsmall())
        }));
    v_flex()
        .gap_0p5()
        .child(label_row)
        .child(control)
        .children(note.map(|(text, color)| {
            h_flex()
                .gap_1()
                .text_xs()
                .text_color(color)
                .child(Icon::new(IconName::CircleAlert).xsmall())
                .child(div().flex_1().min_w_0().child(text))
        }))
}

pub(super) fn empty_note(text: &'static str, c: Colors) -> AnyElement {
    div().px_1().text_sm().text_color(c.muted).child(text).into_any_element()
}

/// `1234567` → `1,234,567`.
pub(crate) fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
