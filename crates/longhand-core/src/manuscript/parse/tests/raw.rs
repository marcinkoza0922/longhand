//! Scene parsing tests for syntax outside the dialect, kept raw, and for
//! robustness: escapes, control characters, multibyte text, the samples.
use super::*;

#[test]
fn links_and_images_are_raw_with_their_text() {
    assert_eq!(
        blocks("See [the *chart*](charts/tide.png \"Tide\") and ![a map](map.png) or <https://example.org>."),
        vec![p(vec![
            t("See "),
            raw("[the *chart*](charts/tide.png \"Tide\")"),
            t(" and "),
            Inline::Image(crate::manuscript::InlineImage {
                path: "map.png".into(),
                alt: "a map".into(),
                height_em: 1.0,
            }),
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
                Block::VisibleBreak | Block::SceneBreak => found.push("scene break"),
                Block::Image(_) => found.push("image"),
                Block::Raw(raw) => panic!("raw {raw:?}"),
            }
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample/manuscript/scenes");
    let mut found = Vec::new();
    let mut notes = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let document = crate::scene::DocumentFile::parse(&path, &text, || unreachable!()).unwrap();
        let content = parse(document.prose());
        assert!(!content.blocks.is_empty());
        walk(&content.blocks, &mut found);
        notes += content.notes.len();
    }
    for kind in ["small caps", "quote", "centered", "scene break"] {
        assert!(found.contains(&kind), "the sample has no {kind}");
    }
    assert!(notes >= 2, "footnotes in two scenes");
}
