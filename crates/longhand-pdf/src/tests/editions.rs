//! Compare physical preview pages, logical numbers and the encoded file.
use super::*;
use longhand_core::manuscript::Opening;
use longhand_core::project::edition::{Edition, Folios, Matter, Restart};

fn novel() -> Book {
    let mut book = sample();
    book.title = "The astonishing record of the wreck of the last ship to leave the harbour before the storm".into();
    for (index, chapter) in book.chapters.iter_mut().enumerate() {
        let pov = ["Emma", "Michael", "Emma"][index];
        let label = format!("{pov} · {}", index + 1);
        chapter.opening = Some(Opening { text: label.clone(), inlines: vec![text(&label)] });
    }
    book.chapters[0].scenes[1].marker = Some("◆ ◆ ◆".into());
    book.chapters[0].scenes[0].blocks.insert(4, para(vec![text("Beside the sea."), Inline::Note(3)]));
    book.notes.push(Note { chapter: 0, blocks: vec![para(vec![text("The tide had turned.")])] });
    book
}

fn edition() -> Edition {
    Edition {
        font: "Missing Face".into(),
        gutter: 0.18,
        drop_cap: true,
        restart: Restart::Body,
        front: vec![
            Matter::Title,
            Matter::Text { title: "Dedication".into(), body: "For Mára.\n#panic(\"no\")".into() },
            Matter::Contents,
            Matter::Blank,
        ],
        back: vec![Matter::Text { title: "Acknowledgements".into(), body: "Thank you.".into() }],
        ..Edition::default()
    }
}

#[test]
fn two_editions_share_the_draft_and_keep_physical_and_logical_numbers_distinct() {
    let book = novel();
    let standard = Layout::Manuscript(manuscript_options());
    let before = pdf(&book, &standard).unwrap();
    let large = Edition {
        width: 6.,
        height: 9.,
        points: 17.,
        leading: 0.8,
        recto: false,
        facing: false,
        front: vec![],
        back: vec![],
        folios: Folios::None,
        prevent_orphans: false,
        prevent_widows: false,
        indent_first: true,
        recto_head: String::new(),
        verso_head: String::new(),
        ..Edition::default()
    };
    let mut counts = vec![];
    for (name, options) in [("paperback", edition()), ("large", large)] {
        let layout = Layout::Edition(Box::new(options.clone()));
        let proof = preview(&book, &layout).unwrap();
        counts.push(proof.count());
        assert_eq!(proof.bytes, pdf(&book, &layout).unwrap());
        assert_eq!(proof.chapters.len(), 3);
        let texts: Vec<_> = (0..proof.count()).map(|i| page_text(&proof.document, i)).collect();
        for (&p, chapter) in proof.chapters.iter().zip(&book.chapters) {
            assert!(!proof.pages[p].header);
            assert!(texts[p].contains(chapter.heading()), "{p}: {}", texts[p]);
            assert!((proof.pages[p].width_pt - options.width * 72.).abs() < 0.01);
            if options.recto {
                assert!(p.is_multiple_of(2));
                assert_eq!(proof.pages[p].folio, Some(u64::try_from(p - 3).unwrap()));
                assert!(proof.pages[p + 1].header);
            }
        }
        if options.recto {
            assert_eq!(proof.substitutions, ["Missing Face"]);
            assert_eq!(proof.chapters[0], 4);
            assert!(texts[1].contains("#panic(\"no\")"));
            assert!(squeeze(&texts[2]).contains("ContentsEmma·11Michael·2"), "{}", texts[2]);
            assert!(proof.pages[3].blank && texts[3].is_empty());
            assert!(texts.last().unwrap().contains("Thank you."));
            assert!(texts.iter().any(|s| s.contains('…')), "long running head should fit");
        } else {
            assert_eq!(proof.chapters[0], 0);
            assert!(proof.pages.iter().all(|p| !p.blank && p.folio.is_none() && !p.header));
        }
        let all = squeeze(&texts.join(""));
        assert!(all.contains("Thetidehadturned.") && all.contains("◆◆◆"));
        check_file(&proof, name);
    }
    assert!(counts[1] > counts[0]);
    assert_eq!(book, novel());
    assert_eq!(before, pdf(&book, &standard).unwrap());
}

