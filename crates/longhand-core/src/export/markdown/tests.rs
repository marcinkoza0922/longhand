//! Tests for the Markdown writer: whole books, escaping, and round trips through the parser.
use super::*;
use crate::Slug;
use crate::manuscript::{Chapter, Note, Scene, SceneContent, parse};
use crate::scene::DocumentStatus;

fn t(text: &str) -> Inline {
    Inline::Text(text.into())
}

fn pt(text: &str) -> Block {
    Block::Paragraph(vec![t(text)])
}

fn scene(id: &str, blocks: Vec<Block>) -> Scene {
    Scene { marker: None, id: Slug::new(id).unwrap(), title: id.into(), status: DocumentStatus::Draft, blocks, words: 0 }
}

fn chapter(id: &str, title: &str, scenes: Vec<Scene>) -> Chapter {
    Chapter { opening: None, id: Slug::new(id).unwrap(), title: title.into(), scenes }
}

fn book(chapters: Vec<Chapter>, notes: Vec<Note>) -> Book {
    Book {
        id: uuid::Uuid::nil(),
        title: "Harbour".into(),
        author: "Margaret Hale".into(),
        byline: "M. K. Hale".into(),
        language: "en-GB".into(),
        scene_break: "* * *".into(),
        divisions: Vec::new(),
        navigation: Default::default(),
        chapters,
        notes,
        assets: std::collections::BTreeMap::new(),
        missing_assets: Vec::new(),
    }
}

/// The body after the YAML metadata, which Longhand's parser would
/// read as a scene break and a heading.
fn body(markdown: &str) -> &str {
    let rest = markdown.strip_prefix("---\n").unwrap();
    &rest[rest.find("\n---\n").unwrap() + 5..]
}

/// One chapter of one scene holding `blocks` and the scene's notes.
fn one_scene(content: SceneContent) -> Book {
    let mut blocks = content.blocks;
    crate::manuscript::renumber_notes(&mut blocks, 0);
    let notes = content
        .notes
        .into_iter()
        .map(|mut blocks| {
            crate::manuscript::renumber_notes(&mut blocks, 0);
            Note { chapter: 0, blocks }
        })
        .collect();
    book(vec![chapter("one", "One", vec![scene("s", blocks)])], notes)
}

/// Parse → book → Markdown → parse gives the same scene back, after
/// the chapter heading.
fn assert_round_trip(prose: &str) {
    let content = parse(prose);
    let markdown = write(&one_scene(content.clone()));
    let again = parse(body(&markdown));
    let heading = Block::Heading { level: 2, content: vec![t("One")] };
    assert_eq!(again.blocks.first(), Some(&heading), "{markdown}");
    assert_eq!(again.blocks[1..], content.blocks, "{markdown}");
    assert_eq!(again.notes, content.notes, "{markdown}");
}

#[test]
fn a_whole_book() {
    let first = vec![
        Block::Paragraph(vec![t("The ship came in."), Inline::Note(1)]),
        Block::Quote(vec![
            pt("Ships owing dues."),
            Block::Quote(vec![Block::Paragraph(vec![Inline::Emphasis(vec![t("Signed")]), t(".")])]),
        ]),
    ];
    let second = vec![
        Block::Centered(vec![
            Block::Paragraph(vec![Inline::SmallCaps(vec![t("The End")])]),
            Block::Paragraph(vec![Inline::Strong(vec![t("Really")])]),
        ]),
        Block::SceneBreak,
        Block::Raw("- a\n- b".into()),
    ];
    let third = vec![
        Block::Heading { level: 3, content: vec![t("A letter")] },
        Block::Paragraph(vec![t("Dear Mara,"), Inline::LineBreak, t("Come home."), Inline::Note(2)]),
    ];
    let notes = vec![
        Note {
            chapter: 0,
            blocks: vec![Block::Paragraph(vec![t("On the "), Inline::Emphasis(vec![t("tide")]), t(".")])],
        },
        Note { chapter: 1, blocks: vec![pt("First."), Block::Quote(vec![pt("Second.")])] },
    ];
    let book = book(
        vec![
            chapter("one", "Port Calder", vec![scene("a", first), scene("empty", vec![]), scene("b", second)]),
            chapter("two", "The Admiralty", vec![scene("c", third)]),
        ],
        notes,
    );
    let expected = "\
---
title: \"Harbour\"
author: \"M. K. Hale\"
lang: \"en-GB\"
---

# Port Calder

The ship came in.[^1]

> Ships owing dues.
>
> > *Signed*.

* * *

::: centered
[The End]{.smallcaps}

**Really**
:::

* * *

- a
- b

# The Admiralty

### A letter

Dear Mara,\\
Come home.[^2]

[^1]: On the *tide*.

[^2]: First.

    > Second.
";
    assert_eq!(write(&book), expected);
}

