//! Agent writes include entity and type upserts, record suggestions and annotations.

use std::fs;

use serde_json::{Value, json};

use super::*;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Status};
use crate::entity::{EntityType, FieldDef, FieldKind, Provenance};
use crate::record_suggestion::RecordSuggestionState;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    (dir, project)
}

fn claude() -> Agent {
    Agent { name: "claude".into(), task: Some("Codex pass".into()) }
}

fn input(kind: &str, id: Option<&str>, name: Option<&str>, fields: Value) -> EntityInput {
    let Value::Object(map) = fields else { panic!("fields must be an object") };
    EntityInput {
        kind: slug(kind),
        id: id.map(slug),
        name: name.map(str::to_owned),
        fields: map.into_iter().collect(),
        changes: None,
        prose: None,
        sources: Vec::new(),
        note: String::new(),
    }
}

fn message(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(Error::Invalid(message)) => message,
        other => panic!("expected Error::Invalid, got {other:?}"),
    }
}

/// Create an entity as the writer would, with some fields.
fn human_entity(project: &mut Project, kind: &str, name: &str, fields: Value) -> Slug {
    let id = project.create_entity(&slug(kind), name).unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    for (k, v) in fields.as_object().unwrap() {
        meta.set_field(k, Some(v.clone()));
    }
    project.save_entity(meta, "Written by the writer.\n").unwrap();
    id
}

fn file_text(project: &Project, id: &Slug) -> String {
    fs::read_to_string(project.entity_path(id).unwrap()).unwrap()
}

/// A subtype with one field of each kind, made through the agent API.
fn ship_type(project: &mut Project) -> Slug {
    let ty: EntityType = toml::from_str(
        r#"
            name = "Ship"
            plural = "ships"
            parent = "vehicle"

            [[field]]
            key = "tons"
            kind = "number"

            [[field]]
            key = "launched"
            kind = "date"

            [[field]]
            key = "crew"
            kind = "list"

            [[field]]
            key = "captain"
            kind = "ref"
            to = "character"
        "#,
    )
    .unwrap();
    let id = slug("vehicle-ship");
    let outcome = project.agent_upsert_entity_type(&claude(), &id, ty, "Ships matter here.").unwrap();
    assert_eq!(outcome, WriteOutcome::Created { id: id.clone(), path: PathBuf::from("codex/types/vehicle-ship.toml") });
    id
}

mod annotations;
mod entities;
mod entity_types;
mod findings;
