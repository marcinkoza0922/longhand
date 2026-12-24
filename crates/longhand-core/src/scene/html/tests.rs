//! The serialized scene is the only copy of the text and all offsets must survive.

use super::*;
use crate::Slug;

fn read(text: &str) -> SceneFile {
    SceneFile::parse(Path::new("a.html"), text, || {
        SceneMeta::new(Slug::new("a").unwrap(), "Fallback")
    })
    .unwrap()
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
        let doc = SceneFile::new(SceneMeta::new(Slug::new("a").unwrap(), "A < B & C"), prose).unwrap();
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
        assert!(SceneFile::parse(Path::new("a.html"), text, || unreachable!()).is_err());
    }
}
