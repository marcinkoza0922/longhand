//! `files`: the project's own files. Whatever parses must survive being
//! written and read back: these files are the writer's only copy.

use std::fmt::Debug;
use std::path::Path;

use longhand_core::annotation::SceneAnnotations;
use longhand_core::document::Document;
use longhand_core::entity::{EntityMeta, EntityType};
use longhand_core::issue::Issue;
use longhand_core::frontmatter;
use longhand_core::manifest::Manifest;
use longhand_core::note::{Note, NoteMeta, NotePath};
use longhand_core::record_suggestion::RecordSuggestion;
use longhand_core::scene::{SceneFile, SceneMeta};
use longhand_core::story::calendar::Calendar;
use longhand_core::story::records::{self, Event, Fact, StoryRecord, Thread};
use longhand_core::structure::Structure;
use longhand_core::{Slug, diff, generated, stats};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::input::{Input, SEPARATOR};

/// Input: which kind of file, then its text.
pub fn run(data: &[u8]) {
    let mut input = Input::new(data);
    let kind = input.choice(14);
    let Some(text) = input.text() else { return };
    match kind {
        0 => scene(text),
        1 => document(text, || EntityMeta::new(slug(), slug(), "Entity")),
        2 => record::<Event>(text),
        3 => record::<Fact>(text),
        4 => record::<Thread>(text),
        5 => toml_file::<Manifest>(text),
        6 => toml_file::<Structure>(text),
        7 => toml_file::<EntityType>(text),
        8 => toml_file::<Calendar>(text),
        9 => toml_file::<RecordSuggestion>(text),
        10 => toml_file::<Issue>(text),
        11 => sessions(text),
        12 => agent_files(text),
        _ => note(text),
    }
}

/// Input: which kind of diff, then the old and the new text.
pub fn diffs(data: &[u8]) {
    let mut input = Input::new(data);
    let kind = input.choice(4);
    let Some((old, new)) = input.text().and_then(|t| t.split_once(SEPARATOR)) else { return };
    let diff = match kind {
        0 => diff::entity(old, new),
        1 => diff::record(old, new),
        3 => diff::scene(old, new),
        _ => {
            let diff = diff::lines(old, new);
            for hunk in &diff.hunks {
                for line in &hunk.lines {
                    let in_old = line.old_number.is_none_or(|n| old.lines().nth(n - 1) == Some(line.text().as_str()));
                    let in_new = line.new_number.is_none_or(|n| new.lines().nth(n - 1) == Some(line.text().as_str()));
                    assert!(in_old && in_new, "{line:?} isn't the line it says it is");
                }
            }
            diff
        }
    };
    if old == new {
        assert!(diff.is_empty(), "a text doesn't differ from itself: {diff:?}");
    }
    let (before, after) = diff::words(old, new);
    let text = |spans: &[diff::Span]| spans.iter().map(|s| s.text.as_str()).collect::<String>();
    assert_eq!((text(&before).as_str(), text(&after).as_str()), (old, new), "word marks keep the text");
}

fn slug() -> Slug {
    Slug::new("fallback").expect("a slug")
}

fn json<T: Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).expect("what was parsed serializes")
}

fn scene(text: &str) {
    let path = Path::new("scene.html");
    let fallback = || SceneMeta::new(slug(), "Scene");
    let mut scene = match SceneFile::parse(path, text, fallback) {
        Ok(mut scene) => {
            assert_eq!(scene.to_text(), text);
            scene.set_prose(scene.prose().to_owned());
            scene
        }
        Err(_) => SceneFile::new(fallback(), text).expect("a scene with default details"),
    };
    scene.set_meta(scene.meta().clone()).expect("scene details serialize");
    let written = scene.to_text();
    let again = SceneFile::parse(path, &written, fallback).unwrap_or_else(|e| unreadable(&e.to_string(), &written));
    assert_eq!(again.meta(), scene.meta());
    assert_eq!(again.prose(), scene.prose());
}

fn document<M: Serialize + DeserializeOwned + Clone + Debug>(text: &str, fallback: impl Fn() -> M) {
    let path = Path::new("file.md");
    let split = frontmatter::split(text);
    assert!(text.ends_with(split.body), "the body is the end of the file");
    let Ok(mut doc) = Document::parse(path, text, &fallback) else { return };
    assert_eq!(doc.to_text(), text, "unchanged, it is the file as read");
    if split.yaml.is_some() {
        // Put together from its parts, with the frontmatter as it was read.
        let prose = doc.prose().to_owned();
        doc.set_prose(prose);
        let written = Document::parse(path, &doc.to_text(), &fallback).expect("what was written parses");
        assert_eq!((json(written.meta()), written.prose()), (json(doc.meta()), doc.prose()));
    }
    // Changing the metadata writes it anew; the prose must not move.
    let meta = doc.meta().clone();
    doc.set_meta(meta.clone()).expect("parsed metadata serializes");
    let written = doc.to_text();
    let again = Document::parse(path, &written, &fallback)
        .unwrap_or_else(|e| unreadable(&e.to_string(), &written));
    assert_eq!(json(again.meta()), json(&meta), "metadata changed on saving:\n{written}");
    assert_eq!(again.prose(), doc.prose(), "prose changed on saving:\n{written}");
}

