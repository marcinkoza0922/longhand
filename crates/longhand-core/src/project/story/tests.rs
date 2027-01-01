//! Story records in the project: loading, saving, ids, staleness, one
//! file each. Here, the helpers they share.

use std::fs;

use serde_json::json;

use super::*;
use crate::entity::Provenance;
use crate::scene::DocumentMeta;
use crate::story::knowledge::Order;
use crate::story::records::{Anchor, Change, CharacterStates, KnowledgeState, ThreadKind};
use crate::story::stale::{StaleReason, StaleRecord, prose_hash};
use crate::story::time::{Relative, TimeRef, TimeSpec};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with scenes `dockside` and `the-letter` (with prose), the
/// characters `mara-voss` and `tobin` and the location `harbour`.
fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    for (title, prose) in [("Dockside", "The ship came in."), ("The Letter", "She opened it at last.")] {
        let id = project.append_document(&chapter, title).unwrap();
        project.save_document_prose(&id, prose).unwrap();
    }
    project.create_entity(&slug("character"), "Mara Voss").unwrap();
    project.create_entity(&slug("character"), "Tobin").unwrap();
    project.create_entity(&slug("location"), "Harbour").unwrap();
    (dir, project)
}

/// Create a record as the writer would, then change it as given (written
/// as is, hashes included).
fn record<R: Stored>(project: &mut Project, title: &str, change: impl FnOnce(&mut R)) -> Slug {
    let id = project.create_record::<R>(title).unwrap();
    let mut record = project.record::<R>(&id).unwrap().clone();
    change(&mut record);
    project.overwrite_record(record).unwrap();
    id
}

fn file(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

fn write(project: &Project, path: &str, text: &str) {
    let path = project.root().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn problems_for(project: &Project, path: &str) -> Vec<String> {
    let path = project.root().join(path);
    project.problems.iter().filter(|p| p.path == path).map(|p| p.message.clone()).collect()
}

fn after_event(id: &str) -> TimeSpec {
    TimeSpec {
        after: Some(Relative { event: Some(slug(id)), scene: None, offset: Some("1d".into()) }),
        ..TimeSpec::default()
    }
}

fn after_scene(id: &str) -> TimeSpec {
    TimeSpec {
        before: Some(Relative { event: None, scene: Some(slug(id)), offset: None }),
        ..TimeSpec::default()
    }
}

fn set_scene_time(project: &mut Project, scene: &str, time: TimeSpec) {
    let mut meta: DocumentMeta = project.document(&slug(scene)).unwrap().meta().clone();
    meta.time = Some(time);
    project.set_document_meta(meta).unwrap();
}

const CALDER: &str = "# The reckoning of Port Calder.\nname = \"Calder Reckoning\"\nepoch_label = \"AC\"\n\n[[month]]\nname = \"Thaw\"\ndays = 30\n";

mod calendars;
mod continuity;
mod facts;
mod ids;
mod records;
mod staleness;
mod structured_facts;
mod timeline;
