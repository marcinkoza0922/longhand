//! The serialized scene is the only copy of the text and all offsets must survive.

use super::*;
use crate::Slug;

fn read(text: &str) -> DocumentFile {
    DocumentFile::parse(Path::new("a.html"), text, || {
        DocumentMeta::new(Slug::new("a").unwrap(), "Fallback")
    })
    .unwrap()
}

#[test]
fn retired_layout_declarations_leave_the_words_and_typography_intact() {
    let file = read(r#"<article><p style="--lh-keep:next;--lh-reveal:yes;">First.</p><p style="font-weight:bold;--lh-shape:yes;">  Second.</p></article>"#);
    assert_eq!(file.prose(), "First.\n\n[]{.para bold=yes}  Second.");
}

#[test]
fn empty_and_unfinished_small_caps_stay_literal() {
    let prose = "[]{.smallcaps} [next]{.smallcaps";
    let saved = DocumentFile::new(DocumentMeta::new(Slug::new("a").unwrap(), "A"), prose).unwrap().to_text();
    assert!(saved.contains(prose));
    assert_eq!(read(&saved).prose(), prose);
    let empty_span = r#"<body><p><span class="smallcaps"></span></p></body>"#;
    assert!(DocumentFile::parse(Path::new("a.html"), empty_span, || unreachable!()).is_err());
}

#[test]
fn round_trip_preserves_characters_and_styles() {
    for prose in [
        "::: centered\none\n\ntwo\n:::\n",
        "> *Letter*\n>\n> Three.\n",
        "\\*star\\* [\u{1}]{.smallcaps}",
        "::: centered\nx\n\nunclosed",
        "::: centered\none\n\n::: centered\ntwo\n:::\n\nthree",
        "a\\\n",
        "",
        "  \n\n\n\nTrailing\n\n",
        "A *quiet* day.\n\n***\n\n> **Two** & <three>.",
        "One.\n\n- - -\n\nTwo.",
        "# One\n\n## Two\n\n---\n\n* * *\n\n***nested*** __bold__\n",
        "\nMara’s *last **word***.\r\n\n[^x]: *Footnote*.",
        "[The End]{.smallcaps}[^x] & \\* <script>bad()</script>\n\n::: centered\nHello\n:::",
        "a\u{1}b\r\n🙂\\\nA line break\n\nA *partial",
        "She pressed the ![Crescent seal](media/crescent.svg){height=1.2em} into the wax.",
        "![The docks at low tide](media/docks.png){width=65% caption=\"Port Calder, 1182\"}",
        "![Frontispiece](media/frontispiece.png){.plate fit=cover bleed=yes facing=opening}",
        "![Harbour map](media/harbour-map.png){.spread placement=float spine=gutter}",
        "::: spread {placement=break}\n![West coast](media/west.png){fit=cover}\n\n![East coast](media/east.png){fit=cover}\n:::",
        "::: spread {placement=break}\n![The Eastern Reach](media/east-map.png){fit=cover}\n\n::: right\n### Gazetteer\n\nPort Calder sits at the mouth of the Tarn.\n:::\n:::",
    ] {
        let doc = DocumentFile::new(DocumentMeta::new(Slug::new("a").unwrap(), "A < B & C"), prose).unwrap();
        let text = doc.to_text();
        assert!(!text.contains("<script>"));
        let again = read(&text);
        assert_eq!(again.prose(), prose, "{text}");
        assert_eq!(again.meta(), doc.meta());
        assert_eq!(again.to_text(), text);
    }
}

#[test]
fn sample_scenes_use_the_canonical_format() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample/manuscript/scenes");
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let saved = std::fs::read_to_string(&path).unwrap();
        let mut scene = read(&saved);
        scene.set_prose(scene.prose().to_owned());
        assert_eq!(saved, scene.to_text(), "{path:?}");
    }
}

#[test]
fn external_edits_and_unknown_fields_survive() {
    let text = "<html><head><template id='longhand'>id: a\ntitle: A\nmood: grim\n# Comment\n</template></head><body><p>One <em>word</em>.</p></body></html>";
    let mut doc = read(text);
    assert_eq!(doc.to_text(), text);
    assert_eq!(doc.prose(), "One *word*.");
    doc.set_prose("A *quiet* day.");
    let saved = doc.to_text();
    assert!(saved.contains("# Comment") && saved.contains("<p>A <em>quiet</em> day.</p>"));
    let mut meta = doc.meta().clone();
    meta.title = "Changed".into();
    doc.set_meta(meta).unwrap();
    let again = read(&doc.to_text().replace("quiet", "long"));
    assert_eq!(again.meta().extra["mood"], "grim");
    assert_eq!(again.prose(), "A *long* day.");
}

