//! Tests of the section list: reading it (and the mistakes in it), and
//! adding, moving and deleting sections. Structures are written as one line
//! of text: `P1[c1(a b) c2()] c3(c)`, where a name's first letter is its
//! level.

use super::*;
use crate::levels::Level;

mod random;
mod schema;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// Levels by their names as a chain; a `*` suffix marks a Manuscript level: `"Book* Part Chapter"`.
fn levels(names: &str) -> Levels {
    let mut out: Vec<Level> = Vec::new();
    let mut parent: Option<Slug> = None;
    for token in names.split_whitespace() {
        let plain = token.trim_end_matches('*');
        let id = slug(&plain.to_lowercase());
        let mut level = match parent.clone() {
            Some(p) => Level::under(id.clone(), plain, p),
            None => Level::new(id.clone(), plain),
        };
        if plain != token {
            level.role = Some(crate::levels::Role::Manuscript);
        }
        parent = Some(id);
        out.push(level);
    }
    Levels::try_from(out).unwrap()
}

/// The level whose name begins with the first letter of `id`.
fn level_of(id: &str) -> &'static str {
    ["act", "book", "chapter", "part"].into_iter().find(|l| l.starts_with(&id[..1])).unwrap()
}

/// A structure from its text.
fn read(text: &str) -> Structure {
    let spaced = text.replace('[', " [ ").replace(']', " ] ").replace(')', " ) ").replace('(', " ( ");
    let (mut sections, mut open, mut scenes) = (Vec::<Section>::new(), Vec::<Slug>::new(), false);
    for token in spaced.split_whitespace() {
        match token {
            "[" => open.push(sections.last().unwrap().id.clone()),
            "]" => drop(open.pop()),
            "(" => scenes = true,
            ")" => scenes = false,
            scene if scenes => sections.last_mut().unwrap().scenes.push(slug(scene)),
            id => sections.push(Section {
                role: None,
                template: None, custom: Default::default(),
                level: slug(level_of(id)),
                id: slug(id),
                parent: open.last().cloned(),
                title: id.to_owned(),
                synopsis: String::new(),
                scenes: Vec::new(),
                threads: Vec::new(),
            }),
        }
    }
    let mut structure = Structure { sections };
    structure.arrange();
    structure
}

/// The text of a structure, by the sections' ids.
fn show(structure: &Structure) -> String {
    let depths = structure.depths();
    let mut out = String::new();
    let mut depth = 0;
    for (section, own) in structure.sections.iter().zip(&depths) {
        out.push_str(&if *own > depth { "[".into() } else { "]".repeat(depth - own) });
        if !out.is_empty() && !out.ends_with('[') {
            out.push(' ');
        }
        depth = *own;
        out.push_str(section.id.as_str());
        if !section.scenes.is_empty() {
            let scenes: Vec<&str> = section.scenes.iter().map(Slug::as_str).collect();
            out.push_str(&format!("({})", scenes.join(" ")));
        }
    }
    out + &"]".repeat(depth)
}

fn mistakes(structure: &Structure, levels: &Levels) -> Vec<String> {
    structure.mistakes(levels).into_iter().map(|m| m.message).collect()
}

#[test]
fn the_file_is_read_in_any_order_and_written_in_reading_order() {
    let text = r#"
[[section]]
level = "chapter"
id = "late"
in = "two"
title = "Late"
scenes = ["c"]

[[section]]
level = "chapter"
id = "prologue"
title = "Prologue"
scenes = ["a"]

[[section]]
level = "part"
id = "two"
title = "Two"

[[section]]
level = "chapter"
id = "later"
in = "two"
title = "Later"
"#;
    let structure: Structure = toml::from_str(text).unwrap();
    assert_eq!(show(&structure), "prologue(a) two[late(c) later]");
    assert_eq!(mistakes(&structure, &levels("Part Chapter")), [""; 0]);
    let written = toml::to_string_pretty(&structure).unwrap();
    assert!(written.starts_with("[[section]]\nlevel = \"chapter\"\nid = \"prologue\"\ntitle = \"Prologue\"\n"), "{written}");
    assert!(written.contains("id = \"late\"\nin = \"two\"\n"), "{written}");
    assert_eq!(toml::from_str::<Structure>(&written).unwrap(), structure);
    assert_eq!(structure.scenes().map(Slug::as_str).collect::<Vec<_>>(), ["a", "c"]);
    assert_eq!(structure.scenes_in(&slug("two")).map(Slug::as_str).collect::<Vec<_>>(), ["c"]);
    assert_eq!(structure.ancestors(&slug("late"))[0].id, slug("two"));
}

