//! Tests for the timeline view.
//!
//! This file holds the sample novel they share; [`model`] tests the rows
//! without GPUI and [`view`] the view itself.
//!
//! Not `use super::*` in them: that would import GPUI's `test` attribute
//! through `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.

use std::fs;
use std::path::Path;

use longhand_core::{Project, Slug};

mod model;
mod view;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn scene(id: &str, title: &str, meta: &str) -> String {
    format!("<html><head><template id='longhand'>id: {id}\ntitle: {title}\n{meta}</template></head><body><p>Prose of {title}.\n</p></body></html>")
}

/// A small novel in the Gregorian calendar:
///
/// - chapter one: Opening (1 May 1900, 10:00, Alice), Dinner (6 hours
///   after Opening, Bob);
/// - chapter two: Childhood (January to March 1880, Alice: a flashback),
///   Ending (3 May 1900, Alice), No time (undated);
/// - unplaced: Draft (2 May 1900).
///
/// Events: The meeting (as Opening, depicted in it, Alice and Bob), The war
/// (1890, thread Main, Bob), A letter (10 February 1880, inside
/// Childhood's range), Lost (relative to a missing event: unresolved),
/// Someday (no time). Thread Main also holds Opening by its frontmatter.
fn novel(root: &Path) {
    write(
        root,
        "manuscript/structure.toml",
        concat!(
            "[[section]]\nlevel = \"chapter\"\nid = \"one\"\ntitle = \"One\"\nscenes = [\"opening\", \"dinner\"]\n\n",
            "[[section]]\nlevel = \"chapter\"\nid = \"two\"\ntitle = \"Two\"\nscenes = [\"childhood\", \"ending\", \"no-time\"]\n",
        ),
    );
    fs::remove_file(root.join("manuscript/scenes/untitled-scene.html")).unwrap();
    let scenes = [
        ("opening", "Opening", "pov: alice\ntime: { at: \"1900-05-01T10:00\" }\nthreads: [main]\n"),
        ("dinner", "Dinner", "pov: bob\ntime: { after: { scene: opening, offset: 6h } }\n"),
        ("childhood", "Childhood", "pov: alice\ntime: { from: \"1880-01\", to: \"1880-03\", label: \"early 1880\" }\n"),
        ("ending", "Ending", "pov: alice\ntime: { at: \"1900-05-03\" }\n"),
        ("no-time", "No time", ""),
        ("draft", "Draft", "time: { at: \"1900-05-02\" }\n"),
    ];
    for (id, title, meta) in scenes {
        write(root, &format!("manuscript/scenes/{id}.html"), &scene(id, title, meta));
    }
    let events = [
        (
            "meeting",
            "The meeting",
            "time = { at = \"1900-05-01T10:00\" }\nparticipants = [\"alice\", \"bob\"]\ndepicted_in = [\"opening\"]\n",
        ),
        ("war", "The war", "time = { at = \"1890\" }\nparticipants = [\"bob\"]\nthreads = [\"main\"]\n"),
        ("letter", "A letter", "time = { at = \"1880-02-10\" }\n"),
        ("lost", "Lost", "time = { after = { event = \"missing\", offset = \"1d\" } }\n"),
        ("someday", "Someday", ""),
    ];
    for (id, title, rest) in events {
        write(root, &format!("timeline/events/{id}.toml"), &format!("id = \"{id}\"\ntitle = \"{title}\"\n{rest}"));
    }
    write(root, "threads/main.toml", "id = \"main\"\ntitle = \"Main\"\nkind = \"main\"\ncolor = \"thread-1\"\n");
    for (id, name) in [("alice", "Alice Ames"), ("bob", "Bob Brand")] {
        write(
            root,
            &format!("codex/characters/{id}.md"),
            &format!("---\nid: {id}\ntype: character\nname: {name}\n---\n"),
        );
    }
}

fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    novel(&root);
    let project = Project::open(&root).unwrap();
    (dir, project)
}