#[test]
fn metadata_is_quoted_and_escaped() {
    let mut book = book(vec![], vec![]);
    book.title = "\"Harbour\": *a* novel\\".into();
    book.byline = String::new();
    let markdown = write(&book);
    assert_eq!(markdown, "---\ntitle: \"\\\"Harbour\\\": \\\\*a\\\\* novel\\\\\\\\\"\nlang: \"en-GB\"\n---\n");
}

#[test]
fn scene_breaks_in_other_forms() {
    let mut book =
        book(vec![chapter("one", "One", vec![scene("a", vec![pt("A.")]), scene("b", vec![pt("B.")])])], vec![]);
    for (scene_break, written) in [("***", "***"), ("- - -", "- - -"), ("#", "\\#"), ("❦", "❦"), ("", "* * *")]
    {
        book.scene_break = scene_break.into();
        let markdown = write(&book);
        assert!(markdown.ends_with(&format!("A.\n\n{written}\n\nB.\n")), "{markdown}");
        let blocks = parse(body(&markdown)).blocks;
        if scene_break == "- - -" {
            assert_eq!(blocks[2], Block::VisibleBreak);
        } else if scene_break != "❦" {
            assert_eq!(blocks[2], Block::SceneBreak, "{scene_break:?}");
        }
    }
}

#[test]
fn text_is_escaped_so_it_reads_back_the_same() {
    let cases = [
        ("# hash", "\\# hash"),
        ("> gt", "\\> gt"),
        ("- dash", "\\- dash"),
        ("+ plus", "\\+ plus"),
        ("* star", "\\* star"),
        ("1. one", "1\\. one"),
        ("12) twelve", "12\\) twelve"),
        ("a. letter", "a\\. letter"),
        ("iv. roman", "iv\\. roman"),
        ("(1) paren", "\\(1) paren"),
        ("Mr. Smith", "Mr. Smith"),
        ("I said so.", "I said so."),
        ("M. K. Hale", "M. K. Hale"),
        ("A.  Two spaces", "A\\.  Two spaces"),
        ("B) paren", "B\\) paren"),
        ("=== equals", "\\=== equals"),
        ("::: centered", "\\::: centered"),
        ("% title", "\\% title"),
        ("*em* _under_ **bold**", "\\*em\\* \\_under\\_ \\*\\*bold\\*\\*"),
        ("[link](url)", "\\[link\\]\\(url)"),
        ("[span]{.smallcaps}", "\\[span\\]\\{.smallcaps}"),
        ("a\\b", "a\\\\b"),
        ("`tick`", "\\`tick\\`"),
        ("<b>html</b>", "\\<b>html\\</b>"),
        ("&amp; and &#38;", "\\&amp; and \\&#38;"),
        ("Tom & Jerry", "Tom & Jerry"),
        ("$5 and $6", "\\$5 and \\$6"),
        ("x^2^ H~2~O ~~x~~", "x\\^2\\^ H\\~2\\~O \\~\\~x\\~\\~"),
        ("| a | b |", "\\| a \\| b \\|"),
        ("@smith says", "\\@smith says"),
        ("[^1] and [^x]", "\\[\\^1\\] and \\[\\^x\\]"),
        ("“Curly” — dash… 'straight' -- \"quotes\"", "“Curly” — dash… 'straight' -- \"quotes\""),
        ("   leading spaces", "leading spaces"),
        ("{braces} #hash", "{braces} #hash"),
    ];
    for (text, written) in cases {
        let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", vec![pt(text)])])], vec![]));
        assert_eq!(body(&markdown), format!("\n# One\n\n{written}\n"), "{text:?}");
        let expected = if text == "[^1] and [^x]" {
            // Footnote syntax with no definition reads back as raw.
            vec![Block::Paragraph(vec![Inline::Raw("[^1]".into()), t(" and "), Inline::Raw("[^x]".into())])]
        } else {
            vec![pt(text.trim_start())]
        };
        assert_eq!(parse(body(&markdown)).blocks[1..], expected, "{text:?}");
    }
}

