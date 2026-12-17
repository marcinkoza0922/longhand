//! Drawing the outline: the header with the columns' titles, the chapters'
//! headings and a row of cells per scene.

use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::model::{Heading, Line, SceneRow, When};
use super::{CONTEXT, Column, OutlineView};
use crate::binder::{BinderRef, ManuscriptView};
use crate::manuscript::FIELD_CONTEXT;
use crate::manuscript::cards::{thousands_of, thread_dots, words};
use crate::manuscript::controls;
use crate::story::StoryEvent;
use crate::view_switcher::view_title;

const ROW_H: f32 = 30.;

/// How wide a column is: so many pixels, or a share of what is left.
enum Width {
    Fixed(f32),
    Share(f32),
}

impl OutlineView {
    fn width(&self, column: Column) -> Width {
        if let Some(width) = self.widths.get(column.key(&self.manuscript)) {
            return Width::Fixed(f32::from(*width));
        }
        match column {
            Column::Title => Width::Share(3.),
            Column::Synopsis => Width::Share(5.),
            Column::Status
            | Column::Pov
            | Column::Goal
            | Column::Words
            | Column::Time
            | Column::Threads
            | Column::Custom(_) => Width::Fixed(f32::from(column.initial_width())),
        }
    }

    fn cell(&self, column: Column) -> Div {
        let mut cell = h_flex().min_h(px(ROW_H - 1.)).min_w_0().px_2().overflow_hidden();
        match self.width(column) {
            Width::Fixed(w) => cell.flex_none().w(px(w)),
            Width::Share(share) => {
                let style = cell.style();
                style.flex_grow = Some(share);
                style.flex_shrink = Some(1.);
                cell.flex_basis(px(0.))
            }
        }
        .when(matches!(column, Column::Goal | Column::Words), |this| this.justify_end())
    }

    /// Shrink the scrolling area along with the visible columns. Leave room
    /// for the title and synopsis in the same proportions as their cells.
    fn min_width(&self) -> Pixels {
        let columns: f32 = self
            .columns()
            .map(|c| match self.width(c) {
                Width::Fixed(w) => w,
                Width::Share(share) => share * 36.,
            })
            .sum();
        px(columns + 16.)
    }

