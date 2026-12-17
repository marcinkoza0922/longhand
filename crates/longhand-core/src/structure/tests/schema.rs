//! What each change to the levels does to the sections.

use super::*;
use crate::structure::schema::{LevelChange, Reshaped};

fn change(text: &str, names: &str, change: LevelChange) -> (String, String, Vec<String>) {
    let before = read(text);
    let Reshaped { levels, structure, effects, replaced: _ } = before.reshaped(&levels(names), &change).unwrap();
    assert!(structure.scenes().eq(before.scenes()), "the reading order changed: {}", show(&structure));
    structure.validate().unwrap();
    assert_eq!(structure.mistakes(&levels), [], "{}", show(&structure));
    let names = levels.iter().map(|l| l.name.clone() + if l.required { "!" } else { "" }).collect::<Vec<_>>().join(" ");
    (show(&structure), names, effects)
}

fn preset(names: &str) -> LevelChange {
    LevelChange::Preset(names.split(' ').map(str::to_owned).collect())
}

#[test]
fn renaming_and_optional_levels_move_nothing() {
    let rename = LevelChange::Rename { level: slug("part"), name: " Act ".into() };
    assert_eq!(change("p1[c1(a)]", "Part Chapter", rename), ("p1[c1(a)]".into(), "Act Chapter".into(), vec![]));
    let add = LevelChange::Add { at: 0, name: "Book".into(), required: false };
    assert_eq!(change("p1[c1(a)]", "Part Chapter", add), ("p1[c1(a)]".into(), "Book Part Chapter".into(), vec![]));
    let optional = LevelChange::Require { level: slug("part"), required: false };
    assert_eq!(change("p1[c1(a)]", "Part! Chapter", optional), ("p1[c1(a)]".into(), "Part Chapter".into(), vec![]));
}

#[test]
fn a_required_level_takes_in_what_stood_outside() {
    let require = LevelChange::Require { level: slug("part"), required: true };
    let (after, names, effects) = change("c1(a) p1[c2(b)] c3(c) c4(d)", "Part Chapter", require);
    assert_eq!((after.as_str(), names.as_str()), ("part-1[c1(a)] p1[c2(b)] part-3[c3(c) c4(d)]", "Part! Chapter"));
    assert_eq!(effects, ["3 sections outside any part are put in 2 new parts."]);

    let add = LevelChange::Add { at: 0, name: "Act".into(), required: true };
    let (after, _, effects) = change("c1(a) p1[c2(b)]", "Part Chapter", add);
    assert_eq!(after, "act-1[c1(a) p1[c2(b)]]");
    assert_eq!(effects, ["2 sections outside any act are put in a new act."]);

    let between = LevelChange::Add { at: 1, name: "Part".into(), required: true };
    let (after, ..) = change("b1[c1(a) c2(b)] c3(c) b2[c4(d)]", "Book Chapter", between);
    assert_eq!(after, "b1[part-1[c1(a) c2(b)]] part-2[c3(c)] b2[part-3[c4(d)]]");
}

#[test]
fn removing_an_upper_level_leaves_what_it_held() {
    let remove = LevelChange::Remove(slug("part"));
    let (after, names, effects) = change("c0 p1[c1(a) c2(b)] p2[c3(c)]", "Part Chapter", remove);
    assert_eq!((after.as_str(), names.as_str()), ("c0 c1(a) c2(b) c3(c)", "Chapter"));
    assert_eq!(effects, ["The titles of 2 parts are lost; 4 chapters stay in order."]);
    let middle = LevelChange::Remove(slug("part"));
    assert_eq!(change("b1[p1[c1(a)] c2(b)]", "Book Part! Chapter", middle).0, "b1[c1(a) c2(b)]");
}

#[test]
fn removing_the_lowest_level_gives_its_scenes_to_the_one_above() {
    let remove = LevelChange::Remove(slug("chapter"));
    let (after, names, effects) = change("c0(z) p1[c1(a b) c2(c)] p2[c3]", "Part Chapter", remove);
    assert_eq!((after.as_str(), names.as_str()), ("c0(z) p1(a b c) p2", "Part"));
    assert_eq!(effects, [
        "The titles of 3 chapters are lost; 3 scenes go to the part they were in, in order.",
        "1 chapter outside any part becomes a part.",
    ]);
    let only = read("c1(a)").reshaped(&levels("Chapter"), &LevelChange::Remove(slug("chapter")));
    assert!(only.unwrap_err().to_string().contains("the only level"));
}

#[test]
fn a_new_lowest_level_takes_the_scenes() {
    let add = LevelChange::Add { at: 2, name: "Sequence".into(), required: false };
    let (after, names, effects) = change("p1[c1(a b) c2] c3(c)", "Part Chapter", add);
    assert_eq!(after, "p1[c1[sequence-1(a b)] c2] c3[sequence-2(c)]");
    assert_eq!(names, "Part Chapter Sequence");
    assert_eq!(effects, ["The scenes of 2 sections are put in 2 new sequences."]);
}

#[test]
fn presets_match_from_the_bottom() {
    assert_eq!(change("p1[c1(a)] c2", "Part Chapter", preset("Act Chapter")).1, "Act Chapter");
    let (after, names, effects) = change("p1[c1(a)] c2", "Part Chapter", preset("Book Part Chapter"));
    assert_eq!((after.as_str(), names.as_str(), effects.len()), ("p1[c1(a)] c2", "Book Part Chapter", 0));
    let (after, names, effects) = change("b1[p1[c1(a)]] c2", "Book Part Chapter", preset("Chapter"));
    assert_eq!((after.as_str(), names.as_str(), effects.len()), ("c1(a) c2", "Chapter", 2));
}

#[test]
fn level_names_are_the_writers_and_differ() {
    let refuse = |change: LevelChange| read("").reshaped(&Levels::default(), &change).unwrap_err().to_string();
    assert!(refuse(LevelChange::Add { at: 0, name: "chapter".into(), required: false }).contains("already a level"));
    assert!(refuse(LevelChange::Rename { level: slug("part"), name: " ".into() }).contains("needs a name"));
    let four = levels("Act Book Part Chapter");
    let fifth = LevelChange::Add { at: 0, name: "Series".into(), required: false };
    assert!(read("").reshaped(&four, &fifth).unwrap_err().to_string().contains("at most 4"));
}

/// A part that holds scenes by a hand-made mistake, or a section in an
/// unknown level, keeps its scenes whatever is removed.
#[test]
fn mistakes_lose_no_scene() {
    let before = read("p1(a)[c1(b) c2(c)] a1(d)[c3(e)]");
    for level in ["part", "chapter"] {
        let after = before.reshaped(&Levels::default(), &LevelChange::Remove(slug(level))).unwrap();
        assert!(after.structure.scenes().eq(before.scenes()), "{level}: {}", show(&after.structure));
    }
}
