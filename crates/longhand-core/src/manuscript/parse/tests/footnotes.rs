//! Scene parsing tests for footnotes: numbering in order of first use,
//! definitions anywhere, undefined references, labels and nesting.
use super::*;

#[test]
fn footnotes_in_order_of_first_use() {
    let prose = "First[^b], second[^a], again[^b].\n\n[^a]: Note A.\n[^b]: Note *B*.\n[^unused]: Nobody.";
    let content = parse(prose);
    assert_eq!(
        content.blocks,
        vec![p(vec![
            t("First"),
            Inline::Note(0),
            t(", second"),
            Inline::Note(1),
            t(", again"),
            Inline::Note(0),
            t("."),
        ])]
    );
    assert_eq!(content.notes, vec![vec![p(vec![t("Note "), em(vec![t("B")]), t(".")])], vec![pt("Note A.")]]);
}

#[test]
fn a_footnote_defined_before_its_reference() {
    let content = parse("[^1]: Red ink.\n\nUnderlined.[^1]");
    assert_eq!(content.blocks, vec![p(vec![t("Underlined."), Inline::Note(0)])]);
    assert_eq!(content.notes, vec![vec![pt("Red ink.")]]);
}

#[test]
fn a_footnote_with_several_paragraphs_and_a_quote() {
    let prose = "Text.[^long]\n\n[^long]: First *paragraph*.\n\n    Second paragraph.\n\n    > Quoted.\n\nAfter.";
    let content = parse(prose);
    assert_eq!(content.blocks, vec![p(vec![t("Text."), Inline::Note(0)]), pt("After.")]);
    assert_eq!(
        content.notes,
        vec![vec![
            p(vec![t("First "), em(vec![t("paragraph")]), t(".")]),
            pt("Second paragraph."),
            Block::Quote(vec![pt("Quoted.")]),
        ]]
    );
}

#[test]
fn a_reference_with_no_definition_stays_raw() {
    let content = parse("Missing[^x] and *also[^y]*.");
    assert_eq!(
        content.blocks,
        vec![p(vec![t("Missing"), raw("[^x]"), t(" and "), em(vec![t("also"), raw("[^y]")]), t(".")])]
    );
    assert!(content.notes.is_empty());
}

#[test]
fn footnote_labels_ignore_case() {
    let content = parse("One[^Note], two[^note].\n\n[^NOTE]: Shared.");
    assert_eq!(content.blocks, vec![p(vec![t("One"), Inline::Note(0), t(", two"), Inline::Note(0), t(".")])]);
    assert_eq!(content.notes, vec![vec![pt("Shared.")]]);
}

#[test]
fn notes_referred_to_only_from_notes_come_after() {
    let prose = "A[^1] B[^2].\n\n[^1]: See also[^3].\n[^2]: Two.\n[^3]: Three.";
    let content = parse(prose);
    assert_eq!(content.blocks, vec![p(vec![t("A"), Inline::Note(0), t(" B"), Inline::Note(1), t(".")])]);
    assert_eq!(
        content.notes,
        vec![vec![p(vec![t("See also"), Inline::Note(2), t(".")])], vec![pt("Two.")], vec![pt("Three.")]]
    );
}

#[test]
fn a_note_referring_to_itself_is_numbered_once() {
    let content = parse("A[^1].\n\n[^1]: Loop[^1].");
    assert_eq!(content.notes, vec![vec![p(vec![t("Loop"), Inline::Note(0), t(".")])]]);
}

#[test]
fn footnotes_in_quotes_headings_and_emphasis() {
    let content = parse("> Quoted[^q].\n\n## Head[^h]\n\n*Em[^e]*\n\n[^q]: Q.\n[^h]: H.\n[^e]: E.");
    assert_eq!(
        content.blocks,
        vec![
            Block::Quote(vec![p(vec![t("Quoted"), Inline::Note(0), t(".")])]),
            Block::Heading { level: 2, content: vec![t("Head"), Inline::Note(1)] },
            p(vec![em(vec![t("Em"), Inline::Note(2)])]),
        ]
    );
    assert_eq!(content.notes.len(), 3);
}
