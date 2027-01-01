//! `prose`: everything that reads a document's Markdown. Nothing may panic, and
//! every range handed to the editor must be one it can slice.

use longhand_core::{manuscript, markdown, text};

use crate::check;
use crate::input::Input;

pub fn run(data: &[u8]) {
    let Some(prose) = Input::new(data).text() else { return };
    manuscript::parse(prose);
    text::word_count(prose);

    let spans = markdown::spans(prose);
    for span in &spans {
        check::in_text(prose, &span.range, "markdown::spans");
    }
    assert!(spans.is_sorted_by_key(|s| s.range.start), "spans are ordered by start: {spans:?}");

    let concealed = markdown::concealed(prose);
    let mut end = 0;
    for c in &concealed {
        check::in_text(prose, &c.range, "markdown::concealed");
        assert!(end <= c.range.start, "concealed ranges don't overlap: {concealed:?}");
        assert!(!prose.get(c.range.clone()).unwrap_or_default().contains('\n'), "{c:?} spans a line break");
        end = c.range.end;
    }

    let mut end = 0;
    for p in text::paragraphs(prose) {
        check::in_text(prose, &p, "text::paragraphs");
        assert!(p.start >= end && !p.is_empty(), "paragraphs are in order and not empty: {p:?}");
        end = p.end;
    }
}
