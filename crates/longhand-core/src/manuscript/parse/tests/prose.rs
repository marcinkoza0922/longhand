//! Scene parsing tests for plain prose: paragraphs, emphasis, line breaks,
//! headings, scene breaks and block quotes.
use super::*;
use crate::manuscript::SceneContent;

#[test]
fn empty_input_has_nothing() {
    assert_eq!(parse(""), SceneContent::default());
    assert_eq!(parse("\n\n   \n"), SceneContent::default());
}

#[test]
fn paragraphs_emphasis_and_strong() {
    let prose = "The ship came in on the *evening* tide, and **nobody**\nwas waiting.\n\nShe _did_ __not__ ask.";
    assert_eq!(
        blocks(prose),
        vec![
            p(vec![
                t("The ship came in on the "),
                em(vec![t("evening")]),
                t(" tide, and "),
                strong(vec![t("nobody")]),
                t(" was waiting.")
            ]),
            p(vec![t("She "), em(vec![t("did")]), t(" "), strong(vec![t("not")]), t(" ask.")]),
        ]
    );
}

#[test]
fn nested_emphasis() {
    assert_eq!(
        blocks("***both*** and *one **two** one*"),
        vec![p(vec![
            em(vec![strong(vec![t("both")])]),
            t(" and "),
            em(vec![t("one "), strong(vec![t("two")]), t(" one")])
        ])]
    );
}

#[test]
fn typographic_characters_stay_as_written() {
    let prose = "“Yes,” she said -- or didn't... 'Maybe.' — Well…";
    assert_eq!(blocks(prose), vec![pt(prose)]);
}

#[test]
fn hard_line_breaks() {
    assert_eq!(
        blocks("Dear Mara,  \nCome home.\\\nYour mother"),
        vec![p(vec![t("Dear Mara,"), Inline::LineBreak, t("Come home."), Inline::LineBreak, t("Your mother")])]
    );
}

#[test]
fn headings_inside_a_scene_keep_levels_two_to_six() {
    let prose = "# Top\n\n## Two\n\n### *Three*\n\n###### Six\n\nSetext\n======\n\nOther\n-----";
    let h = |level, content| Block::Heading { level, content };
    assert_eq!(
        blocks(prose),
        vec![
            h(2, vec![t("Top")]),
            h(2, vec![t("Two")]),
            h(3, vec![em(vec![t("Three")])]),
            h(6, vec![t("Six")]),
            h(2, vec![t("Setext")]),
            h(2, vec![t("Other")]),
        ]
    );
}

#[test]
fn scene_breaks() {
    let prose = "One.\n\n***\n\nTwo.\n\n---\n\nThree.\n\n* * *\n\nFour.\n\n#\n\nFive.\n\n\\#\n\nSix.\n\n#   \n\nSeven.";
    let b = Block::SceneBreak;
    assert_eq!(
        blocks(prose),
        vec![
            pt("One."),
            b.clone(),
            pt("Two."),
            b.clone(),
            pt("Three."),
            b.clone(),
            pt("Four."),
            b.clone(),
            pt("Five."),
            b.clone(),
            pt("Six."),
            b,
            pt("Seven.")
        ]
    );
}

#[test]
fn a_hash_alone_right_after_a_paragraph_is_a_scene_break() {
    assert_eq!(blocks("One.\n#\nTwo."), vec![pt("One."), Block::SceneBreak, pt("Two.")]);
}

#[test]
fn an_empty_lower_heading_is_kept() {
    assert_eq!(blocks("##"), vec![Block::Heading { level: 2, content: vec![] }]);
}

#[test]
fn block_quotes_nest() {
    let prose = "> Ships owing *dues*.\n>\n> > Signed.\n> > Twice.\n>\n> # Notice\n\nAfter.";
    assert_eq!(
        blocks(prose),
        vec![
            Block::Quote(vec![
                p(vec![t("Ships owing "), em(vec![t("dues")]), t(".")]),
                Block::Quote(vec![pt("Signed. Twice.")]),
                Block::Heading { level: 2, content: vec![t("Notice")] },
            ]),
            pt("After."),
        ]
    );
}

#[test]
fn a_lazy_quote_line_continues_the_paragraph() {
    assert_eq!(blocks("> one\ntwo"), vec![Block::Quote(vec![pt("one two")])]);
}
