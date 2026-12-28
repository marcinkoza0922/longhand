//! Notes' paths, and what is kept of their frontmatter.

use serde_json::json;

use super::*;

fn path(p: &str) -> NotePath {
    NotePath::new(p).unwrap()
}

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

#[test]
fn paths_stay_in_notes() {
    for bad in ["", "/a.md", "a//b.md", "../a.md", "a/../b.md", "./a.md", ".hidden.md", "a/.git", "a/"] {
        assert_eq!(NotePath::new(bad), None, "{bad:?}");
    }
    assert_eq!(NotePath::from_project("notes/a/b.md"), Some(path("a/b.md")));
    assert_eq!(NotePath::from_project("notesa/b.md"), None);
    assert_eq!(NotePath::from_project("notes"), None);
    assert_eq!(path("a/b.md").to_project(), "notes/a/b.md");
}

#[test]
fn a_note_is_called_what_its_file_is() {
    let names = |p: &str| (path(p).name().to_owned(), path(p).is_note());
    assert_eq!(names("Act two/Ideas v1.2.md"), ("Ideas v1.2".into(), true));
    assert_eq!(names("log.TXT"), ("log".into(), true));
    assert_eq!(names("map.png"), ("map.png".into(), false));
    assert_eq!(names("é.md"), ("é".into(), true));
    assert!(path("log.TXT").is_plain_text() && !path("a.md").is_plain_text());
}

#[test]
fn what_is_in_a_folder_moves_with_it() {
    let (from, to) = (path("a/b"), path("c"));
    assert_eq!(path("a/b").moved(&from, &to), Some(path("c")));
    assert_eq!(path("a/b/d/e.md").moved(&from, &to), Some(path("c/d/e.md")));
    assert_eq!(path("a/bb/e.md").moved(&from, &to), None);
    assert!(path("a/b/e.md").is_in(&from) && !path("a/bb").is_in(&from) && !from.is_in(&from));
}

/// Anything that isn't a note with a template is text, kept to the byte.
#[test]
fn other_frontmatter_is_text() {
    for text in [
        "",
        "Plain.\n",
        "---\ntags: [a,  b] # mine\n---\nText.\n",
        "---\ntemplate: ''\n---\nText.\n",
        "---\ntemplate: [a]\n---\nText.\n",
        "---\ntemplate: character\naliases: {broken\n---\nText.\n",
        "\u{feff}---\r\ntitle: x\r\n---\r\nText.\r\n",
        "---\nno end",
    ] {
        let note = Note::parse(&path("a.md"), text);
        assert!(note.meta().is_none(), "{text:?}");
        assert_eq!((note.prose(), note.to_text().as_str()), (text, text));
    }
    let text = "---\ntemplate: character\n---\nText.\n";
    assert!(Note::parse(&path("a.txt"), text).meta().is_none(), "a .txt has no fields");
}

#[test]
fn fields_are_kept_as_written_until_they_change() {
    let text = "---\ntemplate: character   # a comment\naliases: [the ferryman]\nage: 60\n---\n\nMaybe Tobin's father?\n";
    let note = Note::parse(&path("a.md"), text);
    let meta = note.meta().unwrap().clone();
    assert_eq!((meta.template.as_str(), meta.aliases.as_slice()), ("character", &["the ferryman".to_owned()][..]));
    assert_eq!((note.prose(), note.to_text().as_str()), ("Maybe Tobin's father?\n", text));
    let edited = note.edited(Some(&meta), "No.").unwrap();
    assert_eq!(edited.to_text(), text.replace("Maybe Tobin's father?\n", "No."));
    let mut entity = meta.as_entity("a");
    entity.set_field("age", Some(json!(61)));
    let edited = note.edited(Some(&meta.with_fields(&entity)), note.prose()).unwrap();
    assert_eq!(Note::parse(&path("a.md"), &edited.to_text()).meta().unwrap().extra["age"], json!(61));
}

#[test]
fn a_template_can_come_and_go() {
    let text = "---\ntags: [a, b]\n---\n\nText.\n";
    let note = Note::parse(&path("a.md"), text).with_template(&slug("location")).unwrap();
    assert_eq!((note.meta().unwrap().template.as_str(), note.prose()), ("location", "Text.\n"));
    assert_eq!(note.meta().unwrap().extra["tags"], json!(["a", "b"]));
    let note = note.with_template(&slug("character")).unwrap();
    let without = note.without_template().unwrap();
    assert!(without.meta().is_none() && without.prose().contains("tags:") && !without.prose().contains("template"));
    assert!(without.prose().ends_with("---\n\nText.\n"));
    assert_eq!(without.with_template(&slug("character")).unwrap().to_text(), note.to_text());

    let plain = Note::parse(&path("a.md"), "Text.\n");
    let back = plain.with_template(&slug("character")).unwrap().without_template().unwrap();
    assert_eq!(back.to_text(), "Text.\n", "nothing of the template is left");
    let broken = Note::parse(&path("a.md"), "---\na: {b\n---\nText.\n");
    assert!(broken.with_template(&slug("character")).is_err());
}

#[test]
fn keys_one_side_needs_arent_lost() {
    let mut meta = NoteMeta { template: "character".into(), ..Default::default() };
    meta.extra.insert("name".into(), json!("Old"));
    let entity = meta.into_entity(slug("a"), slug("character"), "A");
    assert_eq!((entity.name.as_str(), &entity.extra["note_name"]), ("A", &json!("Old")));
    let mut entity = entity;
    entity.extra.insert("template".into(), json!("x"));
    assert!(NoteMeta::from_entity(&entity).is_err());
}

mod web_pages;
