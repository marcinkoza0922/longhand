//! Drafting follows local hints, including mixed storage and special sections.

use super::*;
use crate::structure::{Opening, SectionRole};

fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let p = Project::create(dir.path(), "Draft").unwrap();
    (dir, p)
}

#[test]
fn files_and_folders_vote_together() {
    let (_dir, mut p) = project();
    let act = p.new_folder("Act", None, None, Some(Hint::Act)).unwrap();
    let parent = Some(&act);
    p.new_folder("One", parent, None, Some(Hint::Chapter)).unwrap();
    p.new_folder("Extras", parent, None, Some(Hint::Group)).unwrap();
    p.new_document("Intro", parent, None, Some(Hint::Prologue), "", |_| {}).unwrap();
    p.new_document("Notes", parent, None, None, "", |_| {}).unwrap();
    assert_eq!(p.smart_hint(parent), Some(Hint::Chapter));
    p.create_document(SectionRole::Scene, "Two", parent, None, "", |_| {}).unwrap();
    assert_eq!(p.smart_hint(parent), None);
    p.create_document(SectionRole::Chapter, "Three", parent, None, "", |_| {}).unwrap();
    assert_eq!(p.smart_hint(parent), Some(Hint::Chapter));
}

#[test]
fn chapter_titles_count_only_preceding_items_in_the_numbering_scope() {
    let (_dir, mut p) = project();
    let book = p.create_folder(SectionRole::Manuscript, "Novel", None).unwrap();
    let first = p.new_folder("First", Some(&book), None, Some(Hint::Act)).unwrap();
    p.new_folder("The Quay", Some(&first), None, Some(Hint::Chapter)).unwrap();
    let second = p.new_folder("Second", Some(&book), None, Some(Hint::Act)).unwrap();
    let arrival = p.new_document("Arrival", Some(&second), None, Some(Hint::Chapter), "Start.", |_| {}).unwrap();
    let lantern = p.new_folder("The Lantern", Some(&second), None, Some(Hint::Chapter)).unwrap();
    let next = p.start_draft_peer(&arrival, Some(Hint::Chapter)).unwrap();
    assert_eq!(p.document(&next).unwrap().meta().title, "Chapter 3");
    p.manifest.manuscript.numbering_scope = NumberingScope::DirectParent;
    let next = p.start_draft_peer(&arrival, Some(Hint::Chapter)).unwrap();
    assert_eq!(p.document(&next).unwrap().meta().title, "Chapter 2");
    assert_eq!(p.structure.section(&lantern).unwrap().title, "The Lantern");
    assert_eq!(p.document(&arrival).unwrap().meta().title, "Arrival");
}

#[test]
fn proposed_acts_determine_auto_roles_of_their_children() {
    let (_dir, mut p) = project();
    let act = p.new_folder("Act III", None, None, None).unwrap();
    let doc = p.new_document("The Audience", Some(&act), None, None, "End.", |_| {}).unwrap();
    let end = p.new_document("Denouement", Some(&act), None, None, "", |_| {}).unwrap();
    let book_club = p.new_folder("Book Club", None, None, None).unwrap();
    let section = p.new_folder("Section 1", Some(&book_club), None, None).unwrap();
    let suggestions = p.suggested_hints(None);
    assert!(suggestions.contains(&(section, Some(Hint::Section))));
    assert!(suggestions.contains(&(act, Some(Hint::Act))));
    assert!(suggestions.contains(&(p.structure.section_of(&doc).unwrap().id.clone(), Some(Hint::Chapter))));
    assert!(suggestions.contains(&(p.structure.section_of(&end).unwrap().id.clone(), Some(Hint::Denouement))));
    assert!(!suggestions.contains(&(book_club, Some(Hint::Book))));
}

