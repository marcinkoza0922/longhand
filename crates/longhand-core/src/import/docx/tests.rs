//! Tests for reading DOCX manuscripts.
use std::io::Write as _;

use docx_rs::{
    AlignmentType, BreakType, Delete, Docx, Footnote, Insert, Paragraph, Run, Style, StyleType, Table, TableCell,
    TableRow,
};

use super::*;
use crate::import::split::{self, ChapterRule, SourceBlock, SourceKind};

use SourceKind::{Centered, Heading, PageBreak, Paragraph as Plain, Quote};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;

/// A DOCX written by docx-rs.
fn pack(docx: Docx) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    docx.pack(&mut out).unwrap();
    out.into_inner()
}

/// A DOCX made by hand: `body` goes inside `w:body`, `styles` inside
/// `w:styles`, `footnotes` inside `w:footnotes`.
fn raw(body: &str, styles: Option<&str>, footnotes: Option<&str>) -> Vec<u8> {
    with_endnotes(body, styles, footnotes, None)
}

fn with_endnotes(body: &str, styles: Option<&str>, footnotes: Option<&str>, endnotes: Option<&str>) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let mut add = |name: &str, text: String| {
        zip.start_file(name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    add(
        "word/document.xml",
        format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:document {NS}><w:body>{body}</w:body></w:document>"#),
    );
    if let Some(styles) = styles {
        add("word/styles.xml", format!(r#"<?xml version="1.0"?><w:styles {NS}>{styles}</w:styles>"#));
    }
    if let Some(footnotes) = footnotes {
        add("word/footnotes.xml", format!(r#"<?xml version="1.0"?><w:footnotes {NS}>{footnotes}</w:footnotes>"#));
    }
    if let Some(endnotes) = endnotes {
        add("word/endnotes.xml", format!(r#"<?xml version="1.0"?><w:endnotes {NS}>{endnotes}</w:endnotes>"#));
    }
    zip.finish().unwrap().into_inner()
}

fn blocks(bytes: &[u8]) -> Vec<(SourceKind, String)> {
    read(bytes).unwrap().blocks.into_iter().map(|b| (b.kind, b.text)).collect()
}

fn b(kind: SourceKind, text: &str) -> (SourceKind, String) {
    (kind, text.to_owned())
}

// ---- Written with docx-rs -----------------------------------------------

#[test]
fn paragraphs_and_formatting() {
    let docx = Docx::new()
        .add_paragraph(
            Paragraph::new()
                .add_run(Run::new().add_text("The ship came in "))
                .add_run(Run::new().add_text("on the ").italic())
                .add_run(Run::new().add_text("evening").italic())
                .add_run(Run::new().add_text(" tide, and "))
                .add_run(Run::new().add_text("nobody").bold().italic())
                .add_run(Run::new().add_text(" was waiting.")),
        )
        .add_paragraph(Paragraph::new())
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("2 * 3 = [six]")))
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("Bold, not").bold().disable_bold()));
    assert_eq!(
        blocks(&pack(docx)),
        vec![
            b(Plain, "The ship came in *on the evening* tide, and ***nobody*** was waiting."),
            b(Plain, "2 \\* 3 = \\[six\\]"),
            b(Plain, "Bold, not"),
        ]
    );
}

#[test]
fn headings_centered_and_quotes_from_styles() {
    let docx = Docx::new()
        .add_style(Style::new("Heading1", StyleType::Paragraph).name("Heading 1").outline_lvl(0).bold())
        .add_style(Style::new("Heading2", StyleType::Paragraph).name("Heading 2").outline_lvl(1))
        .add_style(Style::new("MyChapter", StyleType::Paragraph).name("My chapter").based_on("Heading1"))
        .add_style(Style::new("Quote", StyleType::Paragraph).name("Quote").italic())
        .add_style(Style::new("Title", StyleType::Paragraph).name("Title"))
        .add_paragraph(Paragraph::new().style("Title").add_run(Run::new().add_text("Harbour")))
        .add_paragraph(Paragraph::new().style("Heading1").add_run(Run::new().add_text("One")))
        .add_paragraph(Paragraph::new().style("Heading2").add_run(Run::new().add_text("Dockside")))
        .add_paragraph(Paragraph::new().style("MyChapter").add_run(Run::new().add_text("Two")))
        .add_paragraph(Paragraph::new().style("Quote").add_run(Run::new().add_text("Dear Mara,")))
        .add_paragraph(Paragraph::new().align(AlignmentType::Center).add_run(Run::new().add_text("* * *")))
        .add_paragraph(Paragraph::new().outline_lvl(2).add_run(Run::new().add_text("Direct level")));
    assert_eq!(
        blocks(&pack(docx)),
        vec![
            b(Heading(1), "Harbour"),
            b(Heading(1), "One"),
            b(Heading(2), "Dockside"),
            b(Heading(1), "Two"),
            b(Quote, "Dear Mara,"),
            b(Centered, "\\* \\* \\*"),
            b(Heading(3), "Direct level"),
        ]
    );
}

#[test]
fn page_breaks_tabs_and_line_breaks() {
    let docx = Docx::new()
        .add_paragraph(
            Paragraph::new()
                .add_run(Run::new().add_text("End of one."))
                .add_run(Run::new().add_break(BreakType::Page))
                .add_run(Run::new().add_text("Start of two.")),
        )
        .add_paragraph(Paragraph::new().page_break_before(true).add_run(Run::new().add_text("Three.")))
        .add_paragraph(
            Paragraph::new()
                .add_run(Run::new().add_tab().add_text("Dear Mara,"))
                .add_run(Run::new().add_break(BreakType::TextWrapping))
                .add_run(Run::new().add_text("come home.")),
        );
    assert_eq!(
        blocks(&pack(docx)),
        vec![
            b(Plain, "End of one."),
            b(PageBreak, ""),
            b(Plain, "Start of two."),
            b(PageBreak, ""),
            b(Plain, "Three."),
            b(Plain, "Dear Mara,\\\ncome home."),
        ]
    );
}

#[test]
fn footnotes_by_id() {
    let mut note = Footnote::new();
    let note = note.add_content(
        Paragraph::new().add_run(Run::new().add_text("Of ")).add_run(Run::new().add_text("course").italic()),
    );
    let id = note.id();
    let docx = Docx::new().add_paragraph(
        Paragraph::new().add_run(Run::new().add_text("It rained.")).add_run(Run::new().add_footnote_reference(note)),
    );
    let doc = read(&pack(docx)).unwrap();
    assert_eq!(doc.blocks, vec![SourceBlock::new(Plain, format!("It rained.[^{id}]"))]);
    assert_eq!(doc.footnotes.len(), 1, "{:?}", doc.footnotes);
    assert_eq!(doc.footnotes[&id.to_string()], "Of *course*");
}

#[test]
fn tracked_changes_and_tables() {
    let docx = Docx::new()
        .add_paragraph(
            Paragraph::new()
                .add_run(Run::new().add_text("Kept "))
                .add_delete(Delete::new().add_run(Run::new().add_delete_text("deleted ")))
                .add_insert(Insert::new(Run::new().add_text("inserted"))),
        )
        .add_table(Table::new(vec![TableRow::new(vec![
            TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text("Cell one"))),
            TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text("Cell two"))),
        ])]));
    assert_eq!(blocks(&pack(docx)), vec![b(Plain, "Kept inserted"), b(Plain, "Cell one"), b(Plain, "Cell two")]);
}

