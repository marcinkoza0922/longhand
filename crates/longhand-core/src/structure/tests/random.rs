//! Random structures: whatever is done to them, no scene is lost, nothing
//! breaks the schema, and a change of schema keeps the reading order.

use super::*;
use crate::levels::Role;
use crate::structure::schema::LevelChange;

/// A small linear congruential generator: the same runs every time.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }

    fn levels(&mut self) -> Levels {
        let count = self.below(4) + 1;
        let mut out: Vec<Level> = Vec::new();
        for ix in 0..count {
            let id = slug(&format!("l{ix}"));
            let parent = if ix == 0 || self.below(3) == 0 {
                None
            } else {
                Some(out[self.below(ix)].id.clone())
            };
            let mut level = Level::new(id, format!("L{ix}"));
            level.parent = parent;
            out.push(level);
        }
        // Optionally mark one level as Manuscript if valid.
        let candidate = self.below(count);
        if self.below(3) == 0 {
            let mut trial = out.clone();
            trial[candidate].role = Some(Role::Manuscript);
            if let Ok(valid) = Levels::try_from(trial) {
                return valid;
            }
        }
        Levels::try_from(out).unwrap_or_default()
    }

    /// A structure the schema allows, made by the app's own operations.
    fn structure(&mut self, levels: &Levels) -> Structure {
        let mut s = Structure::default();
        for _ in 0..self.below(12) {
            let level = self.pick_level(levels);
            let near = self.pick(&s);
            s.add_section(&level, "Section", near.as_ref(), levels).unwrap();
        }
        let mut scene = 0;
        for section in s.sections.iter_mut().filter(|s| levels.is_lowest(&s.level)) {
            for _ in 0..self.below(4) {
                scene += 1;
                section.scenes.push(slug(&format!("s{scene}")));
            }
        }
        s
    }

    fn pick_level(&mut self, levels: &Levels) -> Slug {
        let ix = self.below(levels.count());
        levels.iter().nth(ix).unwrap().id.clone()
    }

    fn pick(&mut self, s: &Structure) -> Option<Slug> {
        (!s.sections.is_empty()).then(|| s.sections[self.below(s.sections.len())].id.clone())
    }

    fn change(&mut self, levels: &Levels) -> LevelChange {
        let level = self.pick_level(levels);
        let parent = if self.below(2) == 0 { None } else { Some(self.pick_level(levels)) };
        match self.below(6) {
            0 => LevelChange::Rename { level, name: "Other".into() },
            1 => LevelChange::Add { parent, name: "New".into() },
            2 => LevelChange::Delete(level),
            3 => LevelChange::Manuscript { level, on: self.below(2) == 0 },
            4 => LevelChange::InBook { level, in_book: self.below(2) == 0 },
            _ => LevelChange::Move { level, parent, at: None },
        }
    }
}

fn check(s: &Structure, levels: &Levels, what: &str) {
    s.validate().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(s.mistakes(levels), [], "{what}: {}", show(s));
    let written: Structure = toml::from_str(&toml::to_string(s).unwrap()).unwrap();
    assert_eq!(&written, s, "{what}: written and read back");
}

#[test]
fn a_change_of_schema_keeps_every_scene_in_order() {
    let mut random = Random(1);
    let mut changed = 0;
    for _ in 0..4000 {
        let levels = random.levels();
        let before = random.structure(&levels);
        check(&before, &levels, "made");
        let change = random.change(&levels);
        let what = format!("{} with {levels:?}, {change:?}", show(&before));
        let Ok(after) = before.reshaped(&levels, &change) else { continue };
        changed += 1;
        check(&after.structure, &after.levels, &what);
        if matches!(change, LevelChange::Move { .. }) {
            // Detaching one sibling branch from a parent that still holds another
            // sibling branch can separate interleaved sections without losing scenes.
            let mut a: Vec<Slug> = after.structure.documents().cloned().collect();
            let mut b: Vec<Slug> = before.documents().cloned().collect();
            a.sort();
            b.sort();
            assert_eq!(a, b, "{what}: {}", show(&after.structure));
        } else {
            assert!(after.structure.documents().eq(before.documents()), "{what}: {}", show(&after.structure));
        }
    }
    assert!(changed > 2000, "{changed}");
}