/// A note is never refused: what can't be read as fields is text.
fn note(text: &str) {
    let path = NotePath::new("Act two/Ideas.md").expect("a path in notes/");
    let note = Note::parse(&path, text);
    assert_eq!(note.to_text(), text, "unchanged, it is the file as read");
    if let Some(meta) = note.meta() {
        // Through the sheet's form, which is an entity's.
        assert_eq!(json(&meta.with_fields(&meta.as_entity(path.name()))), json(meta), "fields changed in the form");
        document(text, NoteMeta::default);
    } else if let Some(page) = note.bookmark() {
        assert_eq!(page.header().len() + note.prose().len(), text.len());
        let edited = note.edited(None, text).expect("observations accept arbitrary text");
        assert_eq!(edited.to_text(), format!("{}{text}", page.header()));
        let unchanged = page.with_source(page.source()).expect("unchanged source is valid");
        assert_eq!(unchanged.header(), page.header());
        if let Some((excerpt, rest)) = page.excerpts().split_first() {
            assert!(page.with_excerpt(excerpt).is_err());
            let stripped = page.without_excerpt(&excerpt.id).expect("the excerpt exists");
            assert_eq!(stripped.excerpts(), rest);
        }
    } else {
        assert_eq!(note.prose(), text);
        if let Some(range) = note.protected_range() {
            assert_eq!(range.start, 0);
            assert!(text.get(range).is_some());
        }
    }
    let plain = Note::parse(&NotePath::new("Ideas.txt").expect("a plain text page"), text);
    assert_eq!(plain.prose(), text);
    assert!(plain.bookmark().is_none() && plain.protected_range().is_none());
    let source = longhand_core::note::web::Source {
        url: "https://example.test/harbor".into(),
        author: None,
        publication: None,
        accessed: None,
    };
    let page = longhand_core::note::web::Bookmark::new(&source).expect("a valid local example");
    let excerpt = longhand_core::note::web::Excerpt {
        id: "12345678-abcd-4abc-8def-123456789abc".into(),
        text: text.to_owned(),
        source,
    };
    if let Ok(saved) = page.with_excerpt(&excerpt) {
        let parsed = Note::parse(&path, saved.header());
        assert_eq!(parsed.bookmark().expect("the written header parses").excerpts(), &[excerpt]);
        assert_eq!(parsed.to_text(), saved.header());
    }
}

fn record<R: StoryRecord>(text: &str) {
    let Ok(record) = records::from_toml::<R>(text) else { return };
    let written = records::to_toml(&record).expect("a parsed record serializes");
    let again: R = records::from_toml(&written).unwrap_or_else(|e| unreadable(&e, &written));
    assert_eq!(json(&again), json(&record), "the record changed on saving:\n{written}");
    assert_eq!(records::to_toml(&again).ok(), Some(written), "saving twice gives the same file");
}

fn toml_file<T: Serialize + DeserializeOwned>(text: &str) {
    let Ok(value) = toml::from_str::<T>(text) else { return };
    let written = toml::to_string(&value).expect("a parsed file serializes");
    let again: T = toml::from_str(&written).unwrap_or_else(|e| unreadable(&e.to_string(), &written));
    assert_eq!(json(&again), json(&value), "the file changed on saving:\n{written}");
}

#[expect(clippy::panic, reason = "a fuzz target reports what it finds by panicking")]
fn unreadable(error: &str, written: &str) -> ! {
    panic!("what was written doesn't parse: {error}\n{written}")
}

fn sessions(text: &str) {
    let path = Path::new(stats::SESSIONS_FILE);
    let (sessions, _) = stats::parse(text, path);
    let written: String = sessions.iter().map(|s| s.to_line() + "\n").collect();
    let (again, problems) = stats::parse(&written, path);
    assert!(problems.is_empty() && again.len() == sessions.len(), "sessions are lost on saving:\n{written}");
}

fn agent_files(text: &str) {
    if let Ok(Some(updated)) = generated::updated_agents_md(Some(text)) {
        let again = generated::updated_agents_md(Some(&updated));
        assert_eq!(again, Ok(None), "AGENTS.md is current after an update");
    }
    if let Ok(Some(updated)) = generated::updated_mcp_json(Some(text)) {
        assert_eq!(generated::updated_mcp_json(Some(&updated)), Ok(None), ".mcp.json is current after an update");
    }
    SceneAnnotations::parse(text);
}