#[test]
fn line_starts_after_a_line_break_are_escaped_too() {
    let para = Block::Paragraph(vec![
        t("Dear Mara,"),
        Inline::LineBreak,
        t("# 1. not a heading"),
        Inline::LineBreak,
        t("1. nor a list"),
    ]);
    let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", vec![para.clone()])])], vec![]));
    assert!(markdown.contains("Dear Mara,\\\n\\# 1. not a heading\\\n1\\. nor a list"), "{markdown}");
    assert_eq!(parse(body(&markdown)).blocks[1..], [para]);
}

#[test]
fn tricky_neighbours() {
    let cases = [
        // A note at the start of a line followed by `:` would be a definition.
        (vec![Inline::Note(1), t(": and so on")], "[^1]\\: and so on"),
        // After a note's `]`, `(` would make a link.
        (vec![t("See"), Inline::Note(1), t("(below)")], "See[^1]\\(below)"),
        // Spaces inside emphasis go outside it.
        (vec![t("a"), Inline::Emphasis(vec![t(" b ")]), t("c")], "a *b* c"),
        (vec![Inline::Strong(vec![])], ""),
        // Inside a span, `#` doesn't start a line.
        (vec![Inline::SmallCaps(vec![t("# [x]")])], "[# \\[x\\]]{.smallcaps}"),
        // A raw footnote reference is escaped so it can't take another note.
        (vec![t("Lost"), Inline::Raw("[^2]".into())], "Lost\\[^2\\]"),
        (vec![Inline::Raw("[a](b)".into()), t("{.x}")], "[a](b)\\{.x}"),
        (vec![t("soft\nbreak")], "soft break"),
    ];
    for (content, written) in cases {
        let notes = vec![Note { chapter: 0, blocks: vec![pt("N.")] }];
        let markdown =
            write(&book(vec![chapter("one", "One", vec![scene("a", vec![Block::Paragraph(content)])])], notes));
        let expected = if written.is_empty() { String::new() } else { format!("\n{written}\n") };
        assert_eq!(body(&markdown), format!("\n# One\n{expected}\n[^1]: N.\n"), "{written:?}");
    }
}

#[test]
fn headings_escape_a_closing_hash() {
    let headings = vec![
        Block::Heading { level: 2, content: vec![t("Room #")] },
        Block::Heading { level: 7, content: vec![t("Deep"), Inline::LineBreak, t("##")] },
        Block::Heading { level: 3, content: vec![] },
    ];
    let markdown = write(&book(vec![chapter("one", "Chapter #1 #", vec![scene("a", headings)])], vec![]));
    assert_eq!(body(&markdown), "\n# Chapter #1 \\#\n\n## Room \\#\n\n###### Deep \\##\n\n###\n");
    let blocks = parse(body(&markdown)).blocks;
    assert_eq!(blocks[0], Block::Heading { level: 2, content: vec![t("Chapter #1 #")] });
    assert_eq!(blocks[1], Block::Heading { level: 2, content: vec![t("Room #")] });
    assert_eq!(blocks[2], Block::Heading { level: 6, content: vec![t("Deep ##")] });
}

