//! Selection identity and read-only source context for both Issues layouts.
use super::*;
use gpui_kit::component::{
    ActiveTheme as _, StyledExt as _, scroll::ScrollableElement as _, v_flex,
};
use longhand_core::review::Location;
use std::ops::Range;

#[derive(PartialEq)]
pub(crate) struct Preview {
    pub text: String,
    pub range: Option<Range<usize>>,
    pub recorded: bool,
}

#[derive(Default)]
pub(super) struct State {
    location: Option<Location>,
    pub index: Option<usize>,
    pub source: Option<Preview>,
    scroll: ScrollHandle,
}

impl State {
    pub fn clear(&mut self) {
        self.location = None;
        self.index = None;
        self.source = None;
    }
}

impl IssuesView {
    pub(crate) fn request_preview(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.row().cloned() else {
            return;
        };
        let locations = &row.summary.locations;
        let index = self
            .preview
            .location
            .as_ref()
            .and_then(|old| {
                locations.iter().position(|loc| {
                    row.in_scope(loc, &self.filters.scope)
                        && loc.document == old.document
                        && loc.field == old.field
                        && loc.id == old.id
                        && (loc.id.is_some() || loc.range == old.range)
                })
            })
            .or_else(|| row.first_location(&self.filters.scope))
            .or_else(|| {
                locations
                    .iter()
                    .position(|loc| row.in_scope(loc, &self.filters.scope))
            });
        self.preview.index = index;
        self.preview.location = index.and_then(|ix| locations.get(ix)).cloned();
        cx.emit(Event::Preview(row.summary.key.clone()));
    }

    pub(crate) fn preview_location(&self) -> Option<&Location> {
        self.preview.location.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn source_preview(&self) -> Option<&Preview> {
        self.preview.source.as_ref()
    }

    pub(crate) fn choose_location(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(row) = self.row().cloned() else {
            return;
        };
        self.preview.location = row.summary.locations.get(ix).cloned();
        self.preview.index = Some(ix);
        self.preview.source = None;
        cx.emit(Event::Preview(row.summary.key.clone()));
        cx.notify();
    }

    pub(crate) fn set_preview(&mut self, source: Option<Preview>, cx: &mut Context<Self>) {
        if self.preview.source != source {
            self.preview.source = source;
            self.preview.scroll.set_offset(point(px(0.), px(0.)));
            self.reveal_source();
            cx.notify();
        }
    }

    pub(super) fn reveal_source(&self) {
        if let Some(source) = &self.preview.source {
            self.preview.scroll.scroll_to_item(source.target());
        }
    }

    pub(super) fn wide_preview(&self) -> bool {
        self.layout.detail.is_some() && self.preview.source.is_some()
    }

    pub(super) fn source_column(&self, cx: &App) -> AnyElement {
        let title = self
            .preview
            .index
            .and_then(|ix| self.row()?.labels.get(ix))
            .cloned();
        v_flex()
            .size_full()
            .min_w_0()
            .p_4()
            .gap_3()
            .child(div().font_medium().text_sm().children(title))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .children(self.preview.source.as_ref().map(|source| {
                        source
                            .context(false, cx)
                            .id("source-preview")
                            .debug_selector(|| "source-preview".into())
                            .h_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.preview.scroll)
                    }))
                    .vertical_scrollbar(&self.preview.scroll),
            )
            .into_any_element()
    }
}

impl Preview {
    fn target(&self) -> usize {
        self.range
            .as_ref()
            .and_then(|range| self.text.get(..range.start))
            .map_or(0, |before| before.matches('\n').count())
    }

    pub(super) fn context(&self, inline: bool, cx: &App) -> Div {
        let (size, height) = crate::editor::prose_size(cx);
        let style = HighlightStyle {
            background_color: Some(cx.theme().list_active),
            color: Some(cx.theme().foreground),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        let mut body = v_flex()
            .w_full()
            .max_w(size * 34.)
            .mx_auto()
            .gap_2()
            .font_family(crate::editor::prose_font(cx))
            .text_size(size)
            .line_height(size * height);
        if self.recorded {
            body = body.child(
                div()
                    .font_family(cx.theme().font_family.clone())
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Recorded excerpt"),
            );
        }
        let mut offset = 0;
        let target = self.target();
        let first = self.text.split('\n').take(target).enumerate()
            .filter(|(_, line)| !line.is_empty()).last().map_or(target, |(ix, _)| ix);
        let last = self.text.split('\n').enumerate().skip(target + 1)
            .find(|(_, line)| !line.is_empty()).map_or(target, |(ix, _)| ix);
        for (ix, line) in self.text.split('\n').enumerate() {
            let start = offset;
            offset += line.len() + 1;
            if inline && (ix < first || ix > last || (line.is_empty() && ix != target)) {
                continue;
            }
            let mut text = line.to_owned();
            let mut highlight = None;
            if let Some(range) = &self.range {
                let left = range.start.saturating_sub(start).min(line.len());
                let right = range.end.saturating_sub(start).min(line.len());
                if left < right {
                    highlight = Some(left..right);
                } else if range.is_empty() && ix == target {
                    text.insert(left, '▏');
                    highlight = Some(left..left + '▏'.len_utf8());
                }
            }
            body = body.child(div().flex_none().child(
                StyledText::new(text).with_highlights(highlight.map(|range| (range, style))),
            ));
        }
        body
    }
}