    fn render_titles(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover, fg) = (theme.muted_foreground, theme.list_hover, theme.foreground);
        h_flex()
            .flex_none()
            .w_full()
            .h(px(ROW_H))
            .px_2()
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(muted)
            .children(self.columns().map(|column| {
                let sort = self.sort.filter(|sort| sort.column == column);
                let key = column.key(&self.manuscript);
                let label = column.label(&self.manuscript);
                self.cell(column)
                    .id(SharedString::from(key.to_owned()))
                    .debug_selector(move || format!("outline-sort-{key}"))
                    .gap_1()
                    .cursor_pointer()
                    .hover(|s| s.bg(hover))
                    .when(sort.is_some(), |this| this.text_color(fg).font_medium())
                    .child(div().min_w_0().truncate().child(label.to_owned()))
                    .children(sort.map(|sort| {
                        Icon::new(if sort.descending { IconName::ArrowDown } else { IconName::ArrowUp }).xsmall()
                    }))
                    .tooltip(crate::keys::tip(match sort {
                        None => format!("Sort by {}", label.to_lowercase()),
                        Some(sort) if !sort.descending => "Sort the other way".to_owned(),
                        Some(_) => "Back to the manuscript's order".to_owned(),
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.sort_by(column, cx);
                    }))
            }))
            .into_any_element()
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(ix).cloned() {
            Some(Line::Heading(heading)) => v_flex()
                .w_full()
                .child(render_heading(ix, &heading, cx))
                .children(controls::details(&heading, cx))
                .into_any_element(),
            Some(Line::Gap(gap)) => controls::gap(gap, cx).into_any_element(),
            Some(Line::Scene(scene)) => match self.manuscript.scenes.get(scene).cloned() {
                Some(scene) => self.render_scene(&scene, self.focus.is_focused(window), cx),
                None => div().into_any_element(),
            },
            None => div().into_any_element(),
        }
    }

    fn render_scene(&self, scene: &SceneRow, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let selected = self.selected.as_ref() == Some(scene.id());
        let (border, hover, active, ring) = (theme.border, theme.list_hover, theme.list_active, theme.primary);
        let id = scene.id().clone();
        h_flex()
            .id(SharedString::from(format!("outline-{id}")))
            .debug_selector(|| format!("outline-{id}"))
            .w_full()
            .min_h(px(ROW_H))
            .px_2()
            .border_b_1()
            .border_color(border.opacity(0.5))
            .text_sm()
            .when(self.manuscript.planning.highlighted.contains(scene.id()), |row| {
                row.bg(ring.opacity(0.13)).border_l_2().border_color(ring)
            })
            .when(selected, |this| this.bg(active))
            .when(!selected, |this| this.hover(|s| s.bg(hover)))
            .children(self.columns().map(|column| {
                let id = scene.id().clone();
                let here = selected && self.column == column;
                let editing = self.editing.as_ref().filter(|e| here && e.scene == id && e.column == column);
                let key = column.key(&self.manuscript);
                self.cell(column)
                    .id(SharedString::from(format!("{id}-{key}")))
                    .debug_selector({
                        let id = id.clone();
                        move || format!("outline-{id}-{key}")
                    })
                    .border_1()
                    .border_color(if here && focused { ring } else { transparent_black() })
                    .rounded_sm()
                    .cursor_pointer()
                    .child(match editing {
                        Some(editing) => div()
                            .w_full()
                            .key_context(FIELD_CONTEXT)
                            .child(
                                Input::new(&editing.input)
                                    .small()
                                    .aria_label(column.label(&self.manuscript).to_owned()),
                            )
                            .into_any_element(),
                        None => self.render_cell(scene, column, cx),
                    })
                    .when(editing.is_none(), |this| {
                        this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            this.focus.focus(window, cx);
                            let was_here = this.selected.as_ref() == Some(&id) && this.column == column;
                            this.select(Some(id.clone()), cx);
                            this.column = column;
                            let twice = event.click_count() == 2;
                            match column {
                                Column::Title | Column::Words if twice => this.open(cx),
                                Column::Title | Column::Words => {}
                                Column::Status
                                | Column::Pov
                                | Column::Synopsis
                                | Column::Goal
                                | Column::Time
                                | Column::Custom(_)
                                | Column::Threads => {
                                    if was_here || twice {
                                        this.edit_cell(window, cx);
                                    }
                                }
                            }
                        }))
                    })
            }))
            .into_any_element()
    }

    fn render_cell(&self, scene: &SceneRow, column: Column, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let key = column.key(&self.manuscript);
        let wrap = self.wrapped.iter().any(|k| k == key);
        let text = |text: String| div().min_w_0().when(!wrap, |cell| cell.truncate()).child(text);
        match column {
            Column::Title => h_flex()
                .min_w_0()
                .gap_2()
                .items_baseline()
                .child(text(scene.label.clone()).font_medium())
                // Sorted, it isn't under its chapter.
                .when(self.sort.is_some(), |this| {
                    this.child(
                        text(scene.chapter.clone())
                            .text_xs()
                            .text_color(muted)
                            .id(SharedString::from(format!("chapter-{}", scene.id())))
                            .debug_selector(|| format!("outline-chapter-{}", scene.id()))
                            .when_some(scene.section.clone(), |chapter, id| {
                                chapter
                                    .cursor_pointer()
                                    .hover(|s| s.underline())
                                    .tooltip(crate::keys::tip(format!("Open {}", scene.chapter)))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.stop_propagation();
                                        cx.emit(StoryEvent::Open(BinderRef::Section(id.clone())));
                                    }))
                            }),
                    )
                })
                .into_any_element(),
            Column::Status => text(scene.meta.status.label().to_owned()).into_any_element(),
            Column::Pov => text(scene.pov.clone().unwrap_or_default()).into_any_element(),
            Column::Synopsis => text(scene.meta.synopsis.replace('\n', " ")).text_color(muted).into_any_element(),
            Column::Goal => text(scene.meta.goal_words.map(thousands_of).unwrap_or_default()).into_any_element(),
            Column::Words => text(crate::inspector::thousands(scene.words)).into_any_element(),
            Column::Time => match &scene.when {
                When::Undated => div().into_any_element(),
                When::Own(when, _) => text(when.clone()).into_any_element(),
                When::FromEvents(when, _) => text(when.clone()).text_color(muted).into_any_element(),
                When::Wrong(why) => text(why.clone()).text_color(danger).into_any_element(),
            },
            Column::Threads => thread_dots(scene.id(), &scene.threads, cx),
            Column::Custom(_) => {
                let display = scene
                    .answers
                    .get(key)
                    .and_then(Option::as_ref)
                    .map_or_else(|| "—".to_owned(), |answer| answer.display.clone());
                text(if wrap { display.clone() } else { display.replace('\n', " ") })
                    .id(SharedString::from(format!("value-{}-{key}", scene.id())))
                    .tooltip(crate::keys::tip(display))
                    .into_any_element()
            }
        }
    }
}

/// A part's or a chapter's title, which opens it to read.
fn render_heading(ix: usize, heading: &Heading, cx: &mut Context<OutlineView>) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let top = heading.depth == 0 && !heading.holds_scenes;
    h_flex()
        .w_full()
        .px_4()
        .pt_3()
        .pb_1()
        .gap_3()
        .items_baseline()
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .id(("outline-heading", ix))
                .debug_selector(|| format!("outline-heading-{}", heading.title))
                .min_w_0()
                .truncate()
                .font_semibold()
                .map(|this| if top { this.text_base() } else { this.text_sm() })
                .child(heading.title.clone())
                .when_some(heading.section.clone(), |this, section| {
                    this.cursor_pointer()
                        .hover(|s| s.underline())
                        .tooltip(crate::keys::tip("Read it as one page"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(StoryEvent::Open(BinderRef::Section(section.clone())));
                        }))
                }),
        )
        .child(div().flex_none().text_xs().text_color(muted).child(words(heading.words)))
        .into_any_element()
}

impl Render for OutlineView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self.editing.as_ref().and_then(|editing| editing.error.clone());
        let table = div()
            .id("outline")
            .debug_selector(|| "outline".into())
            .track_focus(&self.focus)
            .when(self.editing.is_none(), |this| this.key_context(CONTEXT))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_x_scroll()
            .child(
                v_flex().size_full().min_w(self.min_width()).child(self.render_titles(cx)).child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(list(self.list.clone(), cx.processor(Self::render_row)).size_full())
                        .vertical_scrollbar(&self.list),
                ),
            );
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(controls::header(
                view_title(self.switcher.as_ref(), ManuscriptView::Outline),
                &self.manuscript,
                None,
                self.legend,
                &self.focus,
                cx,
            ))
            .children(error.map(|why| div().px_3().truncate().text_xs().text_color(cx.theme().danger).child(why)))
            .child(Self::actions(table, cx))
    }
}
