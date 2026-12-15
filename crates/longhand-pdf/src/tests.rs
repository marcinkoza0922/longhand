//! Tests for the PDF export: Typst markup and compiling it.
use longhand_core::Slug;
use longhand_core::export::{Contact, ManuscriptFont, ManuscriptOptions, PageSize};
use longhand_core::manuscript::{Block, Book, Chapter, Inline, Note, Scene};
use longhand_core::scene::SceneStatus;
use typst::layout::{Frame, FrameItem, Point};
use typst_layout::PagedDocument;
use uuid::Uuid;

use super::*;

fn text(s: &str) -> Inline {
    Inline::Text(s.to_owned())
}

fn para(content: Vec<Inline>) -> Block {
    Block::Paragraph(content)
}

/// About 90 words of plain prose, different for each `n`.
fn prose(n: usize) -> Block {
    let words = [
        "The", "harbour", "lay", "grey", "under", "a", "low", "sky,", "and", "the", "boats", "knocked", "against",
        "the", "pilings", "as", "if", "they", "wanted", "to", "be", "let", "out.",
    ];
    let mut s = String::new();
    for i in 0..90 {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(words[(i * 7 + n) % words.len()]);
    }
    s.push('.');
    para(vec![text(&s)])
}

fn scene(id: &str, blocks: Vec<Block>) -> Scene {
    Scene { id: Slug::new(id).unwrap(), title: id.to_owned(), status: SceneStatus::Draft, blocks, words: 1250 }
}

/// Three chapters of several scenes, using every block and inline kind.
fn sample() -> Book {
    let mut first = vec![
        para(vec![
            text("It began, as these things do, with a "),
            Inline::Emphasis(vec![text("letter")]),
            text(" and a "),
            Inline::Strong(vec![text("knock")]),
            text("."),
            Inline::Note(1),
            text(" The sign said "),
            Inline::SmallCaps(vec![text("Harbour Master")]),
            text("."),
        ]),
        Block::Quote(vec![
            para(vec![text("Dear Mara,"), Inline::LineBreak, text("Come home."), Inline::Note(2)]),
            para(vec![text("Your father")]),
        ]),
    ];
    first.extend((0..8).map(prose));
    let second: Vec<Block> = (8..20).map(prose).collect();
    let mut third = vec![Block::Heading { level: 2, content: vec![text("The Log")] }];
    third.extend((20..26).map(prose));
    third.push(Block::SceneBreak);
    third.push(para(vec![text("After the break. "), Inline::Note(1), Inline::Raw("<b>raw</b>".into())]));
    third.push(Block::Centered(vec![para(vec![Inline::SmallCaps(vec![text("The End")])])]));
    third.push(Block::Raw("| a | b |\n|---|---|".into()));
    let fourth: Vec<Block> = (26..40).map(prose).collect();
    Book {
        id: Uuid::from_u128(0x1234),
        title: "Harbour".into(),
        author: "Mara K. Hale".into(),
        byline: "M. K. Hale".into(),
        language: "en-US".into(),
        scene_break: "* * *".into(),
        chapters: vec![
            Chapter {
                id: Slug::new("arrival").unwrap(),
                title: "Arrival".into(),
                scenes: vec![scene("letter", first), scene("dock", second)],
            },
            Chapter { id: Slug::new("the-log").unwrap(), title: "The Log".into(), scenes: vec![scene("log", third)] },
            Chapter { id: Slug::new("storm").unwrap(), title: "Storm".into(), scenes: vec![scene("storm", fourth)] },
        ],
        notes: vec![
            Note {
                chapter: 0,
                blocks: vec![para(vec![text("A first note, with "), Inline::Emphasis(vec![text("emphasis")])])],
            },
            Note { chapter: 0, blocks: vec![para(vec![text("The second note.")])] },
        ],
    }
}

fn manuscript_options() -> ManuscriptOptions {
    ManuscriptOptions {
        contact: Contact {
            legal_name: "Mara Kathleen Hale".into(),
            lines: vec!["12 Quay Street".into(), "Portsmouth".into(), "mara@example.com".into()],
        },
        page: PageSize::Letter,
        font: ManuscriptFont::Courier,
    }
}

fn book_layout() -> Layout {
    Layout::Book { trim: Trim::Digest }
}

/// The text of a frame, in order, with its groups.
fn frame_text(frame: &Frame, out: &mut String) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => frame_text(&group.frame, out),
            FrameItem::Text(text) => out.push_str(&text.text),
            _ => {}
        }
    }
}

