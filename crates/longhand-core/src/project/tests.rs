//! Tests of a project's files: scenes and chapters, entities, entity types
//! and settings, one file each. Here, the helpers they share.

use super::*;

fn temp_project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("Novel"), "My Novel").unwrap();
    (dir, project)
}

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn first_scene(project: &Project) -> Slug {
    project.structure.documents().next().unwrap().clone()
}

mod entities;
mod entity_types;
mod on_disk;
mod scenes;
mod settings;
mod split_merge;
mod templates;

mod properties;

mod compatibility;
