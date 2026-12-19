//! The knowledge matrix's grid: the cells in sight, the character names
//! over the columns and the facts beside the rows, which stay put while
//! the grid scrolls, and the reader's column at the right edge.

use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::{LossyFrom as _, LossyInto as _};
use longhand_core::story::records::KnowledgeState;

use super::view_state::order_key;
use super::{COL_W, Colors, FACT_MAX_W, FACT_MIN_W, HEAD_H, KnowledgeView, ROW_H, Selection, model};
use crate::story::colors::{state_color, state_icon};

impl KnowledgeView {
    /// The columns that scroll: every character but the reader, whose
    /// column stays at the right edge.
    pub(super) fn scrolling_columns(&self) -> usize {
        self.matrix.characters.len() - usize::from(self.has_reader())
    }

    pub(super) fn has_reader(&self) -> bool {
        self.matrix.characters.last().is_some_and(model::Character::is_reader)
    }

    pub(super) fn render_grid(
        &mut self,
        window: &Window,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = self.matrix.facts.len();
        let fact_count = rows;
        let cols = self.scrolling_columns();
        let reader = self.has_reader().then_some(cols);
        let mut viewport = self.grid_scroll.bounds().size;
        if f32::from(viewport.width) <= 0. || f32::from(viewport.height) <= 0. {
            viewport = window.viewport_size();
            if self.scroll_pending {
                // Laid out once, the grid has a size to scroll in.
                window.request_animation_frame();
            }
        } else if self.scroll_pending {
            self.scroll_pending = false;
            self.scroll_to_selection();
        }
        let offset = self.grid_scroll.offset();
        let (ox, oy) = (-f32::from(offset.x), -f32::from(offset.y));
        let visible = |start: f32, view: f32, size: f32, count: usize| {
            let first: usize = (start / size).floor().max(0.).lossy_into();
            let last: usize = ((start + view) / size).ceil().max(0.).lossy_into();
            first.min(count)..last.saturating_add(1).min(count)
        };
        let row_range = visible(oy, f32::from(viewport.height), ROW_H, rows);
        let col_range = visible(ox, f32::from(viewport.width), COL_W, cols);

        // The cells in sight; the reader's beside them, moved along with
        // the grid.
        let mut cells: Vec<AnyElement> = Vec::new();
        for row in row_range.clone() {
            for col in col_range.clone() {
                let (x, y) = (f32::lossy_from(col) * COL_W, f32::lossy_from(row) * ROW_H);
                cells.extend(self.render_cell(row, col, x, y, focused, c, cx));
            }
        }
        let reader_cells: Vec<AnyElement> = match reader {
            Some(col) => row_range
                .clone()
                .filter_map(|row| self.render_cell(row, col, 0., f32::lossy_from(row) * ROW_H - oy, focused, c, cx))
                .collect(),
            None => Vec::new(),
        };
        let body: AnyElement = if self.matrix.characters.is_empty() {
            let fact_id = self.selected_fact().map(|f| f.id.clone());
            let anchor = self.current_step().map(model::anchor_of);
            v_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .items_center()
                .justify_center()
                .gap_2()
                .px_6()
                .child(
                    div()
                        .text_sm()
                        .text_color(c.muted)
                        .child("No characters tracked yet. Add a character to record what they know."),
                )
                .when_some(fact_id, |el, fact| {
                    el.child(
                        Button::new("knowledge-grid-add-character")
                            .debug_selector(|| "knowledge-grid-add-character".into())
                            .outline()
                            .small()
                            .icon(IconName::Plus)
                            .label("Add character…")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(super::StoryEvent::AddCharacterKnowledge {
                                    fact: fact.clone(),
                                    anchor: anchor.clone(),
                                });
                            })),
                    )
                })
                .into_any_element()
        } else {
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .max_w(px(f32::lossy_from(cols) * COL_W))
                .h_full()
                .child(
                    div()
                        .id("knowledge-grid")
                        .debug_selector(|| "knowledge-grid".into())
                        .size_full()
                        .overflow_scroll()
                        .track_scroll(&self.grid_scroll)
                        .child(
                            div()
                                .relative()
                                .w(px(f32::lossy_from(cols) * COL_W))
                                .h(px(f32::lossy_from(rows) * ROW_H))
                                .children(cells),
                        ),
                )
                .scrollbar(&self.grid_scroll, ScrollbarAxis::Both)
                .into_any_element()
        };
        let reader_strip = reader.map(|_| {
            div()
                .id("knowledge-reader")
                .relative()
                .flex_none()
                .w(px(COL_W))
                .h_full()
                .overflow_hidden()
                .border_l_1()
                .border_r_1()
                .border_color(c.border)
                .on_scroll(cx.listener(Self::on_header_wheel))
                .children(reader_cells)
        });

        let headers: Vec<AnyElement> =
            col_range.filter_map(|col| self.render_column_header(col, f32::lossy_from(col) * COL_W - ox, c)).collect();
        let header_row = h_flex()
            .flex_none()
            .w_full()
            .h(px(HEAD_H))
            .bg(c.head)
            .border_b_1()
            .border_color(c.border)
            .child(
                div()
                    .id("knowledge-columns")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .when(cols > 0, |this| this.max_w(px(f32::lossy_from(cols) * COL_W)))
                    .h_full()
                    .overflow_hidden()
                    .on_scroll(cx.listener(Self::on_header_wheel))
                    .children(headers),
            )
            .children(reader.map(|col| {
                div()
                    .relative()
                    .flex_none()
                    .w(px(COL_W))
                    .h_full()
                    .border_l_1()
                    .border_r_1()
                    .border_color(c.border)
                    .children(self.render_column_header(col, 0., c))
            }));

        // Fact headers, moved along with the grid.
        let facts: Vec<AnyElement> =
            row_range.filter_map(|row| self.render_fact_header(row, oy, focused, c, cx)).collect();
        let fact_strip = div()
            .id("knowledge-facts")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::on_header_wheel))
            .children(facts);
        let corner = h_flex()
            .flex_none()
            .w_full()
            .h(px(HEAD_H))
            .pl_3()
            .pr_2()
            .gap_2()
            .bg(c.head)
            .border_b_1()
            .border_color(c.border)
            .text_xs()
            .text_color(c.muted)
            .child(div().font_semibold().child("FACT"))
            .child(div().flex_1().child(fact_count.to_string()));

        h_flex()
            .size_full()
            .items_start()
            .overflow_hidden()
            .child(
                v_flex()
                    .flex_none()
                    .h_full()
                    .w(relative(0.36))
                    .min_w(px(FACT_MIN_W))
                    .max_w(px(FACT_MAX_W))
                    .border_r_1()
                    .border_color(c.border)
                    .child(corner)
                    .child(fact_strip),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(header_row)
                    .child(h_flex().flex_1().min_h_0().w_full().items_start().child(body).children(reader_strip)),
            )
            .into_any_element()
    }

    /// A cell at `x`, `y` in its strip; `None` past the last row or column.
    #[expect(clippy::too_many_arguments, reason = "a render helper: colors and the GPUI context take two of the slots")]
    fn render_cell(
        &self,
        row: usize,
        col: usize,
        x: f32,
        y: f32,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let fact_ix = row;
        let (order, step) = (self.order, self.step);
        let knowledge = &self.matrix.order(order).knowledge;
        let fact = self.matrix.facts.get(fact_ix)?;
        let character = self.matrix.characters.get(col)?;
        let cell = self.matrix.cell(order, fact_ix, col, step);
        let tracked = fact.states.iter().any(|s| s.who == character.who);
        let irony = self.matrix.irony(order, fact_ix, col, step);
        let here = cell.change.is_some_and(|i| knowledge.change_step(&fact.id, &character.who, i) == Some(step));
        let selected = self.selection.row == row && self.selection.col == Some(col);
        let color = state_color(cell.state, cx);
        let unaware = cell.state == KnowledgeState::Unaware;
        let mut tip = match tracked {
            true => format!("{}: {}", character.name, cell.state.label()),
            false => format!("{}: no states for this fact (unaware)", character.name),
        };
        if here {
            tip.push_str(", from this step");
        }
        if irony {
            tip.push_str(&format!("\nThe reader knows more than {} does.", character.name));
        }
        if cell.unplaced > 0 {
            let changes = if cell.unplaced == 1 { "change" } else { "changes" };
            tip.push_str(&format!("\n{} {changes} can't be placed in {} order.", cell.unplaced, order_key(order)));
        }
        let menu = (selected && self.menu.is_some()).then(|| self.render_menu(c, cx));
        let cols = self.matrix.characters.len();
        let element = div()
            .id(("knowledge-cell", row * cols + col))
            .debug_selector(move || format!("knowledge-cell-{row}-{col}"))
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(COL_W))
            .h(px(ROW_H))
            .border_r_1()
            .border_b_1()
            .border_color(c.grid)
            .when(!unaware, |this| this.bg(color.opacity(if here { 0.24 } else { 0.1 })))
            .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
            .when(selected, |this| this.bg(c.selected))
            .child(
                h_flex()
                    .size_full()
                    .justify_center()
                    .gap_1()
                    .text_color(color)
                    .when(!tracked, |this| this.opacity(0.35))
                    .child(div().text_sm().child(state_icon(cell.state)))
                    .when(!unaware, |this| {
                        this.child(
                            div()
                                .text_xs()
                                .truncate()
                                .when(here, |this| this.font_semibold())
                                .child(short_label(cell.state)),
                        )
                    }),
            )
            .when(irony, |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("knowledge-irony-{row}-{col}"))
                        .absolute()
                        .inset(px(3.))
                        .rounded_sm()
                        .border_1()
                        .border_dashed()
                        .border_color(c.irony),
                )
            })
            .when(cell.unplaced > 0, |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("knowledge-unplaced-{row}-{col}"))
                        .absolute()
                        .top(px(2.))
                        .right(px(3.))
                        .text_color(c.warning)
                        .child(Icon::new(IconName::TriangleAlert).xsmall()),
                )
            })
            .when(selected, |this| {
                this.child(div().absolute().inset_0().border_2().border_color(if focused {
                    c.selected_border
                } else {
                    c.muted
                }))
            })
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus(window, cx);
                this.select(Selection { row, col: Some(col) }, cx);
                if event.click_count() >= 2 {
                    this.open_menu(cx);
                }
            }))
            .children(menu)
            .into_any_element();
        Some(element)
    }

    /// A character's name over their column, at `x` in its strip; `None`
    /// past the last column.
    fn render_column_header(&self, col: usize, x: f32, c: Colors) -> Option<AnyElement> {
        let character = self.matrix.characters.get(col)?;
        let crossed = self.selection.col == Some(col);
        let tip = if character.is_reader() {
            "The reader: what the story has told them so far. A character's cell is outlined where the reader knows \
             more than they do."
                .to_owned()
        } else if character.missing {
            format!("{}: there's no entry with this ID.", character.who)
        } else {
            character.name.clone()
        };
        let header = h_flex()
            .id(("knowledge-column", col))
            .absolute()
            .left(px(x))
            .top_0()
            .w(px(COL_W))
            .h(px(HEAD_H))
            .px_1p5()
            .gap_1()
            .justify_center()
            .border_r_1()
            .border_color(c.grid)
            .when(crossed, |this| this.bg(c.cross))
            .text_xs()
            .font_semibold()
            .when(character.is_reader(), |this| this.child(Icon::new(IconName::Eye).xsmall().text_color(c.muted)))
            .when(character.missing, |this| {
                this.child(Icon::new(IconName::TriangleAlert).xsmall().text_color(c.warning))
            })
            .child(div().min_w_0().truncate().child(character.name.clone()))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .into_any_element();
        Some(header)
    }

    /// A fact's statement and truth at the left of its row; `None` past the
    /// last row.
    fn render_fact_header(
        &self,
        row: usize,
        oy: f32,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let fact = self.matrix.facts.get(row)?;
        let subject = self.matrix.subjects.get(row).and_then(Option::as_deref);
        let selected = self.selection.row == row && self.selection.col.is_none();
        let crossed = self.selection.row == row;
        let statement = fact.statement.clone();
        let mut tip = statement.clone();
        if let Some(sub) = subject {
            tip.push_str(&format!("\nAbout: {sub}"));
        } else {
            tip.push_str("\nUnlinked — not attached to any Codex entry.");
        }
        if !fact.truth {
            tip.push_str("\nNot true in the story.");
        }
        let header = h_flex()
            .id(("knowledge-fact", row))
            .debug_selector(move || format!("knowledge-fact-{row}"))
            .absolute()
            .left_0()
            .right_0()
            .top(px(f32::lossy_from(row) * ROW_H - oy))
            .h(px(ROW_H))
            .pl(px(12.))
            .pr_2()
            .gap_2()
            .border_b_1()
            .border_color(c.grid)
            .when(crossed && !selected, |this| this.bg(c.cross))
            .when(selected, |this| {
                this.bg(c.selected).border_2().border_color(if focused { c.selected_border } else { c.muted })
            })
            .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
            .cursor_pointer()
            .child(div().flex_1().min_w_0().truncate().text_sm().child(statement))
            .when(subject.is_none(), |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(c.warning.opacity(0.6))
                        .text_size(px(10.))
                        .text_color(c.warning)
                        .child("Unlinked"),
                )
            })
            .when(!fact.truth, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(c.danger.opacity(0.6))
                        .text_size(px(10.))
                        .text_color(c.danger)
                        .child("FALSE"),
                )
            })
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus(window, cx);
                this.select(Selection { row, col: None }, cx);
                if event.click_count() >= 2 {
                    this.open_fact(cx);
                }
            }))
            .into_any_element();
        Some(header)
    }
}

/// A state's compact name as a grid cell shows it.
fn short_label(state: KnowledgeState) -> &'static str {
    match state {
        KnowledgeState::Unaware => "unaware",
        KnowledgeState::Suspects => "suspects",
        KnowledgeState::Knows => "knows",
        KnowledgeState::BelievesFalse => "mistaken",
        KnowledgeState::Forgot => "forgot",
    }
}
