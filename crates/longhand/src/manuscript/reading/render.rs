//! Drawing the combined Draft page. Titles and paragraphs share the
//! editor's text width and font.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, button::Button};
use gpui_kit::component::{StyledExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::blocks::{Block, BlockKind};
use super::{CONTEXT, ReadingView, Row};
use crate::editor::{paragraph_spacing, prose_column_width, prose_font, prose_size, style_for};

/// As wide as the editor's, each side of the text.
const PADDING: f32 = crate::editor::TEXT_PADDING;

impl ReadingView {
    fn render_row(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let is_editor = matches!(self.rows.get(ix), Some(Row::Editor { .. }));
        let row = match self.rows.get(ix).cloned() {
            Some(Row::Section { title, depth, style }) => {
                let label = div().debug_selector(|| format!("reading-section-{title}"));
                let size = prose_size(cx).0;
                let size = if depth == 0 { size * 1.7 } else { size * 1.35 };
                if title.trim().is_empty() {
                    div().pt_8().into_any_element()
                } else if let Some(p) = style {
                    use crate::editor::draft;
                    let text = StyledText::new(title.clone()).with_highlights([(0..title.len(), draft::highlight(&p, cx))]);
                    let styled = label.font_family(draft::face(&p, cx).0)
                        .text_size(p.number("size").map_or(size, |n| px(n * draft::point(cx))))
                        .line_height(relative(p.number("line").unwrap_or(1.3)))
                        .pt(px(p.number("above").unwrap_or_default() * draft::point(cx)))
                        .pb(px(p.number("below").unwrap_or_default() * draft::point(cx)))
                        .child(text);
                    let styled = match p.get("align") {
                        Some("left" | "justify") => styled.text_left(),
                        Some("right") => styled.text_right(),
                        _ => styled.text_center(),
                    };
                    div().pt_8().pb_4().child(styled).into_any_element()
                } else {
                    label.text_size(size).font_semibold().pt_8().pb_4().text_center().child(title).into_any_element()
                }
            }
            Some(Row::DocumentTitle { document, marker }) => v_flex()
                .children(marker.map(|mark| div().py_4().text_center().child(mark)))
                .child(self.render_document_title(document, cx)).into_any_element(),
            Some(Row::Text { document, block }) => {
                let blocks = self.documents.get(document).map(|document| document.blocks.clone());
                match blocks.as_ref().and_then(|blocks| blocks.get(block)) {
                    Some(text) => self.render_text(ix, document, text, cx),
                    None => div().into_any_element(),
                }
            }
            Some(Row::Editor { document }) => match self.documents.get(document) {
                Some(entry) => {
                    let id = entry.id.clone();
                    match &entry.editor {
                        Some(editor) => div()
                            .debug_selector(move || format!("reading-editor-{id}"))
                            .w_full()
                            .child(editor.clone())
                            .into_any_element(),
                        None => div().into_any_element(),
                    }
                }
                None => div().into_any_element(),
            },
            None => div().into_any_element(),
        };
        // The column, centred on the sheet. Inline editors supply their own
        // TEXT_PADDING so their text aligns with rendered paragraphs.
        let is_last = ix + 1 == self.rows.len();
        let bottom_pad = if is_last { self.typewriter_pad.unwrap_or(px(0.)) } else { px(0.) };
        let col = div()
            .w_full()
            .max_w(self.column)
            .when(!is_editor, |d| d.px(px(PADDING)))
            .when(bottom_pad > px(0.), |d| d.pb(bottom_pad))
            .child(row);
        div().w_full().flex().justify_center().child(col).into_any_element()
    }

    /// A quiet working title, separate from the book's headings.
    fn render_document_title(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::document::theme(cx);
        let Some(document) = self.documents.get(ix) else { return div().into_any_element() };
        let id = document.id.clone();
        div()
            .pb_3()
            .flex()
            .justify_center()
            .font_family(theme.font_family.clone())
            .text_sm()
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .id(("reading-scene", ix))
                    .debug_selector(move || format!("reading-scene-{id}"))
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .tooltip(crate::keys::tip("Click to edit here; double-click to open on its own"))
                    .child(document.title.clone())
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        if event.click_count() >= 2 {
                            this.open(ix, 0, cx);
                        } else {
                            this.edit_inline(ix, 0, window, cx);
                        }
                    })),
            )
            .into_any_element()
    }

    fn render_text(&self, row: usize, document: usize, block: &Block, cx: &mut Context<Self>) -> AnyElement {
        let theme = crate::theme::document::theme(cx);
        let (size, line_height) = prose_size(cx);
        let gap = if block.tight { px(0.) } else { size * line_height * paragraph_spacing(cx) };
        if block.kind == BlockKind::SceneBreak {
            let ornament = div().text_center().text_color(theme.muted_foreground).child("⁂");
            return ornament.py(size * line_height).into_any_element();
        }
        if !block.draft.is_empty() {
            return self.render_draft(row, document, block, gap, cx);
        }
        let text = block.styled(cx);
        let layout = text.layout().clone();
        let measure = self.text_rows.clone();
        let metrics = layout.clone();
        let shown = block.clone();
        div()
            .debug_selector(move || format!("reading-text-{row}"))
            .w_full()
            .pt(gap)
            .when(block.kind == BlockKind::Quote, |this| this.pl_4().border_l_3().border_color(theme.border))
            .child(text)
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(text) = bounds.first() {
                    measure.paragraph(row, *text, metrics.line_height());
                }
            })
            .id(("reading-text", row))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let at = layout.index_for_position(event.position()).unwrap_or_else(|nearest| nearest);
                if event.click_count() >= 2 {
                    this.open(document, shown.source(at), cx);
                } else {
                    this.edit_inline(document, shown.source(at), window, cx);
                }
            }))
            .into_any_element()
    }
}