fn page_text(document: &PagedDocument, page: usize) -> String {
    let mut out = String::new();
    frame_text(&document.pages()[page].frame, &mut out);
    out
}

fn squeeze(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The baselines of a frame's text runs (y, in pt), with their text.
fn baselines(frame: &Frame, offset: Point, out: &mut Vec<(f64, String)>) {
    for (pos, item) in frame.items() {
        let pos = offset + *pos;
        match item {
            FrameItem::Group(group) => baselines(&group.frame, pos, out),
            FrameItem::Text(text) => out.push((pos.y.to_pt(), text.text.to_string())),
            _ => {}
        }
    }
}

// ---- The markup ----

#[test]
fn literals_escape_quotes_backslashes_and_controls() {
    assert_eq!(markup::lit(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    assert_eq!(markup::lit("one\ntwo\tthree\u{7}"), "\"one two three\"");
    assert_eq!(markup::lit("#*_$<>@[]/=-+~'`"), "\"#*_$<>@[]/=-+~'`\"");
}

#[test]
fn book_markup_has_the_layout() {
    let source = typst_source(&sample(), &book_layout());
    for fragment in [
        r#"#set document(title: "Harbour", author: ("Mara K. Hale",))"#,
        r#"#set text(font: "Libertinus Serif", size: 11pt, lang: "en", region: "US", hyphenate: true"#,
        "width: 5.5in, height: 8.5in",
        "justify: true",
        "first-line-indent: (amount: 1.3em, all: false)",
        r#"#let lh-title = "Harbour""#,
        r#"#let lh-byline = "M. K. Hale""#,
        r#"pagebreak(to: "odd", weak: true)"#,
        r#"#lh-chapter("Arrival")"#,
        r#"#lh-chapter("The Log")"#,
        r#"#lh-break("* * *")"#,
        r#"#"It began, as these things do, with a ";#emph[#"letter";]#" and a ";#strong[#"knock";]"#,
        r#"#footnote[
#"A first note, with ";#emph[#"emphasis";]
]<lh-note-1>"#,
        "#footnote(<lh-note-1>)",
        r#"#smallcaps[#"Harbour Master";]"#,
        r#"#lh-quote["#,
        r#"#"Dear Mara,";#linebreak()#"Come home.";"#,
        r#"#lh-heading(2)[#"The Log";]"#,
        r#"#lh-centered["#,
        r##"#lh-raw[#"| a | b |";#linebreak()#"|---|---|";]"##,
        r#"#"<b>raw</b>";"#,
    ] {
        assert!(source.contains(fragment), "missing {fragment:?} in\n{source}");
    }
    // No scene titles: they are the writer's labels.
    assert!(!source.contains("\"dock\""));
    let a5 = typst_source(&sample(), &Layout::Book { trim: Trim::A5 });
    assert!(a5.contains(r#"paper: "a5""#));
}

#[test]
fn manuscript_markup_has_the_layout() {
    let source = typst_source(&sample(), &Layout::Manuscript(manuscript_options()));
    for fragment in [
        r#"#set text(font: "Courier Prime", size: 12pt, lang: "en", region: "US", hyphenate: false"#,
        r#"#set page(paper: "us-letter", margin: 1in)"#,
        r#"#let lh-running = "Hale / HARBOUR / ""#,
        "#let lh-sink = 2.67in",
        "first-line-indent: (amount: 0.5in, all: true)",
        r#"lh-single(("Mara Kathleen Hale", "12 Quay Street", "Portsmouth", "mara@example.com",))"#,
        r#"lh-single(("about 5,000 words",))"#,
        r#""by " + lh-byline"#,
        "#counter(page).update(1)",
        r##"#lh-break("#")"##,
        "#lh-end",
    ] {
        assert!(source.contains(fragment), "missing {fragment:?} in\n{source}");
    }
    assert!(!source.contains("* * *"), "a manuscript's scene break is #");
    let mut a4 = manuscript_options();
    a4.page = PageSize::A4;
    a4.contact = Contact::default();
    let source = typst_source(&sample(), &Layout::Manuscript(a4));
    assert!(source.contains(r#"paper: "a4""#));
    assert!(source.contains("lh-single(()"), "an empty contact block");
    // The byline's surname, without a legal name.
    assert!(source.contains(r#"#let lh-running = "Hale / HARBOUR / ""#));
}

#[test]
fn language_tags_map_to_lang_and_region() {
    let mut book = sample();
    for (tag, expected) in [
        ("fr", r#"lang: "fr", hyphenate"#),
        ("pt-BR", r#"lang: "pt", region: "BR""#),
        ("en-gb", r#"lang: "en", region: "GB""#),
        ("zh-Hant-TW", r#"lang: "zh", region: "TW""#),
        ("", r#"lang: "en", hyphenate"#),
        ("\"; #panic()", r#"lang: "en", hyphenate"#),
    ] {
        book.language = tag.into();
        let source = typst_source(&book, &book_layout());
        assert!(source.contains(expected), "{tag:?}: missing {expected:?}");
    }
}

// ---- Compiling ----

/// Every character Typst markup gives a meaning to, in every place the
/// writer's text goes.
const NASTY: &str = r#"#set text(red) *bold* _em_ `raw` $x^2$ <label> @ref [link] \ // /* = - + 1. ~ 'single' "double" --- ... #"str" ]) }"#;

fn nasty_book() -> Book {
    let mut book = sample();
    book.title = format!("T {NASTY}");
    book.author = format!("A {NASTY}");
    book.byline = format!("B {NASTY}");
    book.scene_break = format!("S {NASTY}");
    book.chapters[0].title = format!("C {NASTY}");
    let line_starts = ["= Heading", "- item", "+ item", "/ term: x", "1. one", "#let x = 1", "<l>", "```", "$"];
    let mut blocks: Vec<Block> = line_starts.iter().map(|s| para(vec![text(s)])).collect();
    blocks.push(para(vec![
        text(NASTY),
        Inline::Emphasis(vec![text(NASTY)]),
        Inline::Strong(vec![text("]")]),
        Inline::SmallCaps(vec![text("[")]),
        Inline::Raw(NASTY.into()),
    ]));
    blocks.push(Block::Heading { level: 3, content: vec![text(NASTY)] });
    blocks.push(Block::Quote(vec![para(vec![text(NASTY)])]));
    blocks.push(Block::Centered(vec![para(vec![text(NASTY)])]));
    blocks.push(Block::Raw(format!("{NASTY}\n= {NASTY}")));
    book.chapters[0].scenes[0].blocks = blocks;
    book
}

#[test]
fn every_special_character_is_kept_as_text() {
    let book = nasty_book();
    let mut options = manuscript_options();
    options.contact.lines.push(format!("L {NASTY}"));
    // The manuscript has no hyphenation or smart quotes, so the text
    // comes back exactly.
    let document = compile(&book, &Layout::Manuscript(options)).unwrap();
    let all: String = (0..document.pages().len()).map(|p| page_text(&document, p)).collect();
    let all = squeeze(&all);
    let nasty = squeeze(NASTY);
    for expected in ["T", "B", "C", "L"].map(|p| format!("{p}{nasty}")) {
        assert!(all.contains(&expected), "missing {expected:?}");
    }
    assert!(all.matches(&nasty).count() >= 10, "{all}");
    for start in ["=Heading", "-item", "+item", "/term:x", "1.one", "#letx=1", "<l>", "```"] {
        assert!(all.contains(start), "missing {start:?}");
    }
    // The book layout compiles it too, and keeps it (hyphenation aside).
    let document = compile(&book, &book_layout()).unwrap();
    assert!(squeeze(&page_text(&document, 0)).contains(&format!("T{nasty}")));
}

#[test]
fn errors_are_readable_text_with_the_line() {
    let error = world::compile("Fine.\n\n#let x = (\n".into()).unwrap_err();
    assert!(error.starts_with("line 3: "), "{error}");
    assert!(error.contains("#let x = ("), "{error}");
    let error = world::compile("#panic(\"no\")".into()).unwrap_err();
    assert!(error.contains("no"), "{error}");
    // Files are never read.
    let error = world::compile("#read(\"/etc/hostname\")".into()).unwrap_err();
    assert!(error.contains("not found"), "{error}");
}

#[test]
fn book_pages_open_chapters_on_the_right_with_running_heads() {
    let book = sample();
    let document = compile(&book, &book_layout()).unwrap();
    let pages = document.pages();
    assert!((9..40).contains(&pages.len()), "{} pages", pages.len());
    let size = pages[0].frame.size();
    assert!((size.x.to_inches() - 5.5).abs() < 0.01 && (size.y.to_inches() - 8.5).abs() < 0.01);

    let texts: Vec<String> = (0..pages.len()).map(|p| page_text(&document, p)).collect();
    // The title page: title and byline, nothing else.
    assert_eq!(squeeze(&texts[0]), "HarbourM.K.Hale");
    // The blank verso of the title page.
    assert_eq!(texts[1], "");
    let mut openings = Vec::new();
    for title in ["Arrival", "The Log", "Storm"] {
        let page = texts.iter().position(|t| t.starts_with(title)).unwrap_or_else(|| panic!("{title}"));
        // Pages count from 1: chapter openings are odd, right-hand pages.
        assert_eq!(page % 2, 0, "{title} opens on page {}", page + 1);
        // No running head (the title comes first), but a page number.
        assert!(texts[page].ends_with(&(page + 1).to_string()), "{}", texts[page]);
        openings.push(page);
    }
    assert_eq!(openings[0], 2);
    for (p, text) in texts.iter().enumerate().skip(2) {
        if openings.contains(&p) || text.is_empty() {
            continue;
        }
        // Even pages (p odd here) have the byline, odd pages the title.
        let head = if p % 2 == 1 { "M. K. Hale" } else { "Harbour" };
        assert!(text.starts_with(head), "page {}: {text}", p + 1);
        assert!(text.ends_with(&(p + 1).to_string()), "page {}: {text}", p + 1);
    }
    // A blank page before a chapter has neither head nor number.
    for &opening in &openings[1..] {
        if texts[opening - 1].trim().is_empty() {
            assert_eq!(texts[opening - 1], "");
        }
    }
    // The footnotes are at the foot of the first chapter's page.
    assert!(texts[2].contains("A first note, with emphasis"));
    assert!(texts[2].contains("The second note."));
}

#[test]
fn manuscript_cover_has_no_header_and_the_text_is_double_spaced() {
    let document = compile(&sample(), &Layout::Manuscript(manuscript_options())).unwrap();
    let pages = document.pages();
    assert!((8..30).contains(&pages.len()), "{} pages", pages.len());
    let size = pages[0].frame.size();
    assert!((size.x.to_inches() - 8.5).abs() < 0.01 && (size.y.to_inches() - 11.0).abs() < 0.01);

    let cover = page_text(&document, 0);
    assert!(!cover.contains("HARBOUR"), "{cover}");
    let cover = squeeze(&cover);
    assert!(cover.starts_with("MaraKathleenHale12QuayStreetPortsmouthmara@example.comabout5,000words"), "{cover}");
    assert!(cover.ends_with("HarbourbyM.K.Hale"), "{cover}");

    // The text starts on page 1, with the header.
    let first = page_text(&document, 1);
    assert!(first.starts_with("Hale / HARBOUR / 1"), "{first}");
    assert!(page_text(&document, 2).starts_with("Hale / HARBOUR / 2"));
    let last = page_text(&document, pages.len() - 1);
    assert!(last.trim_end().ends_with("END"), "{last}");

    // Chapter titles a third of the way down (11 in / 3).
    let mut lines = Vec::new();
    baselines(&pages[1].frame, Point::zero(), &mut lines);
    let title = lines.iter().find(|(_, t)| t == "Arrival").expect("the chapter title");
    assert!((title.0 / 72.0 - 11.0 / 3.0).abs() < 0.25, "title at {} in", title.0 / 72.0);

    // Body lines 24 pt apart: double-spaced 12 pt.
    let mut lines = Vec::new();
    baselines(&pages[3].frame, Point::zero(), &mut lines);
    let mut ys: Vec<f64> = lines.iter().map(|(y, _)| *y).filter(|y| *y > 72.0).collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    assert!(ys.len() >= 20, "{ys:?}");
    for pair in ys.windows(2) {
        assert!((pair[1] - pair[0] - 24.0).abs() < 0.1, "{ys:?}");
    }
}

#[test]
fn both_layouts_make_a_pdf() {
    let book = sample();
    let layouts = [
        ("book", book_layout()),
        ("book-a5", Layout::Book { trim: Trim::A5 }),
        ("manuscript", Layout::Manuscript(manuscript_options())),
        ("manuscript-a4", Layout::Manuscript(ManuscriptOptions { page: PageSize::A4, ..manuscript_options() })),
    ];
    // Into $LONGHAND_PDF_OUT, for looking at, or a temporary folder.
    let dir = std::env::var_os("LONGHAND_PDF_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("longhand-pdf-{}", std::process::id())));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, layout) in layouts {
        let bytes = pdf(&book, &layout).unwrap();
        assert!(bytes.starts_with(b"%PDF-"), "{name}");
        // The same book gives the same bytes.
        assert_eq!(bytes, pdf(&book, &layout).unwrap(), "{name} is reproducible");
        std::fs::write(dir.join(format!("{name}.pdf")), &bytes).unwrap();
    }
    if std::env::var_os("LONGHAND_PDF_OUT").is_none() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn compiles_from_worker_threads() {
    let handles: Vec<_> = (0..3)
        .map(|i| {
            std::thread::spawn(move || {
                let layout = if i % 2 == 0 { book_layout() } else { Layout::Manuscript(manuscript_options()) };
                pdf(&sample(), &layout).map(|b| b.len())
            })
        })
        .collect();
    for handle in handles {
        assert!(handle.join().unwrap().unwrap() > 10_000);
    }
}

#[test]
fn empty_scenes_get_no_scene_break() {
    let mut book = sample();
    let empty = Scene { words: 0, ..scene("empty", Vec::new()) };
    book.chapters[0].scenes.splice(0..0, [empty.clone(), empty]);
    for layout in [book_layout(), Layout::Manuscript(manuscript_options())] {
        assert!(typst_source(&book, &layout) == typst_source(&sample(), &layout));
    }
}

#[test]
fn an_empty_book_still_compiles() {
    let mut book = sample();
    book.chapters.clear();
    book.notes.clear();
    book.title.clear();
    book.author.clear();
    book.byline.clear();
    for layout in [book_layout(), Layout::Manuscript(ManuscriptOptions::default())] {
        assert!(pdf(&book, &layout).unwrap().starts_with(b"%PDF-"));
    }
}

#[test]
fn a_missing_note_stays_as_text() {
    let mut book = sample();
    book.chapters[0].scenes[0].blocks = vec![para(vec![text("Here"), Inline::Note(9)])];
    let source = typst_source(&book, &book_layout());
    assert!(source.contains(r#"#"Here";#"[^9]";"#));
    compile(&book, &book_layout()).unwrap();
}

/// The text survives into the PDF itself. Opt-in: runs when `pdftotext`
/// (poppler) is installed.
#[test]
fn the_pdf_text_extracts_when_pdftotext_is_installed() {
    let Ok(output) = std::process::Command::new("pdftotext").arg("-v").output() else { return };
    if !output.status.success() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("longhand-pdftotext-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("nasty.pdf");
    std::fs::write(&path, pdf(&nasty_book(), &Layout::Manuscript(manuscript_options())).unwrap()).unwrap();
    let output = std::process::Command::new("pdftotext").arg(&path).arg("-").output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(output.status.success());
    let text = squeeze(&String::from_utf8_lossy(&output.stdout));
    assert!(text.matches(&squeeze(NASTY)).count() >= 10, "{text}");
}

/// PDFCraft's `check` opens both layouts and finds nothing wrong, and its
/// `info` sees the chapters as bookmarks. Opt-in, like longhand-core's
/// `export::external_checks`: `cargo nextest run -p longhand-pdf
/// --run-ignored all pdfcraft`.
#[test]
#[ignore = "needs PDFCraft (pdfcraft-cli) installed"]
fn pdfcraft_checks_both_layouts() {
    use std::process::Command;
    if Command::new("pdfcraft-cli").arg("--help").output().is_err() {
        assert!(std::env::var_os("LONGHAND_REQUIRE_CHECKERS").is_none(), "PDFCraft (pdfcraft-cli) isn't installed");
        return eprintln!("PDFCraft (pdfcraft-cli) isn't installed; skipping");
    }
    let dir = std::env::temp_dir().join(format!("longhand-pdfcraft-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, layout) in [("book", book_layout()), ("manuscript", Layout::Manuscript(manuscript_options()))] {
        let path = dir.join(format!("{name}.pdf"));
        std::fs::write(&path, pdf(&sample(), &layout).unwrap()).unwrap();
        let checked = Command::new("pdfcraft-cli").arg("check").arg(&path).output().unwrap();
        let report = format!("{}{}", String::from_utf8_lossy(&checked.stdout), String::from_utf8_lossy(&checked.stderr));
        assert!(checked.status.success() && report.contains(r#"{"ok": 1}"#), "{name}: {report}");
        let info = Command::new("pdfcraft-cli").arg("info").arg(&path).output().unwrap();
        let info = String::from_utf8_lossy(&info.stdout);
        let bookmarks = format!(r#""bookmarks": {},"#, sample().chapters.len());
        assert!(info.contains(&bookmarks), "{name}: {info}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
