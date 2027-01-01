//! What each change to the levels does to the sections.

use super::*;
use crate::levels::Role;
use crate::structure::schema::{LevelChange, Reshaped};

fn change(text: &str, names: &str, change: LevelChange) -> (String, String, Vec<String>) {
    let before = read(text);
    let Reshaped { levels, structure, effects, replaced: _ } = before.reshaped(&levels(names), &change).unwrap();
    assert!(structure.documents().eq(before.documents()), "the reading order changed: {}", show(&structure));
    structure.validate().unwrap();
    assert_eq!(structure.mistakes(&levels), [], "{}", show(&structure));
    let names = levels
        .tree_order()
        .into_iter()
        .map(|l| l.name.clone() + if l.role == Some(Role::Manuscript) { "*" } else { "" })
        .collect::<Vec<_>>()
        .join(" ");
    (show(&structure), names, effects)
}

#[test]
fn renaming_and_adding_top_level_move_nothing() {
    let rename = LevelChange::Rename { level: slug("part"), name: " Act ".into() };
    let reshaped = read("p1[c1(a)]").reshaped(&levels("Part Chapter"), &rename).unwrap();
    assert_eq!(reshaped.replaced, Some((slug("part"), slug("act"))));
    assert_eq!(reshaped.structure.sections[0].level, slug("act"));
    assert_eq!(reshaped.levels.get(&slug("chapter")).unwrap().parent, Some(slug("act")));
    assert!(reshaped.effects.is_empty());

    let add = LevelChange::Add { parent: None, name: "Book".into() };
    assert_eq!(change("p1[c1(a)]", "Part Chapter", add), ("p1[c1(a)]".into(), "Part Chapter Book".into(), vec![]));
}

#[test]
fn marking_manuscript_wraps_orphan_descendants() {
    let mark = LevelChange::Manuscript { level: slug("part"), on: true };
    let (after, names, effects) = change("c1(a) p1[c2(b)] c3(c) c4(d)", "Part Chapter", mark);
    assert_eq!((after.as_str(), names.as_str()), ("part-1[c1(a)] p1[c2(b)] part-3[c3(c) c4(d)]", "Part* Chapter"));
    assert!(effects[0].contains("3 sections outside any part are put in 2 new parts."));

    // Sublevels and ancestors of a manuscript cannot also be marked as manuscripts.
    let nested = read("p1[c1(a)]").reshaped(&levels("Part* Chapter"), &LevelChange::Manuscript { level: slug("chapter"), on: true });
    assert!(nested.unwrap_err().to_string().contains("sublevel of a manuscript"));
    let parent_ms = read("").reshaped(&levels("Series Book* Chapter"), &LevelChange::Manuscript { level: slug("series"), on: true });
    assert!(parent_ms.unwrap_err().to_string().contains("sublevel is already a manuscript"));
}

#[test]
fn in_book_requires_a_manuscript_and_resets_when_leaving_one() {
    let mut tree = levels("Series Book* Part Chapter");
    tree = read("").reshaped(&tree, &LevelChange::Add { parent: None, name: "Notes".into() }).unwrap().levels;

    // Allowed on sublevels of a manuscript; refused on the manuscript itself, above it, or outside it.
    let inside = read("").reshaped(&tree, &LevelChange::InBook { level: slug("part"), in_book: false }).unwrap();
    assert!(!inside.levels.get(&slug("part")).unwrap().in_book);
    assert!(read("").reshaped(&tree, &LevelChange::InBook { level: slug("book"), in_book: false }).is_err());
    assert!(read("").reshaped(&tree, &LevelChange::InBook { level: slug("series"), in_book: false }).is_err());
    assert!(read("").reshaped(&tree, &LevelChange::InBook { level: slug("notes"), in_book: false }).is_err());

    // Moving Part outside Book* resets in_book to true.
    let moved = read("")
        .reshaped(&inside.levels, &LevelChange::Move { level: slug("part"), parent: None, at: None })
        .unwrap();
    assert!(moved.levels.get(&slug("part")).unwrap().in_book);

    // Clearing Manuscript on Book* resets descendants' in_book to true.
    let cleared = read("")
        .reshaped(&inside.levels, &LevelChange::Manuscript { level: slug("book"), on: false })
        .unwrap();
    assert!(cleared.levels.get(&slug("part")).unwrap().in_book);
}