#[test]
fn moving_and_deleting_lose_no_scene() {
    let mut random = Random(2);
    for _ in 0..4000 {
        let levels = random.levels();
        let mut s = random.structure(&levels);
        let Some(id) = random.pick(&s) else { continue };
        let before = s.clone();
        let mut scenes: Vec<Slug> = s.documents().cloned().collect();
        let what;
        match random.below(5) {
            0 => {
                let up = random.below(2) == 0;
                what = format!("{}: step {id}, up: {up}", show(&before));
                if s.step_section(&id, up, &levels) {
                    assert_ne!(s, before, "{what}");
                    assert!(s.step_section(&id, !up, &levels), "{what}: and back");
                    assert_eq!(s, before, "{what}: and back");
                    s.step_section(&id, up, &levels);
                }
            }
            1 => {
                let places = s.section_places(&id, &levels);
                let into = places[random.below(places.len())].clone();
                what = format!("{}: move {id} to {into:?}", show(&before));
                s.move_section(&id, into.as_ref(), &levels).unwrap();
                assert!(s.ancestors(&id).last().map(|s| &s.id) == into.as_ref(), "{what}: {}", show(&s));
            }
            3 => {
                let Some(beside) = random.pick(&s) else { continue };
                let after = random.below(2) == 0;
                what = format!("{}: move {id} beside {beside}, after: {after}", show(&before));
                let moved = s.move_section_beside(&id, &beside, after, &levels);
                assert_eq!(moved.is_ok(), before.can_be_beside(&id, &beside, &levels), "{what}");
                if moved.is_ok() {
                    let (id, beside) = (s.subtree(&id).unwrap(), s.subtree(&beside).unwrap());
                    assert!(if after { beside.end == id.start } else { id.end == beside.start }, "{what}: {}", show(&s));
                } else {
                    assert_eq!(s, before, "{what}");
                }
            }
            2 => {
                what = format!("{}: delete {id}", show(&before));
                let is_ms = before.section(&id).is_some_and(|sec| levels.is_manuscript(&sec.level));
                let Ok(unplaced) = s.delete_section(&id, &levels) else { continue };
                scenes.retain(|scene| !unplaced.contains(scene));
                if !is_ms {
                    assert!(s.documents().eq(&scenes), "{what}: the rest keeps its order: {}", show(&s));
                }
            }
            _ => {
                let Some(scene) = scenes.first().cloned() else { continue };
                what = format!("{}: step {scene}", show(&before));
                s.step_document(&scene, random.below(2) == 0, &levels);
            }
        }
        check(&s, &levels, &what);
        let mut after: Vec<Slug> = s.documents().cloned().collect();
        after.sort();
        scenes.sort();
        assert_eq!(after, scenes, "{what}");
    }
}

/// Sections whose `in` is anything at all, of levels that may not exist.
#[test]
fn hand_made_lists_keep_everything() {
    let mut random = Random(3);
    for _ in 0..4000 {
        let levels = random.levels();
        let count = random.below(8);
        let mut s = Structure::default();
        for ix in 0..count {
            s.sections.push(Section {
                role: None,
                excluded: false,
                hint: None,
                opening: Default::default(),
                show_in_contents: true,
                template: None,
                author: None,
                level: slug(&format!("l{}", random.below(5))),
                id: slug(&format!("x{ix}")),
                parent: (random.below(3) > 0).then(|| slug(&format!("x{}", random.below(count + 1)))),
                title: "X".into(),
                synopsis: String::new(),
                scenes: if random.below(2) == 0 { vec![slug(&format!("s{ix}"))] } else { vec![] },
                threads: Vec::new(),
            });
        }
        let text = toml::to_string(&s).unwrap();
        let read: Structure = toml::from_str(&text).unwrap();
        assert_eq!(read.sections.len(), count, "{text}");
        assert_eq!(read.depths().len(), count);
        let again: Structure = toml::from_str(&toml::to_string(&read).unwrap()).unwrap();
        assert_eq!(again, read, "{text}");
        let change = random.change(&levels);
        if let Ok(after) = read.reshaped(&levels, &change) {
            let sorted = |s: &Structure| {
                let mut scenes: Vec<Slug> = s.documents().cloned().collect();
                scenes.sort();
                scenes
            };
            assert_eq!(sorted(&after.structure), sorted(&read), "{change:?} with {levels:?}\n{text}");
        }
    }
}
