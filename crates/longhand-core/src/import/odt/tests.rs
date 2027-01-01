//! Office import into a real HTML project, including a packaged manuscript in each format.

use super::*;
use crate::Project;
use crate::export::{self, ManuscriptOptions};
use crate::import::{self, docx, split};
use crate::manuscript::{Book, BookOptions};

#[test]
fn styles_notes_and_non_manuscript_text() {
    let namespaces = format!(r#"xmlns:o="{OFFICE}" xmlns:t="{TEXT}" xmlns:s="{STYLE}" xmlns:f="{FO}""#);
    let styles = format!(
        r#"<o:document-styles {namespaces}>
      <s:style s:family="text" s:name="Bold"><s:text-properties f:font-weight="bold"/></s:style>
      <s:style s:family="paragraph" s:name="Center"><s:paragraph-properties f:text-align="center"/></s:style>
    </o:document-styles>"#
    );
    let xml = format!(
        r#"<o:document-content {namespaces}>
      <o:automatic-styles>
        <s:style s:family="text" s:name="Both" s:parent-style-name="Bold"><s:text-properties f:font-style="italic"/></s:style>
        <s:style s:family="paragraph" s:name="P1" s:parent-style-name="Center"><s:paragraph-properties f:break-before="page"/></s:style>
      </o:automatic-styles>
      <o:body><o:text>
        <t:tracked-changes><t:changed-region><t:p>Deleted</t:p></t:changed-region></t:tracked-changes>
        <d:frame xmlns:d="{DRAW}"><d:text-box><t:p>Box</t:p></d:text-box></d:frame>
        <t:h t:outline-level="2">Night</t:h>
        <t:p t:style-name="P1">A<t:s/>new <t:span t:style-name="Both">moon</t:span>.<o:annotation><t:p>Comment</t:p></o:annotation></t:p>
        <t:p t:style-name="Quotations">Dear<t:tab/>Mara,<t:line-break/>Run.<t:note><t:note-citation>1</t:note-citation><t:note-body><t:p>Why?</t:p></t:note-body></t:note></t:p>
      </o:text></o:body>
    </o:document-content>"#
    );
    let doc = parse(&xml, Some(&styles)).unwrap();
    assert_eq!(
        doc.blocks,
        [
            SourceBlock::new(SourceKind::Heading(2), "Night"),
            SourceBlock::new(SourceKind::PageBreak, ""),
            SourceBlock::new(SourceKind::Centered, "A new ***moon***."),
            SourceBlock::new(SourceKind::Quote, "Dear Mara,\\\nRun.[^1]"),
        ]
    );
    assert_eq!(doc.footnotes["1"], "Why?");
    assert_eq!(doc.warnings.len(), 3);
    for kind in ["Tracked changes", "Comments", "Pictures"] {
        assert!(doc.warnings.iter().any(|message| message.starts_with(kind)));
    }
    assert!(parse("<broken>", None).is_err());
    assert!(parse("<unknown/>", None).is_err());
    assert!(read(b"no zip").is_err());
}

#[test]
fn html_to_office_and_back_to_html() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("book"), "Book").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let document = project.structure.documents().next().unwrap().clone();
    project
        .save_document_prose(&document, "An *evening* & a **day**.[^a]\n\n[^a]: A note.")
        .unwrap();
    project
        .insert_document_with(&chapter, 1, "Next", "The next scene.\n\nEND", |_| {})
        .unwrap();
    let source = Project::open(project.root()).unwrap();
    let book = Book::from_project(&source, None, &BookOptions::default()).unwrap();
    let options = ManuscriptOptions::default();
    for (name, doc) in [
        ("book.odt", read(&export::odt(&book, &options).unwrap()).unwrap()),
        ("book.docx", docx::read(&export::docx(&book, &options).unwrap()).unwrap()),
    ] {
        assert!(doc.warnings.is_empty(), "{name} {:?}", doc.warnings);
        let plan = split::split(&doc, &split::guess_rules(&doc));
        let (imported, _) = import::new_project(&dir.path().join(name), "Copy", &plan, name).unwrap();
        let reopened = Project::open(imported.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        let chapters: Vec<_> = reopened.chapters().collect();
        assert_eq!(chapters.len(), 1, "{name} {plan:?}");
        let last = chapters.last().unwrap();
        assert_eq!(last.title, "Chapter 1", "{name} {plan:?}");
        let documents: Vec<_> = reopened.structure.documents_in(&last.id).cloned().collect();
        assert_eq!(documents.len(), 2, "{name} {plan:?}");
        let first = &documents[0];
        let html = std::fs::read_to_string(reopened.document_path(first)).unwrap();
        assert!(
            html.contains("<em>evening</em> &amp; a <strong>day</strong>"),
            "{name} {html}"
        );
        assert!(html.contains("<aside data-note=\"1\">A note."), "{name} {html}");
        assert_eq!(
            reopened.document(&documents[1]).unwrap().prose().trim(),
            "The next scene.\n\nEND",
            "{name}"
        );
    }
}
