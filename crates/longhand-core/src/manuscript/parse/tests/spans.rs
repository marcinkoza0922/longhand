//! Scene parsing tests for bracketed spans: small caps, spans of other
//! classes, and brackets that are not spans.
use super::*;

#[test]
fn small_caps() {
    assert_eq!(blocks("[The End]{.smallcaps}"), vec![p(vec![sc(vec![t("The End")])])]);
    assert_eq!(
        blocks("At [*Dockside*, at last]{.smallcaps}, she *[slept]{.smallcaps}*."),
        vec![p(vec![
            t("At "),
            sc(vec![em(vec![t("Dockside")]), t(", at last")]),
            t(", she "),
            em(vec![sc(vec![t("slept")])]),
            t("."),
        ])]
    );
}

#[test]
fn small_caps_after_emphasis_and_with_attributes() {
    assert_eq!(
        blocks("*Em*[caps]{ .smallcaps #x }**strong**"),
        vec![p(vec![em(vec![t("Em")]), sc(vec![t("caps")]), strong(vec![t("strong")])])]
    );
}

#[test]
fn small_caps_hold_notes_and_nest() {
    let content = parse("[THE END[^1] and [more]{.smallcaps}]{.smallcaps}\n\n[^1]: Fin.");
    assert_eq!(content.blocks, vec![p(vec![sc(vec![t("THE END"), Inline::Note(0), t(" and "), sc(vec![t("more")])])])]);
    assert_eq!(content.notes, vec![vec![pt("Fin.")]]);
}

#[test]
fn small_caps_in_headings_quotes_and_centered_blocks() {
    let prose = "## [Book]{.smallcaps} One\n\n> [Sir]{.smallcaps},\n\n::: centered\n[Finis]{.smallcaps}\n:::";
    assert_eq!(
        blocks(prose),
        vec![
            Block::Heading { level: 2, content: vec![sc(vec![t("Book")]), t(" One")] },
            Block::Quote(vec![p(vec![sc(vec![t("Sir")]), t(",")])]),
            Block::Centered(vec![p(vec![sc(vec![t("Finis")])])]),
        ]
    );
}

#[test]
fn spans_of_other_classes_stay_raw() {
    assert_eq!(
        blocks("An [underlined *bit*]{.underline} here."),
        vec![p(vec![t("An "), raw("[underlined *bit*]{.underline}"), t(" here.")])]
    );
}

#[test]
fn brackets_that_are_not_spans_stay_text() {
    assert_eq!(blocks("[aside] and {braces}"), vec![pt("[aside] and {braces}")]);
    assert_eq!(blocks("[not]{a span}"), vec![pt("[not]{a span}")]);
    assert_eq!(blocks("\\[escaped]{.smallcaps}"), vec![pt("[escaped]{.smallcaps}")]);
    assert_eq!(blocks("[escaped\\]{.smallcaps}"), vec![pt("[escaped]{.smallcaps}")]);
}

#[test]
fn a_span_does_not_reach_across_paragraphs() {
    assert_eq!(blocks("[open\n\nclose]{.smallcaps}"), vec![pt("[open"), pt("close]{.smallcaps}")]);
}

#[test]
fn a_span_may_wrap_onto_the_next_line() {
    assert_eq!(blocks("[The\nEnd]{.smallcaps}"), vec![p(vec![sc(vec![t("The End")])])]);
}

#[test]
fn a_span_crossing_emphasis_falls_back_to_text() {
    assert_eq!(blocks("*[a* b]{.smallcaps}"), vec![p(vec![em(vec![t("[a")]), t(" b]{.smallcaps}")])]);
}

#[test]
fn a_span_in_code_stays_code() {
    assert_eq!(
        blocks("`[x]{.smallcaps}` [y]{.smallcaps}"),
        vec![p(vec![raw("`[x]{.smallcaps}`"), t(" "), sc(vec![t("y")])])]
    );
}
