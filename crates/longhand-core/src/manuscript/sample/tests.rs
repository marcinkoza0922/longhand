//! Reading order, word boundaries, source offsets and reachable notes.

use std::io::{Cursor, Read};

use super::*;
use crate::export::{self, ManuscriptOptions};
use crate::structure::schema::LevelChange;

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
    p.save_scene_prose(&slug("untitled-scene"), "Other volume.").unwrap();
    p.change_levels(&LevelChange::Series { title: "First".into() }).unwrap();
    let book = p.create_section(&slug("manuscript"), "Sequel", None).unwrap();
    let chapter = p.create_section(&slug("chapter"), "Return", Some(&book)).unwrap();
    let first = p.create_scene(&chapter, "Leave out").unwrap();
    p.save_scene_prose(&first, "Unrevised.[^x]\n\n[^x]: Wrong.").unwrap();
    let id = p.create_scene(&chapter, "Private label").unwrap();
    let prose = "[Mára]{.run highlight=#FFDDAA} *sailed*.\n\n> At **last**.[^a][^c]\n>\n> *Out beyond the harbour*.[^b]\n\n[^a]: High tide.\n[^b]: Spoiler.\n[^c]: Also kept.";
    p.save_scene_prose(&id, prose).unwrap();
    let mut meta = p.scene(&id).unwrap().meta().clone();
    meta.status = SceneStatus::Final;
    p.set_scene_meta(meta).unwrap();
    let selection = Selection { limit: Some(5), min_status: Some(SceneStatus::Revised), ..Default::default() };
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
fn arbitrary_chapters_keep_binder_order_and_drop_unused_divisions_and_breaks() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    p.save_scene_prose(&slug("untitled-scene"), "One.").unwrap();
    for name in ["Two", "Three", "Four"] {
        let part = p.create_section(&slug("part"), name, None).unwrap();
        let chapter = p.create_section(&slug("chapter"), name, Some(&part)).unwrap();
        let id = p.create_scene(&chapter, name).unwrap();
        p.save_scene_prose(&id, &format!("::: centered\n{name}.[^n]\n:::\n\n[^n]: A note.")).unwrap();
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
