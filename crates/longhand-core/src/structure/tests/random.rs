//! Random structures: whatever is done to them, no scene is lost, nothing
//! breaks the schema, and a change of schema keeps the reading order.

use super::*;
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
        let level = |ix: usize| Level { required: self.below(3) == 0, ..Level::new(slug(&format!("l{ix}")), format!("L{ix}")) };
        let mut levels: Vec<Level> = (0..count).map(level).collect();
        levels.last_mut().unwrap().required = false;
        Levels::try_from(levels).unwrap()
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
        match self.below(6) {
            0 => LevelChange::Rename { level, name: "Other".into() },
            1 => LevelChange::Add { at: self.below(5), name: "New".into(), required: self.below(2) == 0 },
            2 => LevelChange::Remove(level),
            3 => LevelChange::Require { level, required: self.below(2) == 0 },
            4 => LevelChange::InBook { level, in_book: false },
            _ => LevelChange::Preset(crate::levels::PRESETS[self.below(4)].iter().map(|n| (*n).to_owned()).collect()),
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
        // Refused: the only level removed, or a fifth added.
        let Ok(after) = before.reshaped(&levels, &change) else { continue };
        changed += 1;
        check(&after.structure, &after.levels, &what);
        assert!(after.structure.scenes().eq(before.scenes()), "{what}: {}", show(&after.structure));
        assert_eq!(after.effects.is_empty(), after.structure == before, "{what}: {:?}", after.effects);
    }
    assert!(changed > 3000, "{changed}");
}

#[test]
fn series_preview_wrapping_reuse_and_flatten_keep_the_order() {
    let mut random = Random(32);
    for _ in 0..500 {
        let levels = random.levels();
        let before = random.structure(&levels);
        let original = before.clone();
        let wrap = before.reshaped(&levels, &LevelChange::Series { title: "Harbour".into() });
        assert_eq!(before, original, "cancelled preview");
        if levels.count() == 4 {
            assert!(wrap.is_err());
        } else {
            let wrapped = wrap.unwrap();
            check(&wrapped.structure, &wrapped.levels, "series");
            let top = wrapped.levels.manuscript().unwrap();
            assert!(wrapped.structure.scenes().eq(before.scenes()));
            let single = wrapped.structure.reshaped(&wrapped.levels, &LevelChange::Remove(top.id.clone())).unwrap();
            assert_eq!((single.structure, single.levels), (original, levels.clone()));
        }
        if levels.count() > 1 {
            let series = before.reshaped(&levels, &LevelChange::Manuscripts(true)).unwrap();
            check(&series.structure, &series.levels, "reuse");
            let back = series.structure.reshaped(&series.levels, &LevelChange::Manuscripts(false)).unwrap();
            assert!(back.levels.manuscript().is_none());
            assert!(back.structure.scenes().eq(before.scenes()));
        }
    }
}

#[test]
fn moving_and_deleting_lose_no_scene() {
    let mut random = Random(2);
    for _ in 0..4000 {
        let levels = random.levels();
        let mut s = random.structure(&levels);
        let Some(id) = random.pick(&s) else { continue };
        let before = s.clone();
        let mut scenes: Vec<Slug> = s.scenes().cloned().collect();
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
                let Ok(unplaced) = s.delete_section(&id, &levels) else { continue };
                scenes.retain(|scene| !unplaced.contains(scene));
                assert!(s.scenes().eq(&scenes), "{what}: the rest keeps its order: {}", show(&s));
            }
            _ => {
                let Some(scene) = scenes.first().cloned() else { continue };
                what = format!("{}: step {scene}", show(&before));
                s.step_scene(&scene, random.below(2) == 0, &levels);
            }
        }
        check(&s, &levels, &what);
        let mut after: Vec<Slug> = s.scenes().cloned().collect();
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
                template: None, custom: Default::default(),
                level: slug(&format!("l{}", random.below(5))),
                id: slug(&format!("x{ix}")),
                parent: (random.below(3) > 0).then(|| slug(&format!("x{}", random.below(count + 1)))),
                title: "X".into(),
                scenes: if random.below(2) == 0 { vec![slug(&format!("s{ix}"))] } else { vec![] },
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
                let mut scenes: Vec<Slug> = s.scenes().cloned().collect();
                scenes.sort();
                scenes
            };
            assert_eq!(sorted(&after.structure), sorted(&read), "{change:?} with {levels:?}\n{text}");
        }
    }
}
