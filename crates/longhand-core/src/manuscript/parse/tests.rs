//! Tests for parsing scenes into the manuscript model.
use super::super::{Block, Inline, SceneContent, parse};

fn t(text: &str) -> Inline {
    Inline::Text(text.into())
}

fn em(content: Vec<Inline>) -> Inline {
    Inline::Emphasis(content)
}

fn strong(content: Vec<Inline>) -> Inline {
    Inline::Strong(content)
}

fn sc(content: Vec<Inline>) -> Inline {
    Inline::SmallCaps(content)
}

fn raw(text: &str) -> Inline {
    Inline::Raw(text.into())
}

fn p(content: Vec<Inline>) -> Block {
    Block::Paragraph(content)
}

fn pt(text: &str) -> Block {
    p(vec![t(text)])
}

fn blocks(prose: &str) -> Vec<Block> {
    let content = parse(prose);
    assert!(content.notes.is_empty(), "unexpected notes: {:?}", content.notes);
    content.blocks
}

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

#[test]
fn links_and_images_are_raw_with_their_text() {
    assert_eq!(
        blocks("See [the *chart*](charts/tide.png \"Tide\") and ![a map](map.png) or <https://example.org>."),
        vec![p(vec![
            t("See "),
            raw("[the *chart*](charts/tide.png \"Tide\")"),
            t(" and "),
            raw("![a map](map.png)"),
            t(" or "),
            raw("<https://example.org>"),
            t("."),
        ])]
    );
}

#[test]
fn reference_links_are_raw_and_their_definitions_vanish_like_markdown() {
    assert_eq!(
        blocks("See [the chart][c].\n\n[c]: /chart.png"),
        vec![p(vec![t("See "), raw("[the chart][c]"), t(".")])]
    );
}

#[test]
fn inline_syntax_outside_the_dialect_is_raw() {
    assert_eq!(
        blocks("Code `x * y`, ~~struck~~, H ~2~ O, x ^2^ and <b>bold</b>."),
        vec![p(vec![
            t("Code "),
            raw("`x * y`"),
            t(", "),
            raw("~~struck~~"),
            t(", H "),
            raw("~2~"),
            t(" O, x "),
            raw("^2^"),
            t(" and "),
            raw("<b>"),
            t("bold"),
            raw("</b>"),
            t("."),
        ])]
    );
}

#[test]
fn block_syntax_outside_the_dialect_is_raw() {
    let list = "- one\n- *two*\n\n  still two";
    let ordered = "1. first\n2. second";
    let table = "| a | b |\n|---|---|\n| 1 | 2 |";
    let fenced = "```rust\nfn main() {}\n\n```";
    let indented = "    indented code\n    more";
    let html = "<div class=\"x\">\n<p>hi</p>\n</div>";
    let prose = [list, ordered, table, fenced, indented, html].join("\n\n") + "\n\nAfter.\n";
    assert_eq!(
        blocks(&prose),
        vec![
            Block::Raw(list.into()),
            Block::Raw(ordered.into()),
            Block::Raw(table.into()),
            Block::Raw(fenced.into()),
            Block::Raw(indented.into()),
            Block::Raw(html.into()),
            pt("After."),
        ]
    );
}

#[test]
fn raw_blocks_in_a_quote_lose_the_quote_markers() {
    assert_eq!(
        blocks("> Before.\n>\n> - one\n> - two\n>\n> Between.\n>\n>     code\n>     more"),
        vec![Block::Quote(vec![
            pt("Before."),
            Block::Raw("- one\n- two".into()),
            pt("Between."),
            Block::Raw("    code\n    more".into()),
        ])]
    );
    assert_eq!(
        blocks("> > - deep\n> > - list"),
        vec![Block::Quote(vec![Block::Quote(vec![Block::Raw("- deep\n- list".into())])])]
    );
}