#[test]
fn raw_blocks_in_quotes_and_notes() {
    let blocks = vec![Block::Quote(vec![Block::Raw("- one\n- two".into())])];
    let notes = vec![Note { chapter: 0, blocks: vec![Block::Raw("- a\n- b".into()), pt("After.")] }];
    let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", blocks)])], notes));
    assert_eq!(body(&markdown), "\n# One\n\n> - one\n> - two\n\n[^1]: - a\n    - b\n\n    After.\n");
}

#[test]
fn round_trips() {
    assert_round_trip("");
    assert_round_trip("Just one paragraph.");
    assert_round_trip(
        "The ship came in on the *evening* tide, and **nobody** was waiting.[^tide]\n\n\
         > Ships owing dues shall be held.\n>\n> > A *nested* quote,  \n> > over two lines.\n\n\
         ::: centered\n[The End]{.smallcaps}\n\n*Really*, [*the* end]{.smallcaps}.\n:::\n\n\
         ## A heading with [caps]{.smallcaps}\n\n\
         Dear Mara,\\\nCome home.\\\n# Not a heading\n\n\
         Escapes: \\*stars\\*, \\_under\\_, \\[brackets\\], 5 \\< 6, \\# not, a\\\\b, `code` and [a link](http://x).\n\n\
         - a list\n- kept\n\n\
         #\n\n\
         | a | b |\n|---|---|\n| 1 | 2 |\n\n\
         > ::: centered\n> Signed.\n> :::\n\n\
         Missing[^none] and ~~struck~~ and x ^2^.\n\n\
         [^tide]: The *tide* waits[^2], for [nobody]{.smallcaps}.\n\n    > Even quoted.\n[^2]: For no one.\n[^dropped]: Never used.",
    );
}

/// `_` can't open or close inside a word, and to CommonMark an accent
/// written as a separate character is part of one.
#[test]
fn bold_italic_beside_a_combining_accent_round_trips() {
    assert_round_trip("cafe\u{301}***very***\u{301}.");
    assert_round_trip("“***Very***,” she said—***very***…");
}

#[test]
fn touching_emphasis_keeps_the_same_words_bold_and_italic() {
    for prose in ["*********a*****a*******a***", "*****a***a*a***a", "*[*a]{.a}", "*a***a*****a***", "a****a***{**{***"] {
        let content = parse(prose);
        let [Block::Paragraph(words)] = &content.blocks[..] else { panic!("{prose}") };
        let expected = Block::Paragraph(simplified(words));
        let markdown = write(&one_scene(content));
        assert_eq!(parse(body(&markdown)).blocks[1..], [expected], "{prose:?} became {markdown:?}");
    }
}

#[test]
fn emphasis_in_its_own_kind_is_written_once() {
    let em = |content| Inline::Emphasis(content);
    let strong = |content| Inline::Strong(content);
    let cases = [
        (vec![em(vec![t("a "), em(vec![t("b")]), t(" c")])], "*a b c*"),
        (vec![em(vec![t("a")]), em(vec![t("b")])], "*ab*"),
        (vec![strong(vec![em(vec![strong(vec![t("a")])])]), strong(vec![t("b")])], "__*a*b__"),
        (vec![em(vec![Inline::SmallCaps(vec![em(vec![t("a")])])])], "*[a]{.smallcaps}*"),
    ];
    for (content, written) in cases {
        let scenes = vec![scene("a", vec![Block::Paragraph(content)])];
        let markdown = write(&book(vec![chapter("one", "One", scenes)], Vec::new()));
        assert_eq!(body(&markdown), format!("\n# One\n\n{written}\n"));
    }
}

#[test]
fn only_the_spaces_markdown_drops_are_dropped() {
    assert_round_trip("\u{a0}\u{a0}An indented line.\\\n\u{2003}*And* another.");
    assert_round_trip("*\u{2003}She* left.");
}

#[test]
fn a_line_break_with_nothing_after_it_is_dropped() {
    let content = vec![t("a"), Inline::LineBreak, t(" "), Inline::LineBreak];
    let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", vec![Block::Paragraph(content)])])], Vec::new()));
    assert_eq!(body(&markdown), "\n# One\n\na\n");
}

