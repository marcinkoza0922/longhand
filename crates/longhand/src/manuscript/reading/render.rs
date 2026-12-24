//! Drawing the reading page: the sheet, the titles and the paragraphs, in
//! the font and at the width of the editor's text.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, button::Button};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::blocks::{Block, BlockKind};
use super::{CONTEXT, ReadingView, Row};
use crate::editor::{paragraph_spacing, prose_column_width, prose_font, prose_size, style_for};
use crate::manuscript::cards::words;
use crate::story::toolbar::header;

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
            Some(Row::Scene { scene, marker }) => v_flex()
                .children(marker.map(|mark| div().py_4().text_center().child(mark)))
                .child(self.render_scene_title(scene, cx)).into_any_element(),
            Some(Row::Text { scene, block }) => {
                let blocks = self.scenes.get(scene).map(|scene| scene.blocks.clone());
                match blocks.as_ref().and_then(|blocks| blocks.get(block)) {
                    Some(text) => self.render_text(ix, scene, text, cx),
                    None => div().into_any_element(),
                }
            }
            Some(Row::Editor { scene }) => match self.scenes.get(scene) {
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

    /// A scene's title, small and quiet: it isn't in the book.
    fn render_scene_title(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let Some(scene) = self.scenes.get(ix) else { return div().into_any_element() };
        let id = scene.id.clone();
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
                    .child(scene.title.clone())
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

    fn render_text(&self, row: usize, scene: usize, block: &Block, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (size, line_height) = prose_size(cx);
        let gap = if block.tight { px(0.) } else { size * line_height * paragraph_spacing(cx) };
        if block.kind == BlockKind::SceneBreak {
            let ornament = div().text_center().text_color(theme.muted_foreground).child("⁂");
            return ornament.py(size * line_height).into_any_element();
        }
        if !block.draft.is_empty() {
            return self.render_draft(row, scene, block, gap, cx);
        }
        let text = block.styled(cx);
        let layout = text.layout().clone();
        let shown = block.clone();
        div()
            .id(("reading-text", row))
            .debug_selector(move || format!("reading-text-{row}"))
            .w_full()
            .pt(gap)
            .when(block.kind == BlockKind::Quote, |this| this.pl_4().border_l_3().border_color(theme.border))
            .child(text)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let at = layout.index_for_position(event.position()).unwrap_or_else(|nearest| nearest);
                if event.click_count() >= 2 {
                    this.open(scene, shown.source(at), cx);
                } else {
                    this.edit_inline(scene, shown.source(at), window, cx);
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
            .chain(self.styles.iter().filter_map(|(range, kind)| Some((range.clone(), style_for(*kind, cx.theme())?))))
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
            self.schedule_typewriter_center(window, cx);
        }
        let (size, line_height) = prose_size(cx);
        let prose_metrics = (line_height, paragraph_spacing(cx));
        let column = prose_column_width(self.focus_mode, window, cx);
        if self.prose_metrics != prose_metrics || self.column != column {
            self.prose_metrics = prose_metrics;
            self.column = column;
            self.list.remeasure();
        }
        let (empty, muted) = (self.scenes.is_empty(), cx.theme().muted_foreground);
        let page = div()
            .id("reading")
            .debug_selector(|| "reading".into())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(crate::page::backdrop(column, cx))
            .font_family(prose_font(cx))
            .text_size(size)
            .line_height(relative(line_height))
            .child(list(self.list.clone(), cx.processor(Self::render_row)).relative().size_full())
            .when(empty, |this| {
                let action = self.empty_child.clone().map(|(level, name)| {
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
        let theme = cx.theme();
        let read = self.progress().map(|read| format!("{:.0} %", read * 100.));
        let add_child = (!empty).then(|| self.header_child.clone()).flatten().map(|(level, name)| {
            Button::new("reading-header-new")
                .debug_selector(|| "reading-header-new".into())
                .xsmall()
                .outline()
                .label(format!("New {name}"))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(crate::story::StoryEvent::NewChildSection { level: level.clone() });
                }))
        });
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                header(cx)
                    .items_center()
                    .child(Button::new("review-mode").small().label("Review mode")
                        .on_click(|_, window, cx| window.dispatch_action(crate::workspace::review_mode::ReviewMode.boxed_clone(), cx)))
                    .child(div().min_w_0().truncate().text_sm().child(self.title.clone()))
                    .child(div().flex_none().text_xs().text_color(muted).child(words(self.words)))
                    .children(add_child)
                    .child(div().flex_1())
                    .children(read.map(|read| div().flex_none().text_xs().text_color(muted).child(read))),
            )
            .children(toolbar)
            .child(Self::actions(page, cx))
    }
}