#[test]
fn a_file_with_unknown_tables_is_refused() {
    let old = "[[chapter]]\nid = \"one\"\ntitle = \"One\"\nscenes = []\n";
    assert!(toml::from_str::<Structure>(old).is_err(), "or saving would drop the chapters");
}

#[test]
fn mistakes_are_shown_where_the_file_has_them() {
    let default = levels("Part Chapter");
    let s = read("a1[c1(a)] c2(b)");
    assert_eq!(mistakes(&s, &default), ["section a1 is of the level act, which longhand.toml doesn't have"]);
    assert_eq!(mistakes(&read("c1[c2(a)]"), &default), ["the chapter c2 is in c1, a chapter, which isn't a higher level"]);
    assert_eq!(mistakes(&read("p1(a)[c1]"), &default), ["the part p1 holds scenes itself; they belong in a chapter"]);
    let ms = levels("Part* Chapter");
    assert_eq!(mistakes(&read("c1(a) p1[c2]"), &ms), ["the chapter c1 must be in a part"]);

    let mut ghost = read("p1[c1(a)] c2(b)");
    ghost.sections[2].parent = Some(slug("nowhere"));
    assert_eq!(show(&ghost), "p1[c1(a)] c2(b)");
    assert_eq!(mistakes(&ghost, &default), ["the chapter c2 is in nowhere, but there is no such section"]);
}

#[test]
fn sections_inside_each_other_are_kept() {
    let mut s = read("p1 p2 c1(a) c2(b)");
    s.sections[0].parent = Some(slug("p2"));
    s.sections[1].parent = Some(slug("p1"));
    s.sections[2].parent = Some(slug("p2"));
    s.sections[3].parent = Some(slug("c2"));
    s.arrange();
    assert_eq!(show(&s), "p1[p2[c1(a)]] c2(b)");
    let found = mistakes(&s, &levels("Part Chapter"));
    assert_eq!(found[0], "the part p1 is in p2, which is inside it");
    assert_eq!(found.len(), 3, "{found:?}");
    let again: Structure = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
    assert_eq!(again, s);
}

#[test]
fn ids_and_scenes_appear_once() {
    let mut s = read("c1(a) c2(b)");
    s.validate().unwrap();
    s.sections[1].scenes.push(slug("a"));
    assert!(s.validate().unwrap_err().to_string().contains("scene a is placed more than once"));
    s.sections[1].id = slug("c1");
    assert!(s.validate().unwrap_err().to_string().contains("section c1 appears more than once"));
}

#[test]
fn scenes_step_within_and_across_chapters() {
    let levels = levels("Part Chapter");
    let mut s = read("c1(a b) p1[c2(c)]");
    let mut step = |scene: &str, up| if s.step_scene(&slug(scene), up, &levels) { show(&s) } else { String::new() };
    assert_eq!(step("b", true), "c1(b a) p1[c2(c)]");
    assert_eq!(step("a", false), "c1(b) p1[c2(a c)]");
    assert_eq!(step("a", true), "c1(b a) p1[c2(c)]");
    assert_eq!(step("b", true), "", "first scene can't go up");
    assert_eq!(step("c", false), "", "last scene can't go down");
    assert_eq!(step("loose", false), "");
    assert_eq!(step("loose", true), "c1(b a) p1[c2(c loose)]", "unplaced scene joins the last chapter");
}