// ---- Written by hand ----------------------------------------------------

#[test]
fn formatting_through_style_chains() {
    let styles = r#"
        <w:docDefaults><w:rPrDefault><w:rPr><w:b w:val="0"/></w:rPr></w:rPrDefault></w:docDefaults>
        <w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
        <w:style w:type="paragraph" w:styleId="Slanted"><w:name w:val="Slanted"/><w:basedOn w:val="Normal"/><w:rPr><w:i/></w:rPr></w:style>
        <w:style w:type="paragraph" w:styleId="SlantedToo"><w:name w:val="Slanted too"/><w:basedOn w:val="Slanted"/></w:style>
        <w:style w:type="paragraph" w:styleId="Upright"><w:basedOn w:val="Slanted"/><w:rPr><w:i w:val="false"/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="Emph"><w:name w:val="Emphasis"/><w:rPr><w:i/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="StrongEmph"><w:basedOn w:val="Emph"/><w:rPr><w:b w:val="true"/></w:rPr></w:style>
        <w:style w:type="paragraph" w:styleId="Loop1"><w:basedOn w:val="Loop2"/></w:style>
        <w:style w:type="paragraph" w:styleId="Loop2"><w:basedOn w:val="Loop1"/></w:style>
    "#;
    let body = r#"
        <w:p><w:pPr><w:pStyle w:val="SlantedToo"/></w:pPr><w:r><w:t>All slanted</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="SlantedToo"/></w:pPr><w:r><w:rPr><w:i w:val="0"/></w:rPr><w:t xml:space="preserve">Not this </w:t></w:r><w:r><w:t>but this</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Upright"/></w:pPr><w:r><w:t>Upright</w:t></w:r></w:p>
        <w:p><w:r><w:t xml:space="preserve">A </w:t></w:r><w:r><w:rPr><w:rStyle w:val="StrongEmph"/></w:rPr><w:t>strong</w:t></w:r><w:r><w:rPr><w:rStyle w:val="Emph"/><w:i w:val="off"/></w:rPr><w:t xml:space="preserve"> word</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Loop1"/><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:t>Loops end</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Missing"/></w:pPr><w:r><w:t>Unknown style</w:t></w:r></w:p>
    "#;
    assert_eq!(
        blocks(&raw(body, Some(styles), None)),
        vec![
            b(Plain, "*All slanted*"),
            b(Plain, "Not this *but this*"),
            b(Plain, "Upright"),
            b(Plain, "A ***strong*** word"),
            b(Plain, "Loops end"),
            b(Plain, "Unknown style"),
        ]
    );
}

