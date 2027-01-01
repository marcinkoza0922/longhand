//! Reader copies through snapshot, comparison, annotation save and reopen.

use std::io::{Cursor, Write as _};

use super::*;
use crate::annotation::{ApplyError, Kind, Status};
use crate::export::{self, ManuscriptOptions};
use crate::manuscript::sample::{Sample, Selection};
use crate::vcs::Vcs;

fn docx(body: &str, comments: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, part) in [
        ("word/document.xml", format!("<w:document xmlns:w='urn:test'><w:body>{body}</w:body></w:document>")),
        ("word/comments.xml", format!("<w:comments xmlns:w='urn:test'>{comments}</w:comments>")),
    ] {
        zip.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(part.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn lines(text: &str) -> Vec<u8> {
    docx(&text.lines().map(|s| format!("<w:p><w:r><w:t>{s}</w:t></w:r></w:p>")).collect::<String>(), "")
}

fn setup(text: &str) -> (tempfile::TempDir, Project, Slug) {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Port").unwrap();
    let id = p.structure.documents().next().unwrap().clone();
    p.save_document_prose(&id, text).unwrap();
    (dir, p, id)
}

fn record(p: &Project, limit: Option<usize>) -> (Snapshot, Vec<u8>) {
    let mut vcs = Vcs::open_or_init(p.root()).unwrap();
    let author = vcs.author("Writer");
    let limits = &p.manifest.versioning;
    let (mut draft, _) = vcs.prepare_snapshot("For Jo", &author, limits).unwrap();
    let sample = Sample::new(p, None, &Selection { standard: true, limit, ..Default::default() }).unwrap();
    let actual = export::docx(&sample.book, &ManuscriptOptions::default()).unwrap();
    draft.submission = Some(submission::Summary {
        manuscript: None,
        title: "Port".into(),
        byline: String::new(),
        language: "en".into(),
        preset: "Submission".into(),
        format: "docx".into(),
        layout: "standard".into(),
        paper: None,
        font: None,
        contact_included: false,
        include_images: Some(false),
        highlights: false,
        cover_blake3: None,
        min_status: None,
        selection: String::new(),
        limit,
        words: sample.book.word_count(),
        chapters: sample.chapters.iter().map(|c| c.title.clone()).collect(),
        partial: sample.stopped,
        output_blake3: submission::fingerprint(&actual),
        sent_at: None,
    });
    let record = submission::Record { draft: draft.clone(), paragraphs: sample.chapters };
    vcs.record_submission(&record, &author, limits).unwrap();
    (draft, actual)
}

fn preview(p: &Project, draft: &Snapshot, bytes: &[u8]) -> Comparison {
    Current::capture(p, draft.clone()).unwrap().compare(bytes).unwrap()
}

fn groups(c: &Comparison) -> Vec<Group> {
    c.items.iter().map(|item| item.group).collect()
}

#[test]
fn plain_tracked_and_comment_with_one_edit_already_made() {
    let sent = "Mára *walked* home.[^a]\n\nI waited here.\n\nA long cold night.\n\nThe door shut.\n\n[^a]: Late.";
    let (_dir, mut p, id) = setup(sent);
    let (draft, actual) = record(&p, None);
    assert!(preview(&p, &draft, &actual).items.is_empty());
    let current = sent.replace("door", "gate");
    p.save_document_prose(&id, &current).unwrap();
    let mut existing = p.annotations(&id);
    let mark = existing.add(Annotation::new(Kind::ReaderHighlight, "human"), Some(0..5), &current);
    p.set_annotations(&id, existing).unwrap();
    let returned = docx(
        "<w:p><w:commentRangeStart w:id='0'/><w:r><w:t>Mára</w:t></w:r><w:commentRangeEnd w:id='0'/>
         <w:r><w:t> </w:t></w:r><w:del w:author='Jo'><w:r><w:delText>walked</w:delText></w:r></w:del>
         <w:ins w:author='Jo' w:date='2026-10-18T14:00:00Z'><w:r><w:t>ran</w:t></w:r></w:ins>
         <w:r><w:t> home.</w:t></w:r></w:p>
         <w:p><w:r><w:t>I waited right here.</w:t></w:r></w:p>
         <w:p><w:r><w:t>A </w:t></w:r><w:del w:author='Kim'><w:r><w:delText>long </w:delText></w:r></w:del>
         <w:r><w:t>cold night.</w:t></w:r></w:p>
         <w:p><w:r><w:t>The gate shut.</w:t></w:r></w:p>
         <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Skipped.</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
         <w:p><w:r><w:drawing/></w:r></w:p>",
        "<w:comment w:id='0' w:author='Pat'><w:p><w:r><w:t>Who?</w:t></w:r></w:p></w:comment>",
    );
    let c = preview(&p, &draft, &returned);
    assert_eq!(groups(&c), [Group::Edit, Group::Edit, Group::Edit, Group::Comment, Group::AlreadyApplied]);
    assert_eq!(c.warnings.len(), 2);
    assert_eq!(c.items[0].author, "Jo");
    assert_eq!(c.items[2].author, "Kim");
    assert_eq!(c.items[3].comment.as_deref(), Some("Who?"));
    let choices = BTreeMap::from([(0, 0), (1, 0), (3, 0)]);
    assert_eq!(c.bring_into_review(&mut p, &choices).unwrap(), 3);
    let mut p = Project::open(p.root()).unwrap();
    assert_eq!(p.document(&id).unwrap().prose(), current);
    let mut notes = p.annotations(&id);
    assert_eq!(notes.range(&mark), Some(0..5));
    let first = notes.iter().find(|(a, _)| a.author == "reader:Jo").unwrap().0;
    let (span, value) = notes.suggestion_edit(&first.id, &current).unwrap();
    assert_eq!(current[span.clone()].to_owned(), "walked");
    assert_eq!(first.created, "2026-10-18T14:00:00Z");
    assert_eq!(value, "ran");
    let mut applied = current.clone();
    applied.replace_range(span, &value);
    assert_eq!(applied, current.replace("*walked*", "*ran*"));
    let insertion = notes.iter().find(|(a, _)| a.author == "reader:Reader").unwrap().0.id.clone();
    let (span, value) = notes.suggestion_edit(&insertion, &current).unwrap();
    assert!(span.is_empty());
    let mut inserted = current.clone();
    inserted.replace_range(span.clone(), &value);
    assert!(inserted.contains("waited right here."));
    notes.apply_edit(span.clone(), value.len());
    notes.reanchor(&inserted);
    assert_eq!(notes.suggestion_edit(&insertion, &inserted), Err(ApplyError::StaleReturn));
    let mut notes = p.annotations(&id);
    notes.set_status(&insertion, Status::Rejected);
    p.set_annotations(&id, notes).unwrap();
    assert_eq!(c.bring_into_review(&mut p, &choices).unwrap(), 0);
    assert_eq!(
        groups(&preview(&p, &draft, &returned)),
        [Group::Edit, Group::AlreadyApplied, Group::Imported, Group::Imported, Group::Imported,]
    );
}

#[test]
fn changed_words_block_edits_and_comments_can_be_placed_separately() {
    let (_dir, mut p, id) = setup("The red house.");
    let (draft, _) = record(&p, None);
    p.save_document_prose(&id, "The blue house.").unwrap();
    let returned = docx(
        "<w:p><w:r><w:t>The </w:t></w:r><w:commentRangeStart w:id='7'/>
        <w:r><w:t>green</w:t></w:r><w:commentRangeEnd w:id='7'/><w:r><w:t> house.</w:t></w:r></w:p>",
        "<w:comment w:id='7' w:author='Pat'><w:p><w:r><w:t>Check.</w:t></w:r></w:p></w:comment>",
    );
    let mut c = preview(&p, &draft, &returned);
    assert_eq!(groups(&c), [Group::Conflict, Group::Conflict]);
    assert!(c.items.iter().all(|i| i.places.is_empty() && i.current == "The blue house."));
    assert_eq!(c.items[0].sent, "The red house.");
    assert_eq!(c.items[0].returned, "The green house.");
    let place = c.selection(&id, 4..8).unwrap();
    assert!(!c.place_comment(0, place.clone()));
    assert!(c.place_comment(1, place));
    assert_eq!(c.bring_into_review(&mut p, &BTreeMap::from([(1, 0)])).unwrap(), 1);
    assert_eq!(p.annotations(&id).iter().next().unwrap().1, Some(&(4..8)));
    assert_eq!(p.document(&id).unwrap().prose(), "The blue house.");
}

#[test]
fn repeats_offer_a_choice_and_unmatched_text_and_missing_chapters_never_delete() {
    let (_dir, mut p, id) = setup("Again now.\n\nAgain now.\n\nWe stayed.");
    let chapter = p.create_chapter("South").unwrap();
    let other = p.append_document(&chapter, "South").unwrap();
    p.save_document_prose(&other, "We stayed.").unwrap();
    let (draft, _) = record(&p, None);
    let c = preview(&p, &draft, &lines("Again soon.\nAgain now.\nWe stayed.\nUnrelated."));
    assert_eq!(groups(&c), [Group::Ambiguous, Group::Unmatched]);
    assert_eq!(c.items[0].places.len(), 2);
    assert_eq!(c.bring_into_review(&mut p, &BTreeMap::from([(0, 1)])).unwrap(), 1);
    assert_eq!(p.annotations(&id).iter().next().unwrap().1.unwrap().start, 18);
    assert!(p.annotations(&other).is_empty());
}

#[test]
fn partial_after_split_and_reorder_requires_confirmation_and_checks_disk() {
    let text = "Early morning.\n\nThe ship came.\n\nBeyond the sample.";
    let (_dir, mut p, id) = setup(text);
    let (draft, _) = record(&p, Some(5));
    let second = p.split_document(&id, text.find("The ship").unwrap(), "Later").unwrap();
    let chapter = p.structure.sections[0].id.clone();
    p.place_document(&second, Some((&chapter, 0))).unwrap();
    let returned = lines("Early morning.\nThe ship sailed.");
    let c = preview(&p, &draft, &returned);
    assert_eq!(groups(&c), [Group::Ambiguous]);
    assert_eq!(c.items[0].places[0].scene, second);
    let choice = BTreeMap::from([(0, 0)]);
    assert_eq!(c.bring_into_review(&mut p, &choice).unwrap(), 1);
    assert_eq!(p.annotations(&second).iter().count(), 1);
    assert!(p.document(&second).unwrap().prose().contains("Beyond the sample."));
    let c = preview(&p, &draft, &lines("Early evening.\nThe ship came."));
    std::fs::write(p.document_path(&id), "concurrent edit").unwrap();
    assert!(c.bring_into_review(&mut p, &choice).is_err());
    assert!(p.annotations(&id).is_empty());
}

#[test]
fn point_between_paragraphs_and_non_overlapping_writer_change() {
    let (_dir, mut p, id) = setup("On Monday he walked home.\n\nThe end.");
    let (draft, _) = record(&p, None);
    let c = preview(&p, &draft, &lines("On Monday he walked home.\nExtra line.\nThe end."));
    assert_eq!(groups(&c), [Group::Edit]);
    assert!(c.items[0].places[0].range.is_empty());
    p.save_document_prose(&id, "On Tuesday he walked home.\n\nThe end.").unwrap();
    assert!(c.bring_into_review(&mut p, &BTreeMap::from([(0, 0)])).is_err());
    let c = preview(&p, &draft, &lines("On Monday he ran home.\nThe end."));
    assert_eq!(groups(&c), [Group::Edit]);
    let choice = BTreeMap::from([(0, 0)]);
    c.bring_into_review(&mut p, &choice).unwrap();
    let mut set = p.annotations(&id);
    let key = set.iter().next().unwrap().0.id.clone();
    let text = "On Tuesday he walks home.\n\nThe end.";
    set.apply_edit(set.range(&key).unwrap(), 5);
    set.reanchor(text);
    assert_eq!(set.suggestion_edit(&key, text), Err(ApplyError::StaleReturn));
}

#[test]
fn missing_history_or_broken_package_is_an_error_without_writes() {
    let (_dir, p, id) = setup("Here.");
    let (draft, bytes) = record(&p, None);
    assert!(Current::capture(&p, draft.clone()).unwrap().compare(b"broken").is_err());
    std::fs::rename(p.root().join(".git"), p.root().join("history")).unwrap();
    assert!(Current::capture(&p, draft).unwrap().compare(&bytes).is_err());
    assert!(p.annotations(&id).is_empty());
}

#[test]
fn tracked_spans_disambiguate_repeated_words_and_allow_in_word_insertions() {
    let (_dir, p, _) = setup("Wait wait wait here.\n\nThe wind rose.");
    let (draft, _) = record(&p, None);
    let bytes = docx(
        "<w:p><w:r><w:t>Wait </w:t></w:r>
        <w:del w:author='Jo'><w:r><w:delText>wait </w:delText></w:r></w:del>
        <w:r><w:t>wait here.</w:t></w:r></w:p>
        <w:p><w:r><w:t>The wind</w:t></w:r>
        <w:ins w:author='Lee'><w:r><w:t>s</w:t></w:r></w:ins>
        <w:r><w:t> rose.</w:t></w:r></w:p>",
        "",
    );
    let c = preview(&p, &draft, &bytes);
    assert_eq!(groups(&c), [Group::Edit, Group::Edit]);
    assert_eq!(c.items[0].author, "Jo");
    assert_eq!(c.items[0].places[0].range, 5..10);
    let point = &c.items[1].places[0];
    assert!(point.range.is_empty());
    assert_eq!(point.context, "The wind⟦⟧ rose.");
    assert_eq!(point.replacement.as_deref(), Some("s"));
}

#[test]
fn a_returned_chapter_uses_its_heading_and_mixed_edits_count_once() {
    let (_dir, mut p, _) = setup("The grey fox left.");
    let chapter = p.create_chapter("East").unwrap();
    let east = p.append_document(&chapter, "Parade").unwrap();
    p.save_document_prose(&east, "The grey fox left.").unwrap();
    let (draft, _) = record(&p, None);
    let bytes = docx(
        "<w:p><w:pPr><w:pStyle w:val='Heading1'/></w:pPr><w:r><w:t>East</w:t></w:r></w:p>
        <w:p><w:r><w:t>The red fox </w:t></w:r>
        <w:del w:author='Lee'><w:r><w:delText>left</w:delText></w:r></w:del>
        <w:ins w:author='Lee'><w:r><w:t>stayed</w:t></w:r></w:ins>
        <w:r><w:t>.</w:t></w:r></w:p>",
        "",
    );
    let c = preview(&p, &draft, &bytes);
    assert_eq!(groups(&c), [Group::Edit, Group::Edit]);
    assert_eq!(c.items[0].author, "Reader");
    assert_eq!(c.items[1].author, "Lee");
    assert!(c.items.iter().all(|item| item.places[0].scene == east));
}

#[test]
fn changed_comment_quote_in_writer_text_and_entirely_inserted_line_are_never_replacements() {
    let (_dir, mut p, id) = setup("A white boat.\n\nCalm night.");
    let (draft, _) = record(&p, None);
    p.save_document_prose(&id, "A blue boat.\n\nCalm night.").unwrap();
    let bytes = docx(
        "<w:p><w:r><w:t>A </w:t></w:r><w:commentRangeStart w:id='2'/>
        <w:r><w:t>white</w:t></w:r><w:commentRangeEnd w:id='2'/><w:r><w:t> boat.</w:t></w:r></w:p>
        <w:p><w:ins w:author='J'><w:r><w:t>An entirely different line.</w:t></w:r></w:ins></w:p>",
        "<w:comment w:id='2' w:author='Sam'><w:p><w:r><w:t>Why white?</w:t></w:r></w:p></w:comment>",
    );
    let c = preview(&p, &draft, &bytes);
    assert_eq!(groups(&c), [Group::Conflict, Group::Unmatched]);
    assert_eq!(c.items[0].current, "A blue boat.");
    assert!(c.items.iter().all(|i| i.places.is_empty()));
}