#[test]
fn missing_details_use_the_fallback() {
    let mut doc = read("<article><p>Bare prose.</p></article>");
    assert_eq!(doc.prose(), "Bare prose.");
    doc.set_prose("More.");
    assert_eq!(read(&doc.to_text()).meta().title, "Fallback");
}

#[test]
fn unknown_or_broken_markup_is_reported() {
    for text in [
        "<body><p>",
        "<body>Lost</body>",
        "<body><script/></body>",
        "<body><p><img/></p></body>",
        "<body><figure class=\"unknown\"><img src=\"media/a.png\"/></figure></body>",
        "<body><figure class=\"figure\" data-bad=\"1\"><img src=\"media/a.png\"/></figure></body>",
        "<body><figure class=\"spread\" data-kind=\"paired\"><div data-side=\"verso\"><img src=\"media/a.png\"/></div></figure></body>",
    ] {
        assert!(DocumentFile::parse(Path::new("a.html"), text, || unreachable!()).is_err());
    }
}

#[test]
fn cells_survive_html_and_reading_in_row_order() {
    for (kind, tag) in [(crate::cells::Kind::Table, "<table>"), (crate::cells::Kind::Grid, "<div class=\"grid columns-2\">")] {
        let edit = crate::cells::insert("Before", 3, kind, 2, 2).unwrap();
        let mut text = edit.apply("Before");
        let cells = crate::cells::ranges(&text);
        assert_eq!(cells.first(), Some(&edit.selection));
        for (r, value) in cells.into_iter().zip(["First", "Two & three", "*four*", "Five"]).rev() {
            text.replace_range(r, value);
        }
        let scene = DocumentFile::new(DocumentMeta::new(Slug::new("a").unwrap(), "A"), text.clone()).unwrap();
        let html = scene.to_text();
        assert!(html.contains(tag), "{html}");
        assert_eq!(read(&html).prose(), text);
        assert_eq!(crate::text::word_count(&text), 6);
        let parsed = crate::manuscript::parse(&text);
        assert_eq!(parsed.blocks.len(), 5, "{parsed:?}");
    }
}

#[test]
fn static_subset_rejects_active_or_ambiguous_content() {
    for text in [
        "<html><head data-longhand-version='99'></head><body></body></html>",
        "<body><canvas></canvas></body>",
        "<body><p><em></em></p></body>",
        "<body><aside data-note='A ]'>note</aside></body>",
        "<body onload='go()'><p>Words</p></body>",
        "<body><p style='transition:all 1s'>Words</p></body>",
        "<body><p style='background-image:url(https://example.org)'>Words</p></body>",
        "<body><p style='font-size:999pt'>Words</p></body>",
        "<body><p style='font-weight:bold;font-weight:normal'>Words</p></body>",
        "<body><p><span style='margin-left:5pt'>Words</span></p></body>",
        "<body><p><img src='../../media/../private.png' alt='x'/></p></body>",
        "<html><head><meta http-equiv='refresh' content='0'/></head><body></body></html>",
        "<html><head><link rel='stylesheet' href='https://example.org/x'/></head><body></body></html>",
        "<body><div class='grid columns-2'><div class='cell'>A</div></div></body>",
        "<body><table><tbody><tr><td>A</td></tr><tr><td>B</td><td>C</td></tr></tbody></table></body>",
    ] {
        assert!(DocumentFile::parse(Path::new("a.html"), text, || unreachable!()).is_err(), "{text}");
    }
}

#[test]
fn explicit_css_overrides_and_quoted_paragraphs_round_trip() {
    let prose = "[]{.para above=2 align=justify below=3 first=-4 left=8 line=1.5 right=7 style=block-quote}> [Mára]{.run bold=no caps=yes color=palette-0 font=Source+Serif+4 highlight=auto italic=no size=12 strike=no underline=yes}\\\nsecond line";
    let scene = DocumentFile::new(DocumentMeta::new(Slug::new("a").unwrap(), "A"), prose).unwrap();
    let html = scene.to_text();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains(r#"<head data-longhand-version="1">"#));
    assert!(html.contains("<blockquote><p class=\"lh-block-quote\" style="));
    assert!(html.contains("font-style:normal;"));
    assert!(html.contains("color:var(--color-palette-0);"));
    assert_eq!(read(&html).prose(), prose);
}

#[test]
fn browser_image_urls_preserve_file_names_and_stay_in_media() {
    let prose = "![Pier](media/100% #1 café.png)";
    let scene = DocumentFile::new(DocumentMeta::new(Slug::new("a").unwrap(), "A"), prose).unwrap();
    let html = scene.to_text();
    assert!(html.contains("../../media/100%25%20%231%20caf%C3%A9.png"));
    assert_eq!(read(&html).prose(), prose);
    let bad = html.replace("100%25%20%231%20caf%C3%A9.png", "%2e%2e/x.png");
    assert!(DocumentFile::parse(Path::new("a.html"), &bad, || unreachable!()).is_err());
}