#[test]
fn headings_from_outline_levels_and_names() {
    let styles = r#"
        <w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:i/></w:rPr></w:style>
        <w:style w:type="paragraph" w:styleId="ChapterTitle"><w:name w:val="Chapter Title"/><w:basedOn w:val="Heading1"/><w:pPr><w:jc w:val="center"/></w:pPr></w:style>
        <w:style w:type="paragraph" w:styleId="berschrift2"><w:name w:val="heading 2"/></w:style>
        <w:style w:type="paragraph" w:styleId="NotHeading"><w:basedOn w:val="Heading1"/><w:pPr><w:outlineLvl w:val="9"/></w:pPr></w:style>
        <w:style w:type="paragraph" w:styleId="IntenseQuote"><w:name w:val="Intense Quote"/><w:rPr><w:i/></w:rPr></w:style>
        <w:style w:type="paragraph" w:styleId="Letter"><w:basedOn w:val="IntenseQuote"/><w:pPr><w:jc w:val="center"/></w:pPr></w:style>
        <w:style w:type="paragraph" w:styleId="BlockText"><w:name w:val="Block Text"/></w:style>
        <w:style w:type="paragraph" w:styleId="Centre"><w:pPr><w:jc w:val="center"/></w:pPr><w:rPr><w:i/></w:rPr></w:style>
    "#;
    let body = r#"
        <w:p><w:pPr><w:pStyle w:val="ChapterTitle"/></w:pPr><w:r><w:t>One</w:t></w:r><w:r><w:br/></w:r><w:r><w:t>Arrival</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="berschrift2"/></w:pPr><w:r><w:t>Localized id</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Heading6"/></w:pPr><w:r><w:t>Id only</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="NotHeading"/></w:pPr><w:r><w:t>Body text</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Heading1"/><w:outlineLvl w:val="9"/></w:pPr><w:r><w:t>Direct body</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Letter"/></w:pPr><w:r><w:t>A letter</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="BlockText"/></w:pPr><w:r><w:t>Block</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Centre"/></w:pPr><w:r><w:t>Centered</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Centre"/><w:jc w:val="left"/></w:pPr><w:r><w:t>Left after all</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t>Direct italic stays</w:t></w:r></w:p>
    "#;
    assert_eq!(
        blocks(&raw(body, Some(styles), None)),
        vec![
            b(Heading(1), "One Arrival"),
            b(Heading(2), "Localized id"),
            b(Heading(6), "Id only"),
            b(Plain, "***Body text***"),
            b(Plain, "***Direct body***"),
            b(Quote, "A letter"),
            b(Quote, "Block"),
            b(Centered, "*Centered*"),
            b(Plain, "[]{.para align=left}*Left after all*"),
            b(Heading(1), "*Direct italic stays*"),
        ]
    );
}

