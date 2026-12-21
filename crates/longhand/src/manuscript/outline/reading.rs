//! The reading outline. A heading locates the rows below it. Only rows at
//! the chosen level show text and a length relative to their peers.

use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;

use super::{Column, ItemRef, Line, OutlineView};
use crate::manuscript::cards::words;
use crate::manuscript::controls;
use crate::manuscript::overview::Body;

impl OutlineView {
    pub(super) fn reading_row(&self, ix: usize, focused: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let book = &self.manuscript;
        let (target, title, number, synopsis, content, count, section, heading) = match self.rows.get(ix)? {
            Line::Section(index) => {
                let s = book.sections.get(*index)?;
                let heading = self.overview.level(book) != Some(&s.level);
                (
                    ItemRef::Section(s.id.clone()),
                    &s.title,
                    s.number,
                    &s.synopsis,
                    self.overview.section(book, s),
                    s.words,
                    Some(s),
                    heading,
                )
            }
            Line::Scene(index) => {
                let s = book.scenes.get(*index)?;
                (
                    ItemRef::Scene(s.id().clone()),
                    &s.label,
                    s.index_in_section,
                    &s.meta.synopsis,
                    self.overview.scene(book, s),
                    s.words,
                    None,
                    false,
                )
            }
            Line::Unplaced(_) | Line::Gap(_) => return None,
        };
        let (key, id) = match &target {
            ItemRef::Section(id) => (format!("section-{id}"), id),
            ItemRef::Scene(id) => (id.to_string(), id),
        };
        let selected = self.selected.as_ref() == Some(&target);
        let editing = self.editing.as_ref().filter(|e| e.target == target);
        let narrow = self.viewport < px(520.);
        let compact = matches!(content, Body::Titles);
        let group = SharedString::from(format!("reading-{key}"));
        let theme = cx.theme();
        let (muted, hover, active, border, primary, tint) =
            (theme.muted_foreground, theme.list_hover, theme.list_active, theme.border, theme.primary, theme.muted);
        let marker = if heading && !book.planning.filters.active() {
            let folded = self.is_collapsed(id);
            let id = id.clone();
            div()
                .id(SharedString::from(format!("outline-toggle-{id}")))
                .debug_selector(|| format!("outline-toggle-{id}"))
                .cursor_pointer()
                .child(Icon::new(if folded { IconName::ChevronRight } else { IconName::ChevronDown }).xsmall())
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus.focus(window, cx);
                    this.toggle_collapsed(&id, cx);
                }))
                .into_any_element()
        } else {
            div().child(number.to_string()).into_any_element()
        };
        let title_el = if let Some(e) = editing.filter(|e| e.column == Column::Title) {
            e.render("Title", cx)
        } else {
            let title = div()
                .w_full()
                .font_weight(FontWeight::BOLD)
                .when(!compact, |d| d.text_base())
                .debug_selector(|| format!("outline-heading-{title}"))
                .child(title.clone());
            self.reading_text(&target, Column::Title, &key, title, cx)
        };
        let text = if let Some(e) = editing.filter(|e| e.column == Column::Synopsis) {
            Some(e.render("Synopsis", cx))
        } else if heading || compact {
            None
        } else if matches!(content, Body::Synopsis) {
            let empty = synopsis.is_empty();
            let body = div()
                .w_full()
                .text_color(cx.theme().foreground.opacity(0.85))
                .line_height(relative(1.4))
                .when(empty, |d| d.text_color(muted).italic())
                .child(if empty { "Add a synopsis…".to_owned() } else { synopsis.clone() });
            Some(self.reading_text(&target, Column::Synopsis, &key, body, cx))
        } else {
            Some(content.render(id, cx))
        };
        let item = target.clone();
        let click = move |this: &mut Self, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>| {
            this.focus.focus(window, cx);
            this.column = Column::Title;
            this.select(Some(item.clone()), cx);
            if event.click_count() == 2 {
                this.open(cx);
            }
        };
        let summary = section.map(|s| s.child_summary.clone());
        let ratio = f32::lossy_from(count) / f32::lossy_from(self.longest.max(1));
        let stats = v_flex()
            .flex_none()
            .items_end()
            .gap_1()
            .text_xs()
            .text_color(muted)
            .child(words(count))
            .when(!heading && !compact && self.longest > 0, |d| {
                d.child(
                    div()
                        .w_20()
                        .h(px(3.))
                        .rounded_full()
                        .bg(border.opacity(0.5))
                        .child(div().h_full().rounded_full().w(relative(ratio)).bg(primary.opacity(0.52))),
                )
            })
            .when(!compact && !heading, |d| d.children(summary));
        let delete_id = match &target {
            ItemRef::Section(_) => key.clone(),
            ItemRef::Scene(_) => format!("scene-{key}"),
        };
        let actions = h_flex()
            .flex_none()
            .gap_0p5()
            .when(!selected, |r| r.invisible().group_hover(group.clone(), |s| s.visible()))
            .when_some(section, |r, s| {
                r.children(controls::section_add_button(&s.id, &s.child_levels, cx))
                    .child(controls::drill_button(&s.id, &s.title, cx))
            })
            .child(controls::delete_button(&delete_id, format!("Delete {title}"), target.to_binder(), cx));
        Some(
            h_flex()
                .id(SharedString::from(format!("outline-{key}")))
                .debug_selector(move || format!("outline-{key}"))
                .w_full()
                .group(group)
                .items_start()
                .text_sm()
                .gap_3()
                .pr_4()
                .map(|d| {
                    if heading {
                        d.bg(tint.opacity(0.42)).py_1p5()
                    } else if compact {
                        d.py_1()
                    } else {
                        d.py_1p5()
                    }
                })
                .border_l_2()
                .border_color(if selected && focused { primary } else { transparent_black() })
                .map(|d| if selected { d.bg(active.opacity(0.68)) } else { d.hover(move |s| s.bg(hover)) })
                .child(
                    div()
                        .flex_none()
                        .w_9()
                        .flex()
                        .justify_end()
                        .text_right()
                        .text_xs()
                        .pt_0p5()
                        .text_color(muted)
                        .child(marker),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex().w_full().items_start().child(div().min_w_0().flex_1().child(title_el)).child(actions),
                        )
                        .children(text)
                        .when(narrow, |d| d.child(div().text_xs().text_color(muted).child(words(count)))),
                )
                .when(!narrow, |d| d.child(div().flex_none().w(rems(7.)).pt_0p5().child(stats)))
                .on_click(cx.listener(click))
                .into_any_element(),
        )
    }

    fn reading_text(&self, target: &ItemRef, column: Column, key: &str, text: Div, cx: &mut Context<Self>) -> AnyElement {
        let item = target.clone();
        let selector = format!("outline-{key}-{}", column.key(&self.manuscript));
        let active = self.selected.as_ref() == Some(target) && self.column == column;
        text.id(SharedString::from(selector.clone()))
            .when(active && column == Column::Synopsis, |d| d.bg(cx.theme().list_active).rounded_sm())
            .debug_selector(move || selector.clone())
            .cursor_text()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                let already = this.selected.as_ref() == Some(&item) && this.column == column;
                this.focus.focus(window, cx);
                this.column = column;
                this.select(Some(item.clone()), cx);
                if event.click_count() == 2 {
                    this.open(cx);
                } else if already {
                    this.edit_cell(window, cx);
                }
            }))
            .into_any_element()
    }
}