fn check_file(proof: &Preview, name: &str) {
    let keep = std::env::var_os("LONGHAND_PDF_OUT");
    let dir = keep.clone().map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("longhand-{name}-{}.pdf", std::process::id()));
    std::fs::write(&file, &proof.bytes).unwrap();
    if let Ok(info) = std::process::Command::new("pdfinfo").arg(&file).output() {
        assert!(info.status.success());
        let info = String::from_utf8_lossy(&info.stdout);
        let count = info.lines().find_map(|s| s.strip_prefix("Pages:")).unwrap();
        assert_eq!(count.trim(), proof.count().to_string());
    }
    if keep.is_none() {
        std::fs::remove_file(file).unwrap();
    }
}

#[test]
fn hidden_chapters_keep_navigation_and_custom_running_heads_stay_literal() {
    let mut book = sample();
    book.chapters[0].opening = Some(Opening { text: String::new(), inlines: vec![] });
    let e = Edition {
        recto_head: "#panic()".into(),
        verso_head: "Even".into(),
        front: vec![Matter::Contents],
        restart: Restart::Chapter,
        recto: false,
        folios: Folios::Outside,
        ..Default::default()
    };
    let proof = preview(&book, &Layout::Edition(Box::new(e))).unwrap();
    assert_eq!(proof.chapters[0], 1);
    assert_eq!(proof.pages[1].folio, Some(1));
    assert!(page_text(&proof.document, 0).contains("Arrival"));
    assert!(!page_text(&proof.document, 1).contains("Arrival"));
    assert!(page_text(&proof.document, 2).starts_with("#panic()"));
}

#[test]
fn bleed_matter_plates_and_dpi_warnings_apply_to_edition_preview() {
    use longhand_core::manuscript::{BookAsset, FitMode, SpineMode, SpreadSpine};
    use longhand_core::media::{ImageMetrics, MediaKind};

    let bytes = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00,
        0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18,
        0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let mut book = sample();
    book.assets.insert(
        "media/plate.png".into(),
        BookAsset {
            path: "media/plate.png".into(),
            bytes: bytes.clone(),
            metrics: ImageMetrics { kind: MediaKind::Png, width: 600, height: 900, bytes: bytes.len() as u64 },
        },
    );
    book.assets.insert(
        "media/map.png".into(),
        BookAsset {
            path: "media/map.png".into(),
            bytes: bytes.clone(),
            metrics: ImageMetrics { kind: MediaKind::Png, width: 1200, height: 900, bytes: bytes.len() as u64 },
        },
    );
    let e = Edition {
        name: "Hardcover".into(),
        bleed: 0.125,
        spread_spine: SpineMode::Gutter,
        front: vec![
            Matter::Title,
            Matter::Plate {
                path: "media/plate.png".into(),
                alt: "Frontispiece".into(),
                caption: String::new(),
                fit: FitMode::Cover,
                bleed: true,
            },
        ],
        back: vec![Matter::Spread {
            path: "media/map.png".into(),
            alt: "Harbour map".into(),
            caption: String::new(),
            spine: SpreadSpine::Edition,
            fit: FitMode::Contain,
            bleed: false,
        }],
        ..Default::default()
    };
    let proof = preview(&book, &Layout::Edition(Box::new(e.clone()))).unwrap();
    // Physical page dimensions include outer, top and bottom bleed.
    assert!((proof.pages[0].width_pt - (e.width + 0.125) * 72.).abs() < 0.05);
    assert!((proof.pages[0].height_pt - (e.height + 0.25) * 72.).abs() < 0.05);
    assert!(
        proof.warnings.iter().any(|w| w.contains("media/plate.png") && w.contains("DPI") && w.contains("Hardcover")),
        "expected DPI warning in {:?}",
        proof.warnings
    );
}