impl Block {
    pub(crate) fn styled(&self, cx: &App) -> StyledText {
        let highlights = self
            .draft
            .iter()
            .map(|(r, p)| (r.clone(), crate::editor::draft::highlight(p, cx)))
            .chain(self.styles.iter().filter_map(|(range, kind)| Some((range.clone(), style_for(*kind, crate::theme::document::theme(cx))?))))
            .collect();
        StyledText::new(self.text.clone()).with_highlights(combine(highlights))
    }
}

/// Styles that overlap, as bold in italics does, as ones that don't.
fn combine(styles: Vec<(std::ops::Range<usize>, HighlightStyle)>) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let mut edges: Vec<usize> = styles.iter().flat_map(|(range, _)| [range.start, range.end]).collect();
    edges.sort_unstable();
    edges.dedup();
    let pieces = edges.iter().zip(edges.iter().skip(1));
    pieces
        .filter_map(|(start, end)| {
            let over = styles.iter().filter(|(range, _)| range.start <= *start && *end <= range.end);
            let style = over.map(|(_, style)| *style).reduce(HighlightStyle::highlight)?;
            Some((*start..*end, style))
        })
        .collect()
}

impl Render for ReadingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.text_rows.clear();
        let typewriter_on = crate::editor::typewriter::enabled(cx);
        let became_typewriter = typewriter_on && self.typewriter_pad.is_none();
        let next_pad = typewriter_on.then(|| px((self.list.viewport_bounds().size.height.as_f32() * 0.5).max(0.)));
        let pad_changed = match (self.typewriter_pad, next_pad) {
            (Some(a), Some(b)) => (a - b).abs() > px(0.5),
            (None, None) => false,
            (Some(_), None) | (None, Some(_)) => true,
        };
        if pad_changed {
            self.typewriter_pad = next_pad;
            self.list.remeasure();
        }
        if became_typewriter {
            self.schedule_caret_reveal(window, cx);
        }
        let (size, line_height) = prose_size(cx);
        let prose_metrics = (line_height, paragraph_spacing(cx));
        let column = prose_column_width(self.focus_mode, window, cx);
        if self.prose_metrics != prose_metrics || self.column != column {
            self.prose_metrics = prose_metrics;
            self.column = column;
            self.list.remeasure();
        }
        let (empty, muted) = (self.documents.is_empty(), crate::theme::document::theme(cx).muted_foreground);
        let view = cx.weak_entity();
        let page = div()
            .on_children_prepainted(move |_, _, cx| Self::track_current_document(&view, cx))
            .id("reading")
            .debug_selector(|| "reading".into())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(crate::page::writing_page(column, cx))
            .text_color(crate::theme::document::theme(cx).foreground)
            .font_family(prose_font(cx))
            .text_size(size)
            .line_height(relative(line_height))
            .child(list(self.list.clone(), cx.processor(Self::render_row)).relative().size_full())
            .when(empty, |this| {
                let action = self.new_child.clone().map(|(level, name)| {
                    Button::new("reading-empty-new")
                        .debug_selector(|| "reading-empty-new".into())
                        .small()
                        .label(format!("New {name}"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(crate::story::StoryEvent::NewChildSection { level: level.clone() });
                        }))
                });
                this.child(
                    v_flex()
                        .absolute()
                        .inset_0()
                        .pt_20()
                        .items_center()
                        .gap_3()
                        .child(div().text_color(muted).child("Nothing written here yet."))
                        .children(action),
                )
            })
            .vertical_scrollbar(&self.list);
        let toolbar = (!self.focus_mode)
            .then(|| self.toolbar_editor())
            .flatten()
            .map(|editor| editor.update(cx, |ed, cx| ed.toolbar(window, cx)));
        let theme = crate::theme::document::theme(cx);
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .children(toolbar)
            .child(Self::actions(page, cx))
    }
}