/// Every state a section goes through, stepped until it stops.
fn walk(text: &str, id: &str, up: bool, levels: &Levels) -> Vec<String> {
    let mut s = read(text);
    let mut seen = Vec::new();
    while s.step_section(&slug(id), up, levels) {
        assert_eq!(s.mistakes(levels), [], "{}", show(&s));
        seen.push(show(&s));
        assert!(seen.len() < 20, "{seen:?}");
    }
    seen
}

#[test]
fn a_chapter_steps_through_parts_and_between_them() {
    let optional = Levels::default();
    let down = walk("c1 p1[c2] p2[]", "c1", false, &optional);
    assert_eq!(down, ["p1[c1 c2] p2", "p1[c2 c1] p2", "p1[c2] c1 p2", "p1[c2] p2[c1]", "p1[c2] p2 c1"]);
    let up = walk("p1[c2] p2 c1", "c1", true, &optional);
    assert_eq!(up, ["p1[c2] p2[c1]", "p1[c2] c1 p2", "p1[c2 c1] p2", "p1[c1 c2] p2", "c1 p1[c2] p2"]);
    let ms = levels("Part* Chapter");
    assert_eq!(walk("p1[c1 c2] p2[c3]", "c2", false, &ms), ["p1[c1] p2[c2 c3]", "p1[c1] p2[c3 c2]"]);
}

#[test]
fn a_part_takes_its_chapters_along() {
    let steps = walk("p1[c1(a) c2] c3 p2[c4]", "p1", false, &levels("Part Chapter"));
    assert_eq!(steps, ["c3 p1[c1(a) c2] p2[c4]", "c3 p2[c4] p1[c1(a) c2]"]);
    // Into the next part, past the book between the two.
    let deep = levels("Book Part* Chapter");
    assert_eq!(walk("p1[c1] b1[p2[c2]]", "c1", false, &deep), ["p1 b1[p2[c1 c2]]", "p1 b1[p2[c2 c1]]"]);
}

#[test]
fn a_section_of_an_unknown_level_stays_among_its_neighbours() {
    assert_eq!(walk_unknown("p1[a1 c1] c2", "a1"), ["p1[c1 a1] c2"]);
}

fn walk_unknown(text: &str, id: &str) -> Vec<String> {
    let mut s = read(text);
    let mut seen = Vec::new();
    while s.step_section(&slug(id), false, &Levels::default()) {
        seen.push(show(&s));
    }
    seen
}

#[test]
fn moving_to_a_section_of_the_writers_choice() {
    let optional = Levels::default();
    let mut s = read("p1[c1(a) c2] p2[c3]");
    let places = |s: &Structure, id: &str, levels: &Levels| -> Vec<String> {
        let name = |p: Option<Slug>| p.map_or("-".into(), |p| p.to_string());
        s.section_places(&slug(id), levels).into_iter().map(name).collect()
    };
    assert_eq!(places(&s, "c1", &optional), ["-", "p1", "p2"]);
    assert_eq!(places(&s, "c1", &levels("Part* Chapter")), ["p1", "p2"]);
    assert_eq!(places(&s, "p1", &optional), ["-"]);

    s.move_section(&slug("c1"), Some(&slug("p2")), &optional).unwrap();
    assert_eq!(show(&s), "p1[c2] p2[c3 c1(a)]");
    s.move_section(&slug("c2"), None, &optional).unwrap();
    assert_eq!(show(&s), "p1 c2 p2[c3 c1(a)]");
    s.move_section(&slug("c2"), None, &optional).unwrap();
    assert_eq!(show(&s), "p1 c2 p2[c3 c1(a)]", "already on its own");
    let refused = s.move_section(&slug("p1"), Some(&slug("c3")), &optional).unwrap_err().to_string();
    assert!(refused.contains("a part can't be in c3"), "{refused}");
    assert!(s.move_section(&slug("c3"), None, &levels("Part* Chapter")).is_err());
}