#[test]
fn special_placement_never_changes_the_act_path() {
    for mask in 0..8 {
        let (_dir, mut p) = project();
        let mut acts = Vec::new();
        for (index, hint) in [Hint::Prologue, Hint::Denouement, Hint::Epilogue].into_iter().enumerate() {
            let act = p.new_folder("Act", None, None, Some(Hint::Act)).unwrap();
            let parent = (mask & (1 << index) != 0).then_some(&act);
            p.new_document(hint.name(), parent, None, Some(hint), "", |_| {}).unwrap();
            let folder = p.new_folder("Chapter", Some(&act), None, Some(Hint::Chapter)).unwrap();
            let doc = p.new_document("Here", Some(&folder), None, None, "", |_| {}).unwrap();
            assert_eq!(p.drafting_hint(&doc), Some(Hint::Scene));
            assert_eq!(p.drafting_levels(&doc).unwrap(), [Hint::Act, Hint::Chapter]);
            acts.push(doc);
        }
        let first = acts.first().unwrap();
        let doc = p.start_draft_peer(first, Some(Hint::Act)).unwrap();
        assert_eq!(p.drafting_levels(&doc).unwrap(), [Hint::Act, Hint::Chapter, Hint::Scene]);
    }
}

#[test]
fn ambiguous_ancestors_leave_local_peers_available() {
    let (_dir, mut p) = project();
    for ancestor in [Hint::Act, Hint::Chapter] {
        let outer = p.new_folder("Outer", None, None, Some(ancestor)).unwrap();
        let inner = p.new_folder("Inner", Some(&outer), None, Some(Hint::Act)).unwrap();
        let doc = p.new_document("Text", Some(&inner), None, Some(Hint::Scene), "", |_| {}).unwrap();
        let message = p.start_draft_peer(&doc, Some(Hint::Act)).unwrap_err().to_string();
        assert!(message.contains("Outer") && message.contains("Inner"));
        p.start_draft_peer(&doc, Some(Hint::Scene)).unwrap();
    }
}

#[test]
fn reveal_preserves_the_scene_and_starts_a_new_run() {
    let (_dir, mut p) = project();
    let ch = p.new_folder("Chapter", None, None, Some(Hint::Chapter)).unwrap();
    let parent = Some(&ch);
    p.new_document("Before", parent, None, Some(Hint::Scene), "Before.", |_| {}).unwrap();
    let doc = p.new_document("Middle", parent, None, Some(Hint::Scene), "One. Two.", |_| {}).unwrap();
    p.new_document("After", parent, None, Some(Hint::Scene), "After.", |_| {}).unwrap();
    let scene = p.structure.section_of(&doc).unwrap().id.clone();
    p.set_navigation(&scene, Opening::Recto, false).unwrap();
    let tail = p.split_draft(&doc, Some(5), "Tail", Split::Reveal).unwrap();
    let folder = p.structure.section(&scene).unwrap();
    assert_eq!(folder.opening, Opening::Recto);
    assert!(!folder.show_in_contents);
    assert_eq!(folder.title, "Middle");
    assert_eq!(folder.hint, Some(Hint::Scene));
    assert_eq!(p.structure.section_of(&tail).unwrap().opening, Opening::RevealAfterPageTurn);
    let first = p.structure.section_of(&doc).unwrap().id.clone();
    assert_eq!(p.structure.documents_in(&scene).collect::<Vec<_>>(), [&doc, &tail]);
    let check = |p: &Project, joined| {
        let plan = CollationPlan::default_for(p, None);
        let chapter = plan.chapters.iter().find(|c| c.id == ch).unwrap();
        let continuations = chapter.scenes.iter().filter(|s| s.continue_prev).map(|s| &s.id).collect::<Vec<_>>();
        assert_eq!(continuations, if joined { vec![&tail] } else { vec![] });
    };
    check(&p, true);
    let status = crate::scene::DocumentStatus::Final;
    let before = p.structure.documents_in(&ch).next().unwrap().clone();
    for id in [before, tail.clone()] {
        let mut meta = p.document(&id).unwrap().meta().clone();
        meta.status = status;
        p.set_document_meta(meta).unwrap();
    }
    let options = crate::manuscript::BookOptions { min_status: Some(status) };
    let book = crate::manuscript::Book::from_project(&p, None, &options).unwrap();
    let chapter = book.chapters.iter().find(|c| c.id == ch).unwrap();
    assert_eq!(chapter.written_scenes().count(), 2);
    p.save_document_prose(&doc, "").unwrap();
    check(&p, false);
    p.structure.section_mut(&first).unwrap().excluded = true;
    check(&p, false);
}