#[test]
fn page_breaks_from_styles_and_sections() {
    let styles = r#"
        <w:style w:type="paragraph" w:styleId="NewPage"><w:pPr><w:pageBreakBefore/></w:pPr></w:style>
        <w:style w:type="paragraph" w:styleId="NewPageChild"><w:basedOn w:val="NewPage"/></w:style>
        <w:style w:type="paragraph" w:styleId="NoNewPage"><w:basedOn w:val="NewPage"/><w:pPr><w:pageBreakBefore w:val="false"/></w:pPr></w:style>
    "#;
    let body = r#"
        <w:p><w:r><w:t>One</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="NewPageChild"/></w:pPr><w:r><w:t>Two</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="NoNewPage"/></w:pPr><w:r><w:t>Same page</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="NewPage"/><w:pageBreakBefore w:val="0"/></w:pPr><w:r><w:t>Direct off</w:t></w:r></w:p>
        <w:p><w:pPr><w:sectPr><w:type w:val="continuous"/></w:sectPr></w:pPr><w:r><w:t>Continuous section</w:t></w:r></w:p>
        <w:p><w:pPr><w:sectPr><w:pgSz w:w="12240"/></w:sectPr></w:pPr><w:r><w:t>Next-page section</w:t></w:r></w:p>
        <w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:lastRenderedPageBreak/><w:t>Three</w:t></w:r><w:r><w:br w:type="page"/></w:r></w:p>
        <w:p><w:r><w:t>Four</w:t></w:r></w:p>
        <w:sectPr><w:type w:val="nextPage"/></w:sectPr>
    "#;
    assert_eq!(
        blocks(&raw(body, Some(styles), None)),
        vec![
            b(Plain, "One"),
            b(PageBreak, ""),
            b(Plain, "Two"),
            b(Plain, "Same page"),
            b(Plain, "Direct off"),
            b(Plain, "Continuous section"),
            b(Plain, "Next-page section"),
            b(PageBreak, ""),
            b(Plain, "Three"),
            b(PageBreak, ""),
            b(Plain, "Four"),
        ]
    );
}

#[test]
fn left_out_and_kept_content() {
    let body = r#"
        <w:p>
          <w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/></w:tabs><w:rPr><w:b/></w:rPr><w:rPrChange><w:rPr><w:i/></w:rPr></w:rPrChange></w:pPr>
          <w:r><w:t xml:space="preserve">Kept </w:t></w:r>
          <w:del w:id="1"><w:r><w:delText>gone </w:delText></w:r></w:del>
          <w:ins w:id="2"><w:r><w:t>new</w:t></w:r></w:ins>
          <w:r><w:t xml:space="preserve"> </w:t></w:r>
          <w:moveFrom><w:r><w:t>moved away</w:t></w:r></w:moveFrom>
          <w:moveTo><w:r><w:t>moved here</w:t></w:r></w:moveTo>
        </w:p>
        <w:p>
          <w:r><w:t xml:space="preserve">Page </w:t></w:r>
          <w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>
          <w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>7</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>
          <w:fldSimple w:instr="NUMPAGES"><w:r><w:t xml:space="preserve"> of 9</w:t></w:r></w:fldSimple>
        </w:p>
        <w:p>
          <w:commentRangeStart w:id="0"/><w:r><w:t>Commented</w:t></w:r><w:commentRangeEnd w:id="0"/>
          <w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference w:id="0"/></w:r>
          <w:r><w:drawing><wp:inline xmlns:wp="x"><w:t>drawing text</w:t></wp:inline></w:drawing></w:r>
          <w:r><mc:AlternateContent><mc:Choice><w:drawing><w:txbxContent><w:p><w:r><w:t>Text box</w:t></w:r></w:p></w:txbxContent></w:drawing></mc:Choice><mc:Fallback><w:pict><w:p><w:r><w:t>Fallback box</w:t></w:r></w:p></w:pict></mc:Fallback></mc:AlternateContent></w:r>
          <w:r><w:rPr><w:vanish/></w:rPr><w:t>hidden</w:t></w:r>
          <w:hyperlink w:history="1"><w:r><w:t xml:space="preserve"> linked</w:t></w:r></w:hyperlink>
          <w:sdt><w:sdtPr><w:alias w:val="x"/><w:placeholder><w:docPart w:val="y"/></w:placeholder></w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve"> control</w:t></w:r></w:sdtContent></w:sdt>
        </w:p>
        <w:p><w:pPr><w:pStyle w:val="TOC1"/></w:pPr><w:r><w:t>Chapter One ...... 1</w:t></w:r></w:p>
        <w:p><w:r><w:t>  trimmed  </w:t></w:r><w:r><w:t xml:space="preserve">  kept  </w:t></w:r><w:r><w:t>&amp; &lt;i&gt; &#8212; &#x2014;</w:t></w:r><w:r><w:noBreakHyphen/><w:t>x</w:t></w:r></w:p>
    "#;
    let doc = read(&raw(body, None, None)).unwrap();
    assert_eq!(doc.warnings.len(), 4);
    for kind in ["Tracked changes", "Comments", "Pictures", "Hidden text"] {
        assert!(doc.warnings.iter().any(|message| message.starts_with(kind)));
    }
    assert!(split::split(&doc, &split::guess_rules(&doc)).warnings.starts_with(&doc.warnings));
    assert_eq!(
        blocks(&raw(body, None, None)),
        vec![
            b(Plain, "Kept new moved here"),
            b(Plain, "Page 7 of 9"),
            b(Plain, "Commented linked control"),
            b(Plain, "trimmed kept & \\<i> — —-x"),
        ]
    );
}

