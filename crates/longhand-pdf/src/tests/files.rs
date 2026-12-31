//! Tests of whole PDF files: reproducible, made on any thread, and readable
//! by other tools.
use super::*;

#[test]
fn both_layouts_make_a_pdf() {
    let book = sample();
    let layouts = [
        ("book", book_layout()),
        ("book-a5", Layout::Book { trim: Trim::A5 }),
        ("manuscript", Layout::Manuscript(manuscript_options())),
        ("manuscript-tinos", Layout::Manuscript(ManuscriptOptions { font: ManuscriptFont::Times, ..manuscript_options() })),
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
fn manuscript_preview_embeds_the_selected_family_and_emphasis() {
    fn collect(frame: &Frame, family: &str, faces: &mut std::collections::HashSet<typst::text::FontVariant>) {
        for (_, item) in frame.items() {
            match item {
                FrameItem::Group(group) => collect(&group.frame, family, faces),
                FrameItem::Text(text) if text.font.info().family == family => {
                    faces.insert(text.font.info().variant);
                }
                _ => {}
            }
        }
    }
    let mut book = sample();
    book.chapters[0].scenes[0].blocks.push(para(vec![Inline::Strong(vec![Inline::Emphasis(vec![text("Élan")])])]));
    for (font, face) in [(ManuscriptFont::Times, "Tinos"), (ManuscriptFont::Courier, "Courier Prime")] {
        let layout = Layout::Manuscript(ManuscriptOptions { font, ..manuscript_options() });
        let doc = compile(&book, &layout).unwrap();
        let mut faces = std::collections::HashSet::new();
        for page in doc.pages() {
            collect(&page.frame, face, &mut faces);
        }
        assert_eq!(faces.len(), 4, "{face} regular, italic, bold and bold italic");
        assert_eq!(preview(&book, &layout).unwrap().bytes, pdf(&book, &layout).unwrap());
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

#[test]
fn templates_on_book_and_draft_pages_leave_standard_manuscripts_alone() {
    use longhand_core::manuscript::Opening;
    let mut book = sample();
    let mut props = longhand_core::draft::Properties::default();
    props.set("color", "#2456AB");
    props.set("size", "18");
    let title = "Emma #1";
    book.chapters[0].opening = Some(Opening {
        text: title.into(),
        inlines: vec![Inline::Styled(false, props, vec![text(title)])],
    });
    book.chapters[0].scenes[1].marker = Some("Ornament".into());
    book.chapters[2].opening = Some(Opening { text: String::new(), inlines: vec![] });
    for layout in [book_layout(), Layout::Manuscript(ManuscriptOptions { draft: true, ..manuscript_options() }),
        Layout::Manuscript(manuscript_options())] {
        let standard = matches!(&layout, Layout::Manuscript(opts) if !opts.draft);
        let doc = compile(&book, &layout).unwrap();
        let pages = (0..doc.pages().len()).map(|i| page_text(&doc, i)).collect::<Vec<_>>().join("\n");
        assert_eq!(pages.contains("Storm"), standard, "{layout:?}");
        assert_eq!(pages.contains("Arrival"), standard);
        assert_eq!(pages.contains(title), !standard);
        assert_eq!(pages.contains("Ornament"), !standard);
        assert!(pdf(&book, &layout).unwrap().starts_with(b"%PDF-"));
    }
}
