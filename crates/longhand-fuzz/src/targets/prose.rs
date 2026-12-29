//! `prose`: everything that reads a scene's Markdown. Nothing may panic, and
//! every range handed to the editor must be one it can slice.

use longhand_core::{manuscript, markdown, text};

use crate::check;
use crate::input::Input;

pub fn run(data: &[u8]) {
    let Some(prose) = Input::new(data).text() else { return };
    manuscript::parse(prose);
    text::word_count(prose);

    for format in [
        markdown::web::Format::Markdown,
        markdown::web::Format::Literal,
    ] {
        let mut end = 0;
        let mut checked = false;
        for hit in markdown::web::occurrences(prose, format) {
            check::in_text(prose, &hit.range, "web occurrence");
            check::in_text(prose, &hit.display, "web display");
            check::in_text(prose, &hit.target.destination, "web destination");
            assert!(end <= hit.range.start && !hit.range.is_empty());
            assert!(hit.range.start <= hit.display.start && hit.display.end <= hit.range.end);
            assert!(!hit.target.destination.is_empty());
            end = hit.range.end;
            if !checked {
                checked = true;
                let address = longhand_core::web::WebAddress::parse(prose).unwrap_or_else(|_| {
                    longhand_core::web::WebAddress::parse("https://example.test/a(b)?x=1&y=2").expect("valid fixture")
                });
                if let Some(new) = markdown::web::replacement(prose, format, &hit, &address) {
                    let mut page = prose.to_owned();
                    page.replace_range(hit.range.clone(), &new);
                    assert!(markdown::web::occurrences(&page, format).iter().any(|other| {
                        other.range.start == hit.range.start && other.range.len() == new.len()
                            && other.target.address.as_ref() == &address
                    }));
                }
            }
        }
    }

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