#[test]
fn footnotes_skip_separators() {
    let footnotes = r#"
        <w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>
        <w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:t>sep</w:t></w:r></w:p></w:footnote>
        <w:footnote w:id="1"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> A note</w:t></w:r></w:p><w:p><w:r><w:t>in two paragraphs.</w:t></w:r></w:p></w:footnote>
        <w:footnote w:id="2"><w:p><w:r><w:br w:type="page"/><w:t>Second.</w:t></w:r></w:p></w:footnote>
    "#;
    let body = r#"<w:p><w:r><w:t>Text.</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r><w:r><w:t xml:space="preserve"> More.</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p>"#;
    let doc = read(&raw(body, None, Some(footnotes))).unwrap();
    assert_eq!(doc.blocks, vec![SourceBlock::new(Plain, "Text.[^1] More.[^2]")]);
    assert_eq!(doc.footnotes.len(), 2);
    assert_eq!(doc.footnotes["1"], "A note\n\nin two paragraphs.");
    assert_eq!(doc.footnotes["2"], "Second.");
}

/// Word numbers footnotes and endnotes separately: both can have a 1.
#[test]
fn endnotes_become_footnotes() {
    let body = r#"<w:p><w:r><w:t>One.</w:t><w:endnoteReference w:id="1"/><w:t>Two.</w:t><w:footnoteReference w:id="1"/></w:r></w:p>"#;
    let footnotes = r#"<w:footnote w:id="1"><w:p><w:r><w:t>At the foot.</w:t></w:r></w:p></w:footnote>"#;
    let endnotes = r#"<w:endnote w:type="separator" w:id="0"><w:p/></w:endnote>
        <w:endnote w:id="1"><w:p><w:r><w:endnoteRef/><w:t>At the end.</w:t></w:r></w:p></w:endnote>"#;
    let doc = read(&with_endnotes(body, None, Some(footnotes), Some(endnotes))).unwrap();
    let plan = split::split(&doc, &split::guess_rules(&doc));
    let prose = &plan.chapters[0].scenes[0].prose;
    assert_eq!(prose.trim_end(), "One.[^1]Two.[^2]\n\n[^1]: At the end.\n\n[^2]: At the foot.");
}

#[test]
fn utf16_parts() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?><w:document {NS}><w:body><w:p><w:r><w:t>Zoë</w:t></w:r></w:p></w:body></w:document>"#
    );
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    zip.write_all(&bytes).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert_eq!(blocks(&bytes), vec![b(Plain, "Zoë")]);
}

// ---- Damaged files ------------------------------------------------------

