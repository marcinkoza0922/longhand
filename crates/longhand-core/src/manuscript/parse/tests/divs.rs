//! Scene parsing tests for fenced divs: `::: centered` in its Pandoc
//! forms, nested and in quotes, other classes, and fences that are text.
use super::*;

#[test]
fn centered_blocks() {
    let prose = "Before.\n\n::: centered\nThe *End*\n\nReally.\n:::\n\nAfter.";
    assert_eq!(
        blocks(prose),
        vec![pt("Before."), Block::Centered(vec![p(vec![t("The "), em(vec![t("End")])]), pt("Really.")]), pt("After.")]
    );
}

#[test]
fn centered_fences_in_pandoc_forms() {
    for prose in [
        "::: {.centered}\nX\n:::",
        ":::centered\nX\n:::",
        "::::: centered :::::\nX\n:::::",
        "::: {#end .centered key=v}\nX\n:::",
    ] {
        assert_eq!(blocks(prose), vec![Block::Centered(vec![pt("X")])], "{prose:?}");
    }
}

#[test]
fn centered_fence_right_after_a_paragraph() {
    assert_eq!(
        blocks("Before.\n::: centered\nX\n:::\nAfter."),
        vec![pt("Before."), Block::Centered(vec![pt("X")]), pt("After.")]
    );
}

#[test]
fn other_divs_keep_their_blocks() {
    let prose = "::: warning\nCareful.\n\n::: centered\nMiddle.\n:::\n\nStill.\n:::\n\nOut.";
    assert_eq!(blocks(prose), vec![pt("Careful."), Block::Centered(vec![pt("Middle.")]), pt("Still."), pt("Out.")]);
}

#[test]
fn centered_blocks_nest_and_hold_other_blocks() {
    let prose = "::: centered\n> Quote.\n\n::: centered\nInner.\n:::\n\n***\n:::";
    assert_eq!(
        blocks(prose),
        vec![Block::Centered(vec![
            Block::Quote(vec![pt("Quote.")]),
            Block::Centered(vec![pt("Inner.")]),
            Block::SceneBreak,
        ])]
    );
}

#[test]
fn centered_inside_a_quote() {
    let prose = "> Letter.\n>\n> ::: centered\n> Signed.\n> :::\n\nAfter.";
    assert_eq!(
        blocks(prose),
        vec![Block::Quote(vec![pt("Letter."), Block::Centered(vec![pt("Signed.")])]), pt("After.")]
    );
}

#[test]
fn unclosed_or_stray_fences_are_text() {
    assert_eq!(blocks("::: centered\nNo end."), vec![pt("::: centered No end.")]);
    assert_eq!(blocks(":::\n\nText."), vec![pt(":::"), pt("Text.")]);
    assert_eq!(blocks("Text.\n\n:::"), vec![pt("Text."), pt(":::")]);
}

#[test]
fn fences_inside_code_are_code() {
    let prose = "```\n::: centered\nx\n:::\n```";
    assert_eq!(blocks(prose), vec![Block::Raw(prose.into())]);
}

#[test]
fn an_empty_centered_block_is_dropped() {
    assert_eq!(blocks("A.\n\n::: centered\n:::\n\nB."), vec![pt("A."), pt("B.")]);
}
