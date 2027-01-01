//! Paragraph and run geometry for the formatted document.
use super::*;

impl ProseEditor {
    pub(in crate::editor) fn typography(&mut self, heights: &mut Vec<LineHeight>, cx: &mut Context<Self>) {
        let mut rich = Vec::new();
        let (base, spacing) = prose_size(cx);
        self.draft_size = (base, spacing.to_bits(), prose_font(cx));
        let runs = self.draft_runs();
        let cells = self.kind == ProseKind::Formatted && self.text.contains("⟪");
        if !runs.is_empty() || cells {
            let mut faces = std::collections::BTreeMap::new();
            let mut offset = 0;
            let mut gaps = std::collections::BTreeMap::<usize, f32>::new();
            let leading = f32::from(base) * spacing;
            for (line, text) in self.text.split_inclusive('\n').enumerate() {
                let start = offset;
                offset += text.len();
                let row = longhand_core::cells::row(text.trim_end_matches('\n'));
                if let Some(row) = &row {
                    rich.push(RichRun {
                        range: start..offset,
                        font: font(prose_font(cx)),
                        size: base,
                        paragraph: ParagraphLayout {
                            columns: row.cells.len(),
                            cell_border: Some((crate::theme::document::theme(cx).border, row.kind == longhand_core::cells::Kind::Table)),
                            ..Default::default()
                        },
                    });
                    continue;
                }
                let mut height = 0_f32;
                let first = runs.partition_point(|r| r.range.end <= start);
                for (i, r) in runs.iter().skip(first).take_while(|r| r.range.start < offset).enumerate() {
                    if i == 0 {
                        for (at, key) in [(line.checked_sub(1), "above"), (Some(line + 1), "below")] {
                            if let (Some(at), Some(n)) = (at, r.effective.number(key)) {
                                *gaps.entry(at).or_default() += n * point(cx) / leading;
                            }
                        }
                    }
                    let p = &r.effective;
                    let pt = |key| px(p.number(key).unwrap_or_default() * point(cx));
                    let size = p.number("size").map_or(base, |v| px(v * point(cx)));
                    height = height.max(
                        f32::from(size.max(base)) * p.number("line").unwrap_or(spacing) / (f32::from(base) * spacing),
                    );
                    let family = faces.entry(p.get("font")).or_insert_with(|| face(p, cx).0);
                    let mut font = font(family.clone());
                    if p.on("bold") {
                        font.weight = FontWeight::BOLD;
                    }
                    if p.on("italic") {
                        font.style = FontStyle::Italic;
                    }
                    if p.on("caps") {
                        font.features = FontFeatures(std::sync::Arc::new(vec![("smcp".into(), 1)]));
                    }
                    let para = ParagraphLayout {
                        columns: 0,
                        cell_border: None,
                        left: pt("left"),
                        right: pt("right"),
                        first: pt("first"),
                        align: p.get("align").unwrap_or("left").to_owned().into(),
                    };
                    rich.push(RichRun {
                        range: r.range.start.max(start)..r.range.end.min(offset),
                        font,
                        size,
                        paragraph: para,
                    });
                }
                if height > 0. {
                    heights.push(LineHeight::new(line, height));
                }
            }
            // Only blank separator rows receive paragraph spacing.
            for (line, text) in self.text.split('\n').enumerate() {
                if !text.trim().is_empty() {
                    continue;
                }
                let Some(&extra) = gaps.get(&line) else { continue };
                if let Some(h) = heights.iter_mut().find(|h| h.line() == line) {
                    *h = LineHeight::new(line, h.height() + extra);
                } else {
                    heights.push(LineHeight::new(line, 1. + extra));
                }
            }
            heights.sort_by_key(LineHeight::line);
        }
        self.state.update(cx, |state, cx| state.set_rich_runs(rich, cx));
    }
}
