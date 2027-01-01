//! Picking up changes from outside: what `refresh` notices, and what it
//! leaves alone. Here, the helpers the tests share.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::super::*;
use super::ExternalChanges;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind, Status};

const PROSE: &str = "Mara Voss came in on the evening tide. Nobody was waiting. The captain watched from the Gull.";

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

/// A project whose first scene holds [`PROSE`] with a comment on "evening
/// tide", and a character "Mara Voss". Refreshed once, so changes start
/// from here.
fn project_with_content() -> (tempfile::TempDir, Project, Slug, Slug) {
    let (dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    comment(&mut project, &scene, 25..37, "Which tide?");
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    assert!(project.refresh().is_empty());
    (dir, project, scene, mara)
}

/// Comment on `range` of the scene's saved prose, and save. Returns its id.
fn comment(project: &mut Project, scene: &Slug, range: std::ops::Range<usize>, body: &str) -> String {
    let prose = project.document(scene).unwrap().prose().to_owned();
    let mut set = project.annotations(scene);
    let mut annotation = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    annotation.body = body.into();
    let id = set.add(annotation, Some(range), &prose);
    project.set_annotations(scene, set).unwrap();
    id
}

fn replace_in(path: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{from:?} not in {text:?}");
    fs::write(path, text.replace(from, to)).unwrap();
}

fn problems_for<'a>(project: &'a Project, path: &Path) -> Vec<&'a str> {
    project.problems.iter().filter(|p| p.path == path).map(|p| p.message.as_str()).collect()
}

mod external;
mod own_writes;
mod records;