#[test]
fn garbage_is_an_error() {
    assert!(read(b"").is_err());
    assert!(read(b"not a zip at all").is_err());
    let noise: Vec<u8> = (0..4096u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    assert!(read(&noise).is_err());
}

#[test]
fn truncated_files_are_errors_never_hangs_or_panics() {
    let mut note = Footnote::new();
    let note = note.add_content(Paragraph::new().add_run(Run::new().add_text("note")));
    let bytes = pack(
        Docx::new()
            .add_paragraph(
                Paragraph::new()
                    .add_run(Run::new().add_text("Some text ").italic())
                    .add_run(Run::new().add_footnote_reference(note)),
            )
            .add_paragraph(Paragraph::new().add_run(Run::new().add_text("More text."))),
    );
    assert!(read(&bytes).is_ok());
    // Error or not, it mustn't panic.
    for len in (0..bytes.len()).step_by(7) {
        read(&bytes[..len]).ok();
    }
    // A zip whose central directory survives but whose data is damaged.
    let mut damaged = bytes.clone();
    for byte in damaged.iter_mut().skip(40).take(200) {
        *byte ^= 0x5A;
    }
    read(&damaged).ok();
}

#[test]
fn malformed_xml_is_an_error() {
    let err = read(&raw("<w:p><w:r><w:t>Unclosed</w:r></w:p>", None, None)).unwrap_err();
    assert!(err.to_string().contains("word/document.xml"), "{err}");
    // Valid so far, but the document stops in the middle.
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(format!("<w:document {NS}><w:body><w:p><w:r><w:t>Cut off").as_bytes()).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(read(&bytes).is_err());
    assert!(read(&raw("<w:p><w:r><w:t>Fine</w:t></w:r></w:p>", Some("<w:style><w:name></w:style>"), None)).is_err());
}

#[test]
fn a_zip_that_is_not_a_docx() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("hello.txt", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(b"hi").unwrap();
    let err = read(&zip.finish().unwrap().into_inner()).unwrap_err();
    assert!(err.to_string().contains("word/document.xml"), "{err}");
}

// ---- Through the split --------------------------------------------------

#[test]
fn a_docx_manuscript_splits_into_chapters_and_scenes() {
    let mut note = Footnote::new();
    let note = note.add_content(Paragraph::new().add_run(Run::new().add_text("A real place.")));
    let docx = Docx::new()
        .add_style(Style::new("Heading1", StyleType::Paragraph).name("heading 1").outline_lvl(0))
        .add_style(Style::new("Title", StyleType::Paragraph).name("Title"))
        .add_paragraph(Paragraph::new().style("Title").add_run(Run::new().add_text("Harbour")))
        .add_paragraph(Paragraph::new().style("Heading1").add_run(Run::new().add_text("One")))
        .add_paragraph(
            Paragraph::new()
                .add_run(Run::new().add_text("The ship came into "))
                .add_run(Run::new().add_text("Port Calder").italic())
                .add_run(Run::new().add_footnote_reference(note))
                .add_run(Run::new().add_text(".")),
        )
        .add_paragraph(Paragraph::new().align(AlignmentType::Center).add_run(Run::new().add_text("#")))
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("Night fell.")))
        .add_paragraph(Paragraph::new().style("Heading1").add_run(Run::new().add_text("Two")))
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("Morning.")));
    let doc = read(&pack(docx)).unwrap();
    let rules = split::guess_rules(&doc);
    assert_eq!(rules.chapter, ChapterRule::Heading(1));
    assert!(rules.scene_at_breaks);
    let plan = split::split(&doc, &rules);
    let titles: Vec<(&str, Vec<&str>)> =
        plan.chapters.iter().map(|c| (c.title.as_str(), c.scenes.iter().map(|s| s.title.as_str()).collect())).collect();
    assert_eq!(titles, vec![("One", vec!["One – 1", "One – 2"]), ("Two", vec!["Two"])]);
    assert_eq!(plan.chapters[0].scenes[0].prose, "The ship came into *Port Calder*[^1].\n\n[^1]: A real place.\n");
    assert_eq!(plan.chapters[0].scenes[1].prose, "Night fell.\n");
    assert_eq!(plan.warnings, vec!["1 chapter without text was left out: “Harbour”."]);
}

#[test]
fn a_docx_with_chapter_lines() {
    let docx = Docx::new()
        .add_paragraph(Paragraph::new().align(AlignmentType::Center).add_run(Run::new().add_text("CHAPTER ONE")))
        .add_paragraph(
            Paragraph::new().align(AlignmentType::Center).add_run(Run::new().add_text("The Arrival").italic()),
        )
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("Text.")))
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("***")))
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("More.")))
        .add_paragraph(Paragraph::new().page_break_before(true).add_run(Run::new().add_text("Chapter 2")))
        .add_paragraph(Paragraph::new().add_run(Run::new().add_text("Last.")));
    let doc = read(&pack(docx)).unwrap();
    let rules = split::guess_rules(&doc);
    assert_eq!(rules.chapter, ChapterRule::Pattern("Chapter #".into()));
    assert!(rules.scene_at_breaks && !rules.scene_at_page_breaks);
    let plan = split::split(&doc, &rules);
    let titles: Vec<(&str, Vec<&str>)> =
        plan.chapters.iter().map(|c| (c.title.as_str(), c.scenes.iter().map(|s| s.title.as_str()).collect())).collect();
    assert_eq!(
        titles,
        vec![
            ("CHAPTER ONE: The Arrival", vec!["CHAPTER ONE: The Arrival – 1", "CHAPTER ONE: The Arrival – 2"]),
            ("Chapter 2", vec!["Chapter 2"])
        ]
    );
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
}
