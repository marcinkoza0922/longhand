//! Reading order, word boundaries, source offsets and reachable notes.

use std::io::{Cursor, Read};

use super::*;
use crate::annotation::{Annotation, Kind};
use crate::collation::{CollationOverrides, CollationPlan, CollationRole, DraftMarkCounts};
use crate::export::{self, ManuscriptOptions};

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive.by_name(name).unwrap().read_to_string(&mut text).unwrap();
    text
}

#[test]
fn capped_sequel_filters_before_counting_and_remaps_reachable_notes() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Series").unwrap();
    p.save_document_prose(&slug("untitled-scene"), "Other volume.").unwrap();
    p.convert_to_series("First").unwrap();
    let book = p.create_section(&slug("manuscript"), "Sequel", None).unwrap();
    let chapter = p.create_section(&slug("chapter"), "Return", Some(&book)).unwrap();
    let first = p.append_document(&chapter, "Leave out").unwrap();
    p.save_document_prose(&first, "Unrevised.[^x]\n\n[^x]: Wrong.").unwrap();
    let id = p.append_document(&chapter, "Private label").unwrap();
    let prose = "[Mára]{.run highlight=#FFDDAA} *sailed*.\n\n> At **last**.[^a][^c]\n>\n> *Out beyond the harbour*.[^b]\n\n[^a]: High tide.\n[^b]: Spoiler.\n[^c]: Also kept.";
    p.save_document_prose(&id, prose).unwrap();
    let mut meta = p.document(&id).unwrap().meta().clone();
    meta.status = DocumentStatus::Final;
    p.set_document_meta(meta).unwrap();
    let selection = Selection { limit: Some(5), min_status: Some(DocumentStatus::Revised), ..Default::default() };
    for standard in [true, false] {
        let options = Selection { standard, ..selection.clone() };
        let preview = Sample::new(&p, Some(&book), &options).unwrap();
        assert_eq!((preview.filtered, preview.book.word_count(), preview.book.notes.len()), (1, 4, 2));
        assert!(preview.chapters[0].partial && preview.stopped);
        let scene = preview.scenes().next().unwrap();
        assert_eq!(scene.id, id);
        assert!(scene.marker.is_none());
        assert_eq!(scene.paragraphs[0].text, "Mára sailed.");
        assert_eq!(prose[scene.paragraphs[0].source.clone()].trim(), "[Mára]{.run highlight=#FFDDAA} *sailed*.");
        assert_eq!(scene.paragraphs[1].with_marks(), "At last.[1][2]");
        assert_eq!(prose[scene.paragraphs[1].source.clone()].trim(), "At **last**.[^a][^c]");
        assert_eq!(scene.notes[1].paragraphs[0].text, "Also kept.");
        assert_eq!(prose[scene.notes[1].paragraphs[0].source.clone()].trim(), "Also kept.");
        let docx = export::docx(&preview.book, &ManuscriptOptions { draft: !standard, ..Default::default() }).unwrap();
        let body = part(&docx, "word/document.xml");
        assert!(body.contains("Mára") && body.contains("sailed") && body.contains("<w:i") && body.contains("last"));
        let notes = part(&docx, "word/footnotes.xml");
        assert!(notes.contains("High tide.") && notes.contains("Also kept."));
        for text in [body, notes, export::markdown(&preview.book)] {
            for excluded in
                ["Other volume", "private-label", "Private label", "beyond", "Spoiler", "Unrevised", "FFDDAA"]
            {
                assert!(!text.contains(excluded), "{excluded} in {text}");
            }
        }
    }
    let tiny = Selection { limit: Some(1), ..selection };
    assert!(Sample::new(&p, Some(&book), &tiny).unwrap_err().to_string().contains("first paragraph"));
}

#[test]
fn sampled_body_and_note_ranges_include_removed_highlight_delimiters() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "Harbour").unwrap();
    let body = "[É]{.run highlight=#FFDDAA}[té]{.run highlight=#AABBCC}";
    let note = "[海]{.run highlight=#FFDDAA}";
    let prose = format!("{body}\n\nTide.[^n]\n\nToo late.\n\n[^n]: {note}");
    project.save_document_prose(&slug("untitled-scene"), &prose).unwrap();

    let selection = Selection { limit: Some(2), ..Default::default() };
    let sample = Sample::new(&project, None, &selection).unwrap();
    let scene = sample.scenes().next().unwrap();
    assert!(sample.stopped);
    assert_eq!(scene.paragraphs.len(), 2);
    assert_eq!(scene.paragraphs[0].text, "Été");
    assert_eq!(scene.paragraphs[0].source, 0..body.len() + 1);
    assert_eq!(scene.paragraphs[1].with_marks(), "Tide.[1]");
    let footnote = &scene.notes[0].paragraphs[0];
    assert_eq!(footnote.text, "海");
    assert_eq!(&prose[footnote.source.clone()], note);
}