#[test]
fn paired_spreads_keep_both_sides_and_their_blocks() {
    assert_round_trip(":::spread\na\n\na\n:::");
    assert_round_trip(
        "::: spread {placement=break}\n![Coast](media/west.png){fit=cover bleed=yes caption=West}\n\n\
         ::: right\n### Map\n\nPort *Calder*.[^1]\n:::\n:::\n\n[^1]: The harbour.",
    );
    assert_round_trip("::: spread\n::: left\nOne\n\nTwo\n:::\n\n::: right\n![East](media/east.png){fit=cover}\n:::\n:::");
}

#[test]
fn the_sample_scenes_round_trip() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample/manuscript/scenes");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let document = crate::scene::DocumentFile::parse(&path, &text, || unreachable!()).unwrap();
        assert_round_trip(document.prose());
    }
}

#[test]
fn two_scenes_round_trip_with_a_break_between() {
    let a = parse("One.[^1]\n\n[^1]: First.");
    let b = parse("Two.[^1]\n\n***\n\nThree.\n\n[^1]: Second.");
    let mut first = a.blocks.clone();
    let mut second = b.blocks.clone();
    crate::manuscript::renumber_notes(&mut first, 0);
    crate::manuscript::renumber_notes(&mut second, 1);
    let notes = a.notes.iter().chain(&b.notes).map(|n| Note { chapter: 0, blocks: n.clone() }).collect();
    let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", first), scene("b", second)])], notes));
    let again = parse(body(&markdown));
    assert_eq!(
        again.blocks,
        [
            Block::Heading { level: 2, content: vec![t("One")] },
            Block::Paragraph(vec![t("One."), Inline::Note(0)]),
            Block::SceneBreak,
            Block::Paragraph(vec![t("Two."), Inline::Note(1)]),
            Block::SceneBreak,
            pt("Three."),
        ]
    );
    assert_eq!(again.notes, [vec![pt("First.")], vec![pt("Second.")]]);
}

#[test]
fn odd_input_never_panics() {
    let tokens = [
        "a",
        " ",
        "\n",
        "\n\n",
        "*",
        "**",
        "_",
        "[",
        "]",
        "{.smallcaps}",
        "{.x}",
        "[^1]",
        "\n[^1]: ",
        "#",
        "> ",
        "- ",
        "1. ",
        ":::",
        "::: centered\n",
        "\n:::\n",
        "`",
        "\\",
        "  \n",
        "<b>",
        "&amp;",
        "(",
        ")",
        "~",
        "^",
        "“",
        "—",
        "\n***\n",
        "    ",
        "|",
        "\t",
        "> > ",
        "[x](y)",
        "\n> ::: centered\n",
        "\n> :::\n",
        "’s",
    ];
    let mut seed: u64 = 12345;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for _ in 0..3000 {
        let prose: String = (0..next() % 16 + 1).map(|_| tokens[next() % tokens.len()]).collect();
        let markdown = write(&one_scene(parse(&prose)));
        parse(body(&markdown));
    }
}

#[test]
fn parts_are_headings_above_the_chapters() {
    let heading = |level| Block::Heading { level, content: vec![t("Inside")] };
    let chapters = ["Prologue", "One", "Two"]
        .map(|title| chapter(&title.to_lowercase(), title, vec![scene("s", vec![heading(2), heading(5)])]));
    let mut book = book(chapters.into(), vec![]);
    let headings = |book: &Book| -> Vec<String> {
        write(book).lines().filter(|l| l.starts_with('#')).map(str::to_owned).collect()
    };
    assert_eq!(
        headings(&book)[..3],
        ["# Prologue", "## Inside", "##### Inside"],
        "without parts, chapters are at the top"
    );
    let id = Slug::new("part").unwrap();
    book.divisions = vec![crate::manuscript::Division { id, title: "Part #".into(), level: 1, chapters: 1..3 }];
    assert_eq!(
        headings(&book),
        [
            "## Prologue",
            "### Inside",
            "###### Inside",
            "# Part \\#",
            "## One",
            "### Inside",
            "###### Inside",
            "## Two",
            "### Inside",
            "###### Inside",
        ]
    );
}
