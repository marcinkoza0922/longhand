//! Drawing the reading page: the sheet, the titles and the paragraphs, in
//! the font and at the width of the editor's text.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, button::Button};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::blocks::{Block, BlockKind};
use super::{CONTEXT, ReadingView, Row};
use crate::binder::ManuscriptView;
use crate::editor::{paragraph_spacing, prose_column_width, prose_font, prose_size, style_for};
use crate::manuscript::cards::words;
use crate::story::toolbar::header;
use crate::view_switcher::view_title;

/// As wide as the editor's, each side of the text.
const PADDING: f32 = crate::editor::TEXT_PADDING;

impl ReadingView {
    fn render_row(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
            None => div().into_any_element(),
        };
        // The column, centred on the sheet.
        div()
            .w_full()
            .flex()
            .justify_center()
            .child(div().w_full().max_w(self.column).px(px(PADDING)).child(row))
            .into_any_element()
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
                    .tooltip(crate::keys::tip("Edit this scene in Read"))
                    .child(scene.title.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.open(ix, 0, cx))),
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
                this.focus.focus(window, cx);
                if event.click_count() == 2 {
                    let at = layout.index_for_position(event.position()).unwrap_or_else(|nearest| nearest);
                    this.open(scene, shown.source(at), cx);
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
        let spacing = crate::ui_state::Spacing::get(cx);
        let column = prose_column_width(self.focus_mode, window, cx);
        if self.spacing != spacing || self.column != column {
            self.spacing = spacing;
            self.column = column;
            self.list.remeasure();
        }
        let (size, line_height) = prose_size(cx);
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
                this.child(div().absolute().inset_0().pt_20().text_center().text_color(muted).child("No scenes yet"))
            })
            .vertical_scrollbar(&self.list);
        let theme = cx.theme();
        let read = self.progress().map(|read| format!("{:.0} %", read * 100.));
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                header(cx)
                    .items_center()
                    .child(view_title(self.switcher.as_ref(), ManuscriptView::Reading))
                    .child(Button::new("reader-mode").small().label("Reader mode")
                        .on_click(|_, window, cx| window.dispatch_action(crate::workspace::reader::ReaderMode.boxed_clone(), cx)))
                    .child(div().min_w_0().truncate().text_sm().child(self.title.clone()))
                    .child(div().flex_none().text_xs().text_color(muted).child(words(self.words)))
                    .child(div().flex_1())
                    .children(read.map(|read| div().flex_none().text_xs().text_color(muted).child(read))),
            )
            .child(Self::actions(page, cx))
    }
}
