//! Check knowledge in the live inspector, preview a move, then review a
//! changed scene without letting an old comparison acknowledge newer text.

use gpui::TestAppContext;
use longhand_core::story::continuity::Answer;
use longhand_core::story::records::{Anchor, Change, CharacterStates, Fact, KnowledgeState, READER, RecordRef};

use super::{BinderRef, Novel, init, scene, slug, start};
use crate::inspector::Subject;

fn novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let book = start(cx, &[("untitled-scene", "She waited."), ("harbour", "The bell rang.")]);
    book.workspace.update(book.cx, |ws, cx| {
        let p = &mut ws.project;
        let pov = p.create_entity(&slug("character"), "Mara").unwrap();
        let mut meta = p.document(&slug("untitled-scene")).unwrap().meta().clone();
        meta.pov = Some(pov);
        p.set_document_meta(meta).unwrap();
        let id = p.create_record::<Fact>("The secret").unwrap();
        let mut fact = p.record::<Fact>(&id).unwrap().clone();
        fact.states = vec![
            CharacterStates {
                who: "mara".into(),
                changes: vec![Change::new(KnowledgeState::Suspects, Anchor::Start)],
                extra: Default::default(),
            },
            CharacterStates {
                who: READER.into(),
                changes: vec![Change::new(KnowledgeState::Knows, Anchor::Scene(slug("harbour")))],
                extra: Default::default(),
            },
        ];
        p.save_record(fact).unwrap();
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book
}

fn answers(book: &mut Novel<'_>) -> Vec<Answer> {
    book.workspace.read_with(book.cx, |ws, cx| {
        let Subject::Document(info) = ws.inspector.read(cx).subject() else { panic!("scene inspector") };
        info.continuity.facts[0].states.iter().map(|s| s.answer).collect()
    })
}

fn stale(book: &mut Novel<'_>) -> bool {
    book.workspace.read_with(book.cx, |ws, _| ws.project.staleness(&RecordRef::Fact(slug("the-secret"))).is_some())
}

#[gpui::test]
fn follows_the_selection_and_opens_evidence_and_fact(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-3");
    book.click("inspector-tab-story");
    assert!(book.drawn("section-continuity"));
    assert_eq!(answers(&mut book), [Answer::State(KnowledgeState::Suspects), Answer::State(KnowledgeState::Unaware)]);
    book.keys("ctrl-2 ctrl-alt-v o backspace end z end");
    assert!(book.drawn("inspector-hide"));
    assert_eq!(book.selected(), Some(scene("storm")));
    assert_eq!(answers(&mut book), [Answer::State(KnowledgeState::Knows)]);
    book.click("evidence-scene:harbour");
    assert_eq!(book.at().0, Some(scene("harbour")));
    book.click("continuity-fact-the-secret");
    assert_eq!(book.at().0, Some(BinderRef::Fact(slug("the-secret"))));
}

#[gpui::test]
fn preview_cancels_then_confirms_one_undoable_move(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    let old = book.order();
    book.keys("ctrl-alt-v c");
    book.keys("ctrl-alt-i");
    book.keys("home right alt-up");
    assert!(book.drawn("continuity-preview"));
    book.keys("ctrl-shift-p");
    assert!(crate::picker::testing::rows(book.cx).is_empty());
    assert!(book.drawn("continuity-preview"));
    assert_eq!(book.order(), old);
    book.keys("escape");
    assert!(!book.drawn("continuity-preview"));
    assert!(!book.drawn("undo-binder"));
    assert_eq!(book.order(), old);
    book.keys("alt-up");
    assert!(book.drawn("continuity-preview"));
    book.keys("enter");
    assert_eq!(book.order(), ["harbour", "untitled-scene", "storm"]);
    assert_eq!(book.selected(), Some(scene("harbour")));
    book.keys("right");
    assert_eq!(answers(&mut book), [Answer::State(KnowledgeState::Suspects), Answer::State(KnowledgeState::Knows)]);
    book.click("undo-binder");
    assert_eq!(book.order(), old);
}

#[gpui::test]
fn a_drop_and_move_to_check_the_same_reveal(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    let old = book.order();
    book.keys("ctrl-alt-v c backspace");
    let move_chapter = |book: &mut Novel<'_>| {
        super::reorder::drag(book, "card-section-chapter-1", "card-section-chapter-2", true, false);
        assert!(book.drawn("continuity-preview"));
        assert_eq!(book.order(), old);
    };
    move_chapter(&mut book);
    book.keys("escape");
    assert!(!book.drawn("undo-binder"));
    move_chapter(&mut book);
    book.keys("enter");
    assert_eq!(book.order(), ["storm", "untitled-scene", "harbour"]);
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("chapter-1"))));
    book.click("undo-binder");
    assert_eq!(book.order(), old);
    assert!(!book.drawn("undo-binder"));
    book.keys("home enter home");
    book.cx.dispatch_action(crate::workspace::MoveTo);
    book.cx.run_until_parked();
    book.type_text("Chapter 2");
    book.keys("enter");
    assert!(book.drawn("continuity-preview"));
    assert_eq!(book.order(), old);
    book.keys("enter");
    assert_eq!(book.order(), ["harbour", "storm", "untitled-scene"]);
}