#[test]
fn moving_beside_a_section() {
    let levels = levels("Part Chapter");
    let moved = |text: &str, id: &str, beside: &str, after: bool| {
        let mut structure = read(text);
        match structure.move_section_beside(&slug(id), &slug(beside), after, &levels) {
            Ok(()) => show(&structure),
            Err(e) => e.to_string(),
        }
    };
    let text = "p1[c1(a) c2(b)] p2[c3(c)] c4(d)";
    assert_eq!(moved(text, "c3", "c2", false), "p1[c1(a) c3(c) c2(b)] p2 c4(d)");
    assert_eq!(moved(text, "c1", "c3", true), "p1[c2(b)] p2[c3(c) c1(a)] c4(d)");
    assert_eq!(moved(text, "c1", "p1", false), "c1(a) p1[c2(b)] p2[c3(c)] c4(d)", "a chapter can stand alone");
    assert_eq!(moved(text, "p2", "p1", false), "p2[c3(c)] p1[c1(a) c2(b)] c4(d)", "with its chapters");
    assert_eq!(moved(text, "p1", "p2", true), "p2[c3(c)] p1[c1(a) c2(b)] c4(d)", "after what it holds");
    assert!(moved(text, "p2", "c1", true).contains("can't be in"));
    assert!(moved(text, "p1", "p1", true).contains("into itself"));
}

#[test]
fn new_sections_go_by_the_selection() {
    let add = |text: &str, level: &str, near: Option<&str>, levels: &Levels| {
        let mut s = read(text);
        s.add_section(&slug(level), "New", near.map(slug).as_ref(), levels).unwrap();
        assert_eq!(s.mistakes(levels), []);
        show(&s)
    };
    let optional = Levels::default();
    assert_eq!(add("", "chapter", None, &optional), "new");
    assert_eq!(add("p1[c1 c2]", "chapter", Some("c1"), &optional), "p1[c1 new c2]");
    assert_eq!(add("p1[c1] p2", "chapter", Some("p1"), &optional), "p1[c1 new] p2");
    assert_eq!(add("p1[c1 c2] p2", "part", Some("c1"), &optional), "p1[c1 c2] new p2");
    assert_eq!(add("c1 p1[c2]", "part", Some("c1"), &optional), "c1 new p1[c2]");
    assert_eq!(add("c1 p1[c2]", "chapter", None, &optional), "c1 p1[c2 new]");
    // Where the schema has a manuscript ancestor, one is made.
    let ms = levels("Act Part* Chapter");
    assert_eq!(add("", "chapter", None, &ms), "part-1[new]");
    assert_eq!(add("a1[p1[c1]] a2", "chapter", Some("a2"), &ms), "a1[p1[c1]] a2[part-2[new]]");
    assert_eq!(add("a1[p1[c1]] a2", "chapter", Some("a1"), &ms), "a1[p1[c1 new]] a2");
}

#[test]
fn deleting_keeps_what_a_section_holds() {
    let delete = |text: &str, id: &str, levels: &Levels| {
        let mut s = read(text);
        let reading: Vec<Slug> = s.scenes().cloned().collect();
        s.delete_section(&slug(id), levels).map(|scenes| {
            assert!(!scenes.is_empty() || s.scenes().eq(&reading), "{}", show(&s));
            (show(&s), scenes.len())
        })
    };
    let optional = Levels::default();
    assert_eq!(delete("p1[c1(a b) c2(c)]", "c1", &optional).unwrap(), ("p1[c2(c)]".into(), 2));
    assert_eq!(delete("c0 p1[c1(a) c2] c3(b)", "p1", &optional).unwrap(), ("c0 c1(a) c2 c3(b)".into(), 0));
    let ms = levels("Part* Chapter");
    assert_eq!(delete("p1[c1(a)] p2[c2(b) c3]", "p2", &ms).unwrap().0, "p1[c1(a) c2(b) c3]");
    assert_eq!(delete("p1[c1(a) c2(b)] p2[c3(c)]", "p1", &ms).unwrap().0, "p2[c1(a) c2(b) c3(c)]");
    assert_eq!(delete("p1", "p1", &ms).unwrap().0, "");
    let refused = delete("p1[c1(a)]", "p1", &ms).unwrap_err().to_string();
    assert!(refused.contains("“p1” is the only part"), "{refused}");
}
