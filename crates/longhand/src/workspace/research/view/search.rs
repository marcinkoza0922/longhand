//! Find and revisit passages in the focused reference pane.

use super::super::{NextReferenceMatch, PreviousReferenceMatch};
use super::*;
use crate::picker::{Picker, PickerItem};
use crate::workspace::search::Find;
use std::ops::Range;

pub(super) enum Hit {
    Epub(research::epub::Destination),
    Pdf(usize, String),
    Document(usize, Range<usize>, String),
}

#[derive(Default)]
pub(super) struct Matches {
    rows: Vec<Hit>,
    current: Option<usize>,
}

impl Matches {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn highlight(&self, line: usize) -> Option<Range<usize>> {
        match self.rows.get(self.current?)? {
            Hit::Document(row, range, _) if *row == line => Some(range.clone()),
            Hit::Document(..) | Hit::Pdf(..) | Hit::Epub(_) => None,
        }
    }
}

impl ResearchView {
    #[cfg(test)]
    pub(in crate::workspace) fn document_match(&self) -> Option<Range<usize>> {
        self.matches.highlight(0)
    }

    pub(super) fn search_actions(&self, el: Div, cx: &mut Context<Self>) -> Div {
        el.key_context("ReferenceReader")
            .on_action(cx.listener(|v, _: &Find, window, cx| {
                if v.pdf.is_some() {
                    v.pdf_command("/", window, cx);
                } else if v.epub.is_some() {
                    v.epub_command("/", window, cx);
                } else {
                    v.find_document(window, cx);
                }
            }))
            .on_action(cx.listener(|v, _: &NextReferenceMatch, _, cx| v.step_match(true, cx)))
            .on_action(cx.listener(|v, _: &PreviousReferenceMatch, _, cx| v.step_match(false, cx)))
    }

    pub(super) fn show_matches(
        &mut self,
        rows: Vec<Hit>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = match rows.first() {
            Some(Hit::Pdf(..)) => "Choose a page",
            Some(Hit::Epub(_) | Hit::Document(..)) => "Choose a passage",
            None => return,
        };
        let items = rows.iter().map(Hit::item).collect();
        self.matches = Matches {
            rows,
            current: None,
        };
        let view = cx.entity().downgrade();
        Picker::open(
            title,
            items,
            move |i, _, cx| {
                // The pane may have closed while the picker was open.
                view.update(cx, |v, cx| v.select_match(i, cx)).ok();
            },
            window,
            cx,
        );
    }

    fn step_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.matches.rows.len();
        if count == 0 || self.pdf_busy() || self.epub_busy() {
            return;
        }
        let index = match (self.matches.current, forward) {
            (Some(i), true) => (i + 1) % count,
            (Some(i), false) if i > 0 => i - 1,
            (_, false) => count - 1,
            (None, true) => 0,
        };
        self.select_match(index, cx);
    }

    fn select_match(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(hit) = self.matches.rows.get(index) else {
            return;
        };
        self.matches.current = Some(index);
        match hit {
            Hit::Pdf(page, _) => self.go_to(*page, cx),
            Hit::Epub(d) => {
                if let Some(epub::Reader::Ready(reader)) = &mut self.epub {
                    reader.go(d.section(), d.paragraph(), d.found());
                }
            }
            Hit::Document(row, ..) => {
                if let Some(Ok(page)) = &self.document {
                    page.list.scroll_to(ListOffset {
                        item_ix: *row,
                        offset_in_item: px(0.),
                    });
                }
            }
        }
        cx.notify();
    }
}

impl Hit {
    fn item(&self) -> PickerItem {
        match self {
            Self::Epub(d) => {
                PickerItem::new(d.label().to_owned()).detail(format!("Section {}", d.section() + 1))
            }
            Self::Pdf(page, label) => PickerItem::new(label.clone()).detail(format!("Page {page}")),
            Self::Document(row, _, label) => {
                PickerItem::new(label.clone()).detail(format!("Line {}", row + 1))
            }
        }
    }
}