#[test]
fn raw_blocks_in_a_note_lose_its_indent() {
    let content = parse("A[^1].\n\n[^1]: - one\n    - two\n\n    After.");
    assert_eq!(content.notes, vec![vec![Block::Raw("- one\n- two".into()), pt("After.")]]);
}

#[test]
fn a_raw_inline_across_lines_in_a_quote() {
    assert_eq!(
        blocks("> See [the\n> chart](x)."),
        vec![Block::Quote(vec![p(vec![t("See "), raw("[the\nchart](x)"), t(".")])])]
    );
}

#[test]
fn mixed_nesting() {
    let prose = "> *She wrote:* [Port Calder]{.smallcaps}[^1]  \n> **and *then***\n>\n> > ::: centered\n> > ***\n> > :::\n\n[^1]: A *real* [place]{.smallcaps}.";
    let content = parse(prose);
    assert_eq!(
        content.blocks,
        vec![Block::Quote(vec![
            p(vec![
                em(vec![t("She wrote:")]),
                t(" "),
                sc(vec![t("Port Calder")]),
                Inline::Note(0),
                Inline::LineBreak,
                strong(vec![t("and "), em(vec![t("then")])]),
            ]),
            Block::Quote(vec![Block::Centered(vec![Block::SceneBreak])]),
        ])]
    );
    assert_eq!(content.notes, vec![vec![p(vec![t("A "), em(vec![t("real")]), t(" "), sc(vec![t("place")]), t(".")])]]);
}

#[test]
fn escapes_are_text() {
    assert_eq!(blocks("\\*not em\\* and 5 \\> 3 \\# \\\\"), vec![pt("*not em* and 5 > 3 # \\")]);
}

#[test]
fn control_characters_in_the_prose_turn_spans_off() {
    assert_eq!(blocks("\u{e}[x]{.smallcaps}"), vec![pt("\u{e}[x]{.smallcaps}")]);
}

#[test]
fn byte_offsets_survive_multibyte_text() {
    let prose = "“Æsir” — [Ægir’s]{.smallcaps} *hall* [^n]\n\n[^n]: “Œ”.\n\n- “list”";
    let content = parse(prose);
    assert_eq!(
        content.blocks,
        vec![
            p(vec![t("“Æsir” — "), sc(vec![t("Ægir’s")]), t(" "), em(vec![t("hall")]), t(" "), Inline::Note(0)]),
            Block::Raw("- “list”".into()),
        ]
    );
    assert_eq!(content.notes, vec![vec![pt("“Œ”.")]]);
}

#[test]
fn the_sample_scenes_parse_and_show_the_dialect() {
    fn walk(blocks: &[Block], found: &mut Vec<&'static str>) {
        fn inlines(content: &[Inline], found: &mut Vec<&'static str>) {
            for inline in content {
                match inline {
                    Inline::SmallCaps(c) => {
                        found.push("small caps");
                        inlines(c, found);
                    }
                    Inline::Emphasis(c) | Inline::Strong(c) => inlines(c, found),
                    Inline::Raw(raw) => panic!("raw {raw:?}"),
                    _ => {}
                }
            }
        }
        for block in blocks {
            match block {
                Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, found),
                Block::Quote(b) => {
                    found.push("quote");
                    walk(b, found);
                }
                Block::Centered(b) => {
                    found.push("centered");
                    walk(b, found);
                }
                Block::SceneBreak => found.push("scene break"),
                Block::Raw(raw) => panic!("raw {raw:?}"),
            }
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../xtask/sample/manuscript/scenes");
    let mut found = Vec::new();
    let mut notes = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let content = parse(text.splitn(3, "---\n").nth(2).unwrap());
        assert!(!content.blocks.is_empty());
        walk(&content.blocks, &mut found);
        notes += content.notes.len();
    }
    for kind in ["small caps", "quote", "centered", "scene break"] {
        assert!(found.contains(&kind), "the sample has no {kind}");
    }
    assert!(notes >= 2, "footnotes in two scenes");
}
