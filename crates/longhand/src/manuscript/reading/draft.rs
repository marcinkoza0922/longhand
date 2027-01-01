//! Reading page typography. Each word wraps as a unit even when only
//! part of it has a different face. Retain the layout of each piece for
//! double-clicking into that exact position in the document.
use super::{Block, ReadingView};
use crate::editor::{draft, prose_size, style_for};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl ReadingView {
    pub(super) fn render_draft(
        &self,
        row: usize,
        document: usize,
        block: &Block,
        gap: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pt = draft::point(cx);
        let (size, line) = prose_size(cx);
        let first = block.draft.first().map(|(_, p)| p).expect("draft run");
        let measure = |k| px(first.number(k).unwrap_or_default() * pt);
        let indent = measure("first");
        let mut root = h_flex()
            .debug_selector(move || format!("reading-text-{row}"))
            .w_full()
            .flex_wrap()
            .items_baseline()
            .pt(gap + measure("above"))
            .pb(measure("below"))
            .pl(measure("left") + (-indent).max(px(0.)))
            .pr(measure("right"));
        root = match first.get("align") {
            Some("right") => root.justify_end(),
            Some("center") => root.justify_center(),
            Some("justify") => root.justify_between(),
            _ => root,
        };
        let mut start = 0;
        let mut layouts = Vec::new();
        let mut faces = std::collections::BTreeMap::new();
        let default = longhand_core::draft::Properties::default();
        for word in block.text.split_inclusive(char::is_whitespace) {
            let end = start + word.len();
            let mut row = h_flex().items_baseline().when(start == 0, |d| d.ml(indent));
            let mut edges = vec![start, end];
            for (range, _) in &block.draft {
                for i in [range.start, range.end] {
                    if start < i && i < end {
                        edges.push(i);
                    }
                }
            }
            edges.sort_unstable();
            edges.dedup();
            for pair in edges.windows(2) {
                let &[a, b] = pair else { continue };
                let Some(piece) = block.text.get(a..b) else { continue };
                let p = block.draft.iter().find(|(r, _)| r.contains(&a)).map_or(&default, |(_, p)| p);
                let mut style = draft::highlight(p, cx);
                for (r, k) in &block.styles {
                    if r.contains(&a)
                        && let Some(s) = style_for(*k, crate::theme::document::theme(cx))
                    {
                        style = style.highlight(s);
                    }
                }
                let text = StyledText::new(piece.to_owned()).with_highlights([(0..piece.len(), style)]);
                layouts.push((a, text.layout().clone()));
                let family = faces.entry(p.get("font")).or_insert_with(|| draft::face(p, cx).0);
                let mut label = div()
                    .font_family(family.clone())
                    .text_size(p.number("size").map_or(size, |v| px(v * pt)))
                    .line_height(relative(p.number("line").unwrap_or(line)));
                if p.on("caps") {
                    label = label.font_features(FontFeatures(std::sync::Arc::new(vec![("smcp".into(), 1)])));
                }
                row = row.child(label.child(text));
            }
            root = root.child(row);
            start = end;
        }
        let shown = block.clone();
        let measure = self.text_rows.clone();
        root.on_children_prepainted(move |bounds, _, _| measure.words(row, bounds))
        .id(("reading-text", row))
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            let at = layouts
                .iter()
                .find_map(|(start, layout)| layout.index_for_position(event.position()).ok().map(|i| start + i))
                .unwrap_or_default();
            if event.click_count() >= 2 {
                this.open(document, shown.source(at), cx);
            } else {
                this.edit_inline(document, shown.source(at), window, cx);
            }
        }))
        .into_any_element()
    }
}
