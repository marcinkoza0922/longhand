//! Drawing the inspector: its collapsible sections, link rows and inline
//! links, form fields, and the `Render` that picks what to show for the
//! subject.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{CONTEXT, Colors, Inspector, InspectorEvent, Section, Subject};
use crate::binder::BinderRef;
use crate::empty_state::{Empty, Room};
use crate::workspace::ToggleInspector;

impl Inspector {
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
        let collapsed = self.collapsed.contains(&section);
        let handle = self.next_stop(cx);
        let chevron = if collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
        let header = h_flex()
            .id((ElementId::from("inspector-section"), section.key()))
            .debug_selector(|| format!("section-{}", section.key()))
            .tooltip(crate::keys::tip(if collapsed { "Show this section" } else { "Hide this section" }))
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
            .children(detail.map(|d| div().flex_none().font_normal().child(d)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.collapsed.remove(&section) {
                    this.collapsed.insert(section);
                }
                cx.notify();
            }));
        v_flex()
            .gap_1()
            .child(header)
            .when(!collapsed, |this| this.child(body(self, cx)))
            .into_any_element()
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
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.next_stop = 0;
        let c = Colors::new(cx);
        let subject = self.subject.clone();
        let body = match &subject {
            Subject::Section(info) => v_flex()
                .gap_3()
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
                        .child(Textarea::new(&self.synopsis).h(px(96.)).aria_label("Synopsis")),
                    None,
                    c,
                ))
                .child(self.render_section_threads_field(info, c, cx))
                .child(self.render_fields(c, cx))
                .into_any_element(),
            Subject::None => div().pt_2().child(Empty::Inspector.render(Room::Section, cx)).into_any_element(),
            Subject::Scene(info) => self.render_scene(info, c, cx),
            Subject::Entity(info) => self.render_entity(info, c, cx),
            Subject::Record(info) => self.render_record(info, c, cx),
            Subject::Finding(info) => self.render_finding(info, c, cx),
        };
        let theme = cx.theme();
        v_flex()
            .id("inspector")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .child(
                h_flex()
                    .flex_none()
                    .pl_3()
                    .pr_1()
                    .py_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(div().flex_1().py_1().child("INSPECTOR"))
                    .child(
                        div().debug_selector(|| "inspector-hide".into()).child(
                            Button::new("inspector-hide")
                                .ghost()
                                .xsmall()
                                .icon(IconName::PanelRightClose)
                                .tooltip(crate::keys::tooltip("Hide inspector", &ToggleInspector, cx))
                                .on_click(|_, window, cx| window.dispatch_action(ToggleInspector.boxed_clone(), cx)),
                        ),
                    ),
            )
            .child(
                div().flex_1().min_h_0().child(
                    v_flex().size_full().px_2().pb_3().text_color(c.fg).child(body).overflow_y_scrollbar(),
                ),
            )
    }
}

/// A labelled form field, with a note under it (an error, say).
pub(super) fn field(label: &'static str, control: impl IntoElement, note: Option<(SharedString, Hsla)>, c: Colors) -> Div {
    v_flex()
        .gap_0p5()
        .child(div().text_xs().text_color(c.muted).child(label))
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