#[test]
fn deleting_requires_no_children_or_sections() {
    // Cannot delete a level with sublevels.
    let has_sub = read("").reshaped(&levels("Part Chapter"), &LevelChange::Delete(slug("part")));
    assert!(has_sub.unwrap_err().to_string().contains("child sublevels"));

    // Cannot delete a level that still has sections.
    let has_sec = read("c1(a)").reshaped(&levels("Part Chapter"), &LevelChange::Delete(slug("chapter")));
    assert!(has_sec.unwrap_err().to_string().contains("still has 1 chapter"));

    // Empty leaf level can be deleted.
    let ok = read("").reshaped(&levels("Part Chapter"), &LevelChange::Delete(slug("chapter"))).unwrap();
    assert_eq!(ok.levels.count(), 1);
    assert_eq!(ok.levels.lowest().id, slug("part"));

    // Cannot delete the sole remaining level.
    let only = read("").reshaped(&levels("Chapter"), &LevelChange::Delete(slug("chapter")));
    assert!(only.unwrap_err().to_string().contains("the only level"));
}

#[test]
fn removing_the_last_sublevel_cannot_turn_a_parent_into_a_document() {
    let levels = levels("Part Chapter");
    let tree = read("p1[p2]");
    assert!(tree.mistakes(&levels).is_empty());
    for change in [
        LevelChange::Delete(slug("chapter")),
        LevelChange::Move { level: slug("chapter"), parent: None, at: None },
    ] {
        let error = tree.reshaped(&levels, &change).unwrap_err().to_string();
        assert!(error.contains("p2") && error.contains("document"), "{error}");
        assert!(read("p1 p2").reshaped(&levels, &change).is_ok());
    }
}

#[test]
fn adding_a_sublevel_under_a_leaf_wraps_its_scenes() {
    let add = LevelChange::Add { parent: Some(slug("chapter")), name: "Sequence".into() };
    let (after, names, effects) = change("p1[c1(a b) c2] c3(c)", "Part Chapter", add);
    assert_eq!(after, "p1[c1[sequence-1(a b)] c2] c3[sequence-2(c)]");
    assert_eq!(names, "Part Chapter Sequence");
    assert_eq!(effects, ["The scenes of 2 sections are put in 2 new sequences."]);
}

#[test]
fn moving_levels_reparents_and_reorders_without_losing_scenes() {
    // Detach Chapter from Part to top level.
    let detach = LevelChange::Move { level: slug("chapter"), parent: None, at: Some(0) };
    let (after, names, effects) = change("p1[c1(a) c2(b)] p2[c3(c)]", "Part Chapter", detach);
    assert_eq!(after, "p1 c1(a) c2(b) p2 c3(c)");
    assert_eq!(names, "Chapter Part");
    assert_eq!(effects, ["3 sections move to match the new level hierarchy."]);

    // Cannot move a level into its own descendant.
    let cycle = read("").reshaped(
        &levels("Part Chapter"),
        &LevelChange::Move { level: slug("part"), parent: Some(slug("chapter")), at: None },
    );
    assert!(cycle.unwrap_err().to_string().contains("own sublevels"));
}

#[test]
fn level_names_are_checked_per_sibling_and_depth_is_capped() {
    let refuse = |change: LevelChange| read("").reshaped(&Levels::default(), &change).unwrap_err().to_string();
    assert!(refuse(LevelChange::Add { parent: None, name: "part".into() }).contains("already a level"));
    assert!(refuse(LevelChange::Rename { level: slug("part"), name: " ".into() }).contains("needs a name"));
    let five = levels("Act Book Part Chapter Scene");
    let sixth = LevelChange::Add { parent: Some(slug("scene")), name: "Beat".into() };
    assert!(read("").reshaped(&five, &sixth).unwrap_err().to_string().contains("at most 5"));
}