#[test]
fn export_warns_once_per_mark_intersecting_the_sample_and_its_reachable_notes() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let id = slug("untitled-scene");
    let prose = "First line.[^a]\n\nSecond line.\n\nThird line.[^b]\n\n[^a]: Kept.\n[^b]: Omitted.";
    p.save_document_prose(&id, prose).unwrap();
    let mut marks = p.annotations(&id);
    for (kind, text) in [(Kind::Todo, "Third"), (Kind::Provisional, "Omitted")] {
        let start = prose.find(text).unwrap();
        marks.add(Annotation::new(kind, "me"), Some(start..start + text.len()), prose);
    }
    p.set_annotations(&id, marks.clone()).unwrap();
    let cut = Selection { limit: Some(4), ..Default::default() };
    assert!(Sample::new(&p, None, &cut).unwrap().draft_marks.is_empty());
    let start = prose.find("Kept").unwrap();
    marks.add(Annotation::new(Kind::Provisional, "me"), Some(start..start + 4), prose);
    marks.add(Annotation::new(Kind::Todo, "me"), Some(0..prose.find("Third").unwrap() + 1), prose);
    marks.add(Annotation::new(Kind::Todo, "me"), None, prose);
    p.set_annotations(&id, marks).unwrap();
    for limit in [2, 4] {
        let sample = Sample::new(&p, None, &Selection { limit: Some(limit), ..Default::default() }).unwrap();
        assert_eq!(sample.draft_marks, DraftMarkCounts { todo: 1, provisional: 1 });
    }
    let all = Sample::new(&p, None, &Selection::default()).unwrap();
    assert_eq!(all.draft_marks, DraftMarkCounts { todo: 2, provisional: 2 });
}

#[test]
fn continued_scenes_keep_their_own_source_ranges_and_marks_without_adding_a_break() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    p.save_document_prose(&slug("untitled-scene"), "Start.").unwrap();
    let second = p.append_document(&slug("chapter-1"), "Next").unwrap();
    let prose = "Continued.[^a]\n\n[^a]: Note.";
    p.save_document_prose(&second, prose).unwrap();
    let mut marks = p.annotations(&second);
    marks.add(Annotation::new(Kind::Todo, "me"), Some(0..9), prose);
    p.set_annotations(&second, marks).unwrap();
    let mut choices = CollationOverrides::default();
    choices.designations.insert(second.clone(), CollationRole::Continue);
    let plan = CollationPlan::build(&p, &choices);
    let sample = Sample::from_collation_with_styles(&p, &plan, &Selection::default(), &Default::default()).unwrap();
    assert_eq!(sample.draft_marks.todo, 1);
    assert_eq!(sample.book.chapters[0].scenes.len(), 1);
    let continued = &sample.chapters[0].scenes[1];
    assert_eq!(continued.id, second);
    assert!(continued.marker.is_none());
    assert_eq!(continued.paragraphs[0].source.start, 0);
    assert_eq!(continued.notes[0].paragraphs[0].text, "Note.");
}

#[test]
fn arbitrary_chapters_keep_binder_order_and_drop_unused_divisions_and_breaks() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    p.save_document_prose(&slug("untitled-scene"), "One.").unwrap();
    for name in ["Two", "Three", "Four"] {
        let part = p.create_section(&slug("part"), name, None).unwrap();
        let chapter = p.create_section(&slug("chapter"), name, Some(&part)).unwrap();
        let id = p.append_document(&chapter, name).unwrap();
        p.save_document_prose(&id, &format!("::: centered\n{name}.[^n]\n:::\n\n[^n]: A note.")).unwrap();
    }
    let selection = Selection { chapters: "4, 2-3, 3".into(), limit: Some(2), ..Default::default() };
    let preview = Sample::new(&p, None, &selection).unwrap();
    assert_eq!(preview.prose().map(Paragraph::with_marks).collect::<Vec<_>>(), ["Two.[1]", "Three.[2]"]);
    assert_eq!(preview.book.divisions.len(), 2);
    assert_eq!(preview.chapters[0].divisions, ["Two"]);
    assert_eq!(preview.book.notes[1].chapter, 1);
    assert!(preview.stopped && !preview.chapters[1].partial);
    assert_eq!(preview.chapters[1].number, 3);
    for chapters in ["0", "5", "1-0", "-1", "1,", "2-9999999999"] {
        assert!(Sample::new(&p, None, &Selection { chapters: chapters.into(), ..Default::default() }).is_err());
    }
    let mut complete = Sample::new(&p, None, &Selection::default()).unwrap();
    assert_eq!(complete.chapters.len(), 4);
    complete.book.chapters[0].title.clear();
    let markdown = export::markdown(&complete.book);
    assert!(markdown.contains("<!-- chapter -->") && !markdown.contains("chapter-1"));
}
