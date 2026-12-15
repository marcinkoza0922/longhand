//! `structure`: the manuscript's sections, as anyone may have written them
//! by hand, through what the binder and Novel settings do to them. No
//! scene is ever lost, changing the levels keeps the scenes of a novel
//! without mistakes in order, and nothing the app does makes a mistake.

use longhand_core::Slug;
use longhand_core::levels::{Level, Levels, PRESETS};
use longhand_core::structure::Structure;
use longhand_core::structure::schema::LevelChange;

use crate::input::Input;

/// How many bytes say what is done.
const OPS: usize = 24;

/// Input: the levels (a preset, then whether each is required), what to do
/// (24 bytes) and `structure.toml`.
pub fn run(data: &[u8]) {
    let mut input = Input::new(data);
    let preset = input.pick(PRESETS).unwrap_or(&["Chapter"]);
    let required: Vec<bool> = (0..4).map(|_| input.flag()).collect();
    let mut ops = input.header(OPS);
    let Some(text) = input.text() else { return };
    let Ok(mut structure) = toml::from_str::<Structure>(text) else { return };
    if structure.validate().is_err() {
        return;
    }
    let Some(mut levels) = made(preset, &required) else { return };
    while !ops.is_empty() {
        step(&mut structure, &mut levels, &mut ops);
    }
}

fn made(names: &[&str], required: &[bool]) -> Option<Levels> {
    let levels = names.iter().zip(required).map(|(name, required)| {
        let mut level = Level::new(Slug::from_title(name)?, *name);
        level.required = *required;
        Some(level)
    });
    Levels::try_from(levels.collect::<Option<Vec<_>>>()?).ok()
}

fn step(structure: &mut Structure, levels: &mut Levels, ops: &mut Input) {
    let before = structure.clone();
    let tidy = before.mistakes(levels).is_empty();
    let mut scenes = sorted(&before);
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
            // Refused for the last one of a required level.
            let Ok(unplaced) = structure.delete_section(&id, levels) else { return };
            scenes.retain(|scene| !unplaced.contains(scene));
            "a deletion"
        }
        (3, _) => {
            let Some(scene) = nth(ops, before.scenes().cloned()) else { return };
            structure.step_scene(&scene, ops.flag(), levels);
            "a scene's step"
        }
        (4, near) => {
            let Some(level) = nth(ops, levels.iter().map(|l| l.id.clone())) else { return };
            structure.add_section(&level, "New", near.as_ref(), levels).expect("a section of any level can be added");
            "a new section"
        }
        (_, _) => {
            let change = change(levels, ops);
            // Refused: the only level removed, a fifth added, a name taken.
            let Ok(reshaped) = before.reshaped(levels, &change) else { return };
            if tidy {
                assert!(reshaped.structure.scenes().eq(before.scenes()), "{change:?} changed the order of the scenes");
            }
            *structure = reshaped.structure;
            *levels = reshaped.levels;
            "a change of the levels"
        }
    };
    assert_eq!(sorted(structure), scenes, "{what} lost scenes of {before:?}");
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
    match ops.choice(5) {
        0 => LevelChange::Rename { level, name: "Other".into() },
        1 => LevelChange::Add { at: ops.choice(5), name: "Added".into(), required: ops.flag() },
        2 => LevelChange::Remove(level),
        3 => LevelChange::Require { level, required: ops.flag() },
        _ => {
            let names = ops.pick(PRESETS).unwrap_or_default();
            LevelChange::Preset(names.iter().map(|name| (*name).to_owned()).collect())
        }
    }
}

fn nth<T>(ops: &mut Input, items: impl Iterator<Item = T>) -> Option<T> {
    let items: Vec<T> = items.collect();
    let ix = ops.choice(items.len());
    items.into_iter().nth(ix)
}

fn sorted(structure: &Structure) -> Vec<Slug> {
    let mut scenes: Vec<Slug> = structure.scenes().cloned().collect();
    scenes.sort();
    scenes
}
