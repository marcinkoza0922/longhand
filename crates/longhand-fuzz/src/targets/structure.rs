//! `structure` exercises binder and Project settings operations on hand-edited
//! sections. The operations must preserve documents and keep a valid structure
//! free of mistakes. Except for moves, level changes must also preserve the
//! reading order of a project that starts without mistakes.

use longhand_core::Slug;
use longhand_core::levels::{Levels, ProjectPreset};
use longhand_core::structure::Structure;
use longhand_core::structure::schema::LevelChange;

use crate::input::Input;

/// How many bytes say what is done.
const OPS: usize = 24;

/// Input: a preset, what to do (24 bytes), and `structure.toml`.
pub fn run(data: &[u8]) {
    let mut input = Input::new(data);
    let preset = input.pick(&ProjectPreset::ALL).unwrap_or(ProjectPreset::ActChapter);
    let mut ops = input.header(OPS);
    let Some(text) = input.text() else { return };
    let Ok(mut structure) = toml::from_str::<Structure>(text) else { return };
    if structure.validate().is_err() {
        return;
    }
    let mut levels = preset.levels();
    while !ops.is_empty() {
        step(&mut structure, &mut levels, &mut ops);
    }
}

fn step(structure: &mut Structure, levels: &mut Levels, ops: &mut Input) {
    let before = structure.clone();
    let tidy = before.mistakes(levels).is_empty();
    let mut documents = sorted(&before);
    let op = ops.choice(7);
    let id = nth(ops, before.sections.iter().map(|s| s.id.clone()));
    let what = match (op, id) {
        (0, Some(id)) => {
            let up = ops.flag();
            let moved = structure.step_section(&id, up, levels);
            assert_eq!(moved, *structure != before, "step {id} says whether it moved");
            "a step"
        }
        (1, Some(id)) => {
            let Some(into) = nth(ops, before.section_places(&id, levels).into_iter()) else { return };
            structure.move_section(&id, into.as_ref(), levels).expect("a place that is offered is allowed");
            "a move"
        }
        (2, Some(id)) => {
            // Refused for the last manuscript while it holds sections.
            let Ok(unplaced) = structure.delete_section(&id, levels) else { return };
            documents.retain(|document| !unplaced.contains(document));
            "a deletion"
        }
        (3, _) => {
            let Some(document) = nth(ops, before.documents().cloned()) else { return };
            structure.step_document(&document, ops.flag(), levels);
            "a scene's step"
        }
        (4, near) => {
            let Some(level) = nth(ops, levels.iter().map(|l| l.id.clone())) else { return };
            structure.add_section(&level, "New", near.as_ref(), levels).expect("a section of any level can be added");
            "a new section"
        }
        (_, _) => {
            let change = change(levels, ops);
            let Ok(reshaped) = before.reshaped(levels, &change) else { return };
            if tidy && !matches!(change, LevelChange::Move { .. }) {
                assert!(reshaped.structure.documents().eq(before.documents()), "{change:?} changed the order of the scenes");
            }
            *structure = reshaped.structure;
            *levels = reshaped.levels;
            "a change of the levels"
        }
    };
    assert_eq!(sorted(structure), documents, "{what} lost scenes of {before:?}");
    structure.validate().expect("the app writes a structure it can read");
    let written = toml::to_string(structure).expect("a structure serializes");
    let again: Structure = toml::from_str(&written).expect("what was written parses");
    assert_eq!(&again, structure, "{what} changed on saving:\n{written}");
    if tidy {
        assert_eq!(structure.mistakes(levels), [], "{what} misplaced something in {before:?}");
    }
}

fn change(levels: &Levels, ops: &mut Input) -> LevelChange {
    let level = nth(ops, levels.iter().map(|l| l.id.clone())).unwrap_or_else(|| levels.lowest().id.clone());
    let parent = if ops.flag() { None } else { Some(level.clone()) };
    match ops.choice(6) {
        0 => LevelChange::Rename { level, name: "Other".into() },
        1 => LevelChange::Add { parent, name: "Added".into() },
        2 => LevelChange::Delete(level),
        3 => LevelChange::Manuscript { level, on: ops.flag() },
        4 => LevelChange::InBook { level, in_book: ops.flag() },
        _ => {
            let target = if ops.flag() { None } else { nth(ops, levels.iter().map(|l| l.id.clone())) };
            LevelChange::Move { level, parent: target, at: None }
        }
    }
}

fn nth<T>(ops: &mut Input, items: impl Iterator<Item = T>) -> Option<T> {
    let items: Vec<T> = items.collect();
    let ix = ops.choice(items.len());
    items.into_iter().nth(ix)
}

fn sorted(structure: &Structure) -> Vec<Slug> {
    let mut documents: Vec<Slug> = structure.documents().cloned().collect();
    documents.sort();
    documents
}