#[gpui::test]
fn track_review_and_confirm_only_the_text_seen(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    book.keys("ctrl-3");
    book.click("inspector-tab-story");
    book.click("track-fact-the-secret");
    book.workspace.read_with(book.cx, |ws, _| {
        assert_eq!(ws.project.based_on(&slug("untitled-scene")), [RecordRef::Fact(slug("the-secret"))]);
    });
    book.keys("ctrl-2");
    book.type_text("Before dawn. ");
    book.keys("ctrl-s");
    assert!(stale(&mut book));
    book.click("review-fact-the-secret");
    assert!(book.drawn("fact-review"));
    assert!(book.drawn("source-diff"));
    book.keys("escape");
    assert!(stale(&mut book));
    book.click("review-fact-the-secret");
    // A second source has now been linked. A delayed click on a previous
    // comparison must not certify the updated fact.
    book.workspace.update(book.cx, |ws, cx| {
        ws.project.track_fact_source(&slug("the-secret"), &slug("storm"), true).unwrap();
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    book.click("still-correct");
    assert!(stale(&mut book));
    book.click("review-fact-the-secret");
    book.click("still-correct");
    assert!(!stale(&mut book));
    assert!(book.drawn("track-fact-the-secret"));
    assert_eq!(book.at().0, Some(scene("untitled-scene")));
}

#[gpui::test]
fn a_different_statement_invalidates_the_move_preview(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    let old = book.order();
    book.keys("ctrl-alt-v c");
    book.keys("home right alt-up");
    assert!(book.drawn("continuity-preview"));
    book.workspace.update(book.cx, |ws, cx| {
        let mut fact = ws.project.record::<Fact>(&slug("the-secret")).unwrap().clone();
        fact.statement = "A different secret".to_owned();
        ws.project.save_record(fact).unwrap();
        ws.story_changed(cx);
    });
    book.keys("enter");
    assert_eq!(book.order(), old);
    assert!(!book.drawn("undo-binder"));
}

#[gpui::test]
fn review_from_the_fact_handles_missing_history_and_deleted_scenes(cx: &mut TestAppContext) {
    let mut book = novel(cx);
    let fact = slug("the-secret");
    book.workspace.update_in(book.cx, |ws, window, cx| {
        let mut record = ws.project.record::<Fact>(&fact).unwrap().clone();
        record.source_hashes.insert(slug("gone"), "b3:0000000000000000".into());
        record.source_hashes.insert(slug("harbour"), "b3:0000000000000000".into());
        ws.project.overwrite_record(record).unwrap();
        ws.story_changed(cx);
        ws.open_item(BinderRef::Fact(fact.clone()), true, window, cx);
    });
    book.keys("ctrl-3");
    book.click("review-fact-the-secret");
    assert!(book.drawn("source-unavailable"));
    book.click("still-correct");
    assert!(!stale(&mut book));
    book.workspace.read_with(book.cx, |ws, _| {
        let saved = ws.project.record::<Fact>(&fact).unwrap();
        assert_eq!(saved.source_hashes.len(), 1);
        assert_eq!(saved.source_hashes[&slug("harbour")], ws.project.document_hash(&slug("harbour")).unwrap());
    });
}
