//! Tests of splitting and joining prose.

use super::*;

/// Split at `|`.
fn cut(marked: &str) -> Option<(String, String)> {
    let at = marked.find('|').unwrap();
    let prose = marked.replacen('|', "", 1);
    split(&prose, at).map(|(a, b)| (a.text, b.text))
}

#[test]
fn the_live_cut_excludes_blank_sides_rules_and_footnote_definitions() {
    for (marked, valid) in [
        ("  |First", false),
        ("First|  ", false),
        ("First\n\n*|**", false),
        ("First\n\n*|**\n\nSecond", true),
        ("First[^a]\n\n[^a]: Long |note", false),
        ("First[^a]\n\nSecond|\n\n[^a]: Note", false),
        ("First[^a]\n\n|Second\n\n[^a]: Note", true),
    ] {
        let at = marked.find('|').unwrap();
        let prose = marked.replacen('|', "", 1);
        assert_eq!(crate::scene::can_split_with_spans(&prose, at, &markdown::spans(&prose)), valid, "{marked}");
        assert_eq!(cut(marked).is_some(), valid, "{marked}");
    }
}

fn parts(a: &str, b: &str) -> Option<(String, String)> {
    Some((a.to_owned(), b.to_owned()))
}

#[test]
fn splits_at_the_cursor() {
    assert_eq!(cut("One.\n\n|Two.\n"), parts("One.\n", "Two.\n"));
    assert_eq!(cut("One.|\n\nTwo."), parts("One.", "Two."));
    assert_eq!(cut("She ran. |Nobody saw."), parts("She ran.", "Nobody saw."), "within a paragraph");
    assert_eq!(cut("|One."), None);
    assert_eq!(cut("One.\n\n|\n"), None);
    assert_eq!(split("é", 1), None, "not on a char boundary");
}

#[test]
fn a_scene_break_at_the_split_goes() {
    assert_eq!(cut("One.\n\n|***\n\nTwo."), parts("One.", "Two."));
    assert_eq!(cut("One.\n\n***\n\n|Two."), parts("One.", "Two."));
    assert_eq!(cut("One.\n\n* * *|\n\nTwo."), parts("One.", "Two."));
    assert_eq!(cut("One.\n\n***\n\nTwo.\n\n|Three."), parts("One.\n\n***\n\nTwo.", "Three."), "others stay");
    assert_eq!(cut("One.\n\n***|"), None, "nothing but a break after it");
}

#[test]
fn footnotes_go_with_their_references() {
    let text = "One[^a].\n\n|Two[^b], three[^c].\n\n[^a]: A.\n\n[^b]: B.\n\n[^c]: C.\n";
    assert_eq!(cut(text), parts("One[^a].\n\n[^a]: A.\n", "Two[^b], three[^c].\n\n[^b]: B.\n\n[^c]: C.\n"),);
    let both = "One[^a].\n\n|Two[^a].\n\n[^a]: A.";
    assert_eq!(cut(both), parts("One[^a].\n\n[^a]: A.", "Two[^a].\n\n[^a]: A."));
    assert_eq!(cut("One[^a].\n\n|[^a]: A."), None, "a footnote is no text of its own");
}

#[test]
fn joins_with_a_break_or_without() {
    assert_eq!(join("One.\n", "Two.\n", false).text(), "One.\n\nTwo.\n");
    assert_eq!(join("One.", "Two.", true).text(), "One.\n\n***\n\nTwo.");
    assert_eq!(join("", "Two.", true).text(), "Two.", "no break beside nothing");
    assert_eq!(join("One.", "\n", true).text(), "One.\n");
    assert_eq!(join("", "", true).text(), "");
}

#[test]
fn footnotes_with_one_label_are_told_apart() {
    let joined = join("One[^1].\n\n[^1]: A.\n", "Two[^1], three[^2].\n\n[^1]: B.\n\n[^2]: C.\n", false);
    assert_eq!(
        joined.text(),
        "One[^1].\n\nTwo[^3], three[^2].\n\n[^1]: A.\n\n[^3]: B.\n\n[^2]: C.\n",
        "the first's stay, and go to the end"
    );
    let named = join("One[^Rain].\n\n[^Rain]: A.", "Two[^rain].\n\n[^rain]: B.", false);
    assert_eq!(named.text(), "One[^Rain].\n\nTwo[^rain-2].\n\n[^Rain]: A.\n\n[^rain-2]: B.");
}

/// What is at `quote` of the prose `source`, in the new text.
fn now_at<'a>(composed: &'a Composed, source: usize, prose: &str, quote: &str) -> Option<&'a str> {
    let start = prose.find(quote).unwrap();
    composed.place(source, &(start..start + quote.len())).map(|r| &composed.text[r])
}

#[test]
fn places_follow_the_text() {
    let prose = "One ran[^a]. Two sat.\n\nThree.\n\n[^a]: Far.";
    let (first, second) = split(prose, prose.find("Two").unwrap()).unwrap();
    assert_eq!(now_at(&first, 0, prose, "One ran"), Some("One ran"));
    assert_eq!(now_at(&second, 0, prose, "One ran"), None);
    assert_eq!(now_at(&second, 0, prose, "Three"), Some("Three"));
    assert_eq!(now_at(&first, 0, prose, "Far"), Some("Far"), "in the footnote that moved");
    assert_eq!(now_at(&first, 0, prose, "ran[^a]. Two"), Some("ran[^a]."), "trimmed to what is here");
    assert_eq!(first.place(0, &(3..3)), Some(3..3), "a point");

    let (a, b) = ("One[^1].\n\n[^1]: A.", "Two[^1] sat.\n\n[^1]: B.");
    let joined = join(a, b, true);
    assert_eq!(now_at(&joined, 0, a, "[^1]: A."), Some("[^1]: A."));
    assert_eq!(now_at(&joined, 1, b, "Two[^1] sat"), Some("Two[^2] sat"), "around a label that changed");
}
