//! `manuscript/structure.toml`: the order of chapters and scenes.
//!
//! Order lives here and never in filenames, so reordering touches one file.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{Error, Result, Slug};

pub const STRUCTURE_FILE: &str = "manuscript/structure.toml";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Structure {
    #[serde(default, rename = "chapter", skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub id: Slug,
    pub title: String,
    #[serde(default)]
    pub scenes: Vec<Slug>,
}

impl Structure {
    pub fn chapter(&self, id: &Slug) -> Option<&Chapter> {
        self.chapters.iter().find(|c| &c.id == id)
    }

    pub fn chapter_mut(&mut self, id: &Slug) -> Option<&mut Chapter> {
        self.chapters.iter_mut().find(|c| &c.id == id)
    }

    /// The chapter that contains `scene`, if any.
    pub fn chapter_of(&self, scene: &Slug) -> Option<&Chapter> {
        self.chapters.iter().find(|c| c.scenes.contains(scene))
    }

    /// All placed scenes, in reading order.
    pub fn scenes(&self) -> impl Iterator<Item = &Slug> {
        self.chapters.iter().flat_map(|c| c.scenes.iter())
    }

    pub fn chapter_index(&self, id: &Slug) -> Option<usize> {
        self.chapters.iter().position(|c| &c.id == id)
    }

    /// Where `scene` is placed: `(chapter index, index within the chapter)`.
    pub fn position(&self, scene: &Slug) -> Option<(usize, usize)> {
        self.chapters
            .iter()
            .enumerate()
            .find_map(|(c, chapter)| chapter.scenes.iter().position(|s| s == scene).map(|s| (c, s)))
    }

    /// Take `scene` out of its chapter. Returns whether it was placed.
    pub fn unplace(&mut self, scene: &Slug) -> bool {
        match self.position(scene) {
            Some((c, s)) => {
                if let Some(chapter) = self.chapters.get_mut(c) {
                    chapter.scenes.remove(s);
                }
                true
            }
            None => false,
        }
    }

    /// Move `scene` one step earlier or later in reading order. At the edge of
    /// a chapter it moves into the neighbouring chapter (to its end going up,
    /// to its start going down). An unplaced scene goes to the end of the last
    /// chapter going up. Returns whether anything moved.
    pub fn step_scene(&mut self, scene: &Slug, up: bool) -> bool {
        let Some((c, s)) = self.position(scene) else {
            if up && let Some(last) = self.chapters.last_mut() {
                last.scenes.push(scene.clone());
                return true;
            }
            return false;
        };
        // `position` found the scene at `(c, s)`, so these lookups succeed.
        let len = self.chapters.get(c).map_or(0, |chapter| chapter.scenes.len());
        match (up, s) {
            (true, 0) if c > 0 => {
                let Some([previous, chapter]) = self.chapters.get_mut(c - 1..=c) else { return false };
                previous.scenes.push(chapter.scenes.remove(0));
            }
            (true, 0) => return false,
            (false, s) if s + 1 == len && c + 1 < self.chapters.len() => {
                let Some([chapter, next]) = self.chapters.get_mut(c..=c + 1) else { return false };
                next.scenes.insert(0, chapter.scenes.remove(s));
            }
            (false, s) if s + 1 == len => return false,
            (up, s) => {
                let Some(chapter) = self.chapters.get_mut(c) else { return false };
                chapter.scenes.swap(s, if up { s - 1 } else { s + 1 });
            }
        }
        true
    }

    /// Move `chapter` one place earlier or later. Returns whether it moved.
    pub fn step_chapter(&mut self, chapter: &Slug, up: bool) -> bool {
        let Some(ix) = self.chapter_index(chapter) else { return false };
        let other = if up { ix.checked_sub(1) } else { Some(ix + 1).filter(|&i| i < self.chapters.len()) };
        match other {
            Some(other) => {
                self.chapters.swap(ix, other);
                true
            }
            None => false,
        }
    }

    /// Check that chapter ids are unique and that no scene is placed twice.
    pub fn validate(&self) -> Result<()> {
        let mut chapters = HashSet::new();
        let mut scenes = HashSet::new();
        for chapter in &self.chapters {
            if !chapters.insert(&chapter.id) {
                return Err(Error::Invalid(format!("chapter {} appears more than once", chapter.id)));
            }
            for scene in &chapter.scenes {
                if !scenes.insert(scene) {
                    return Err(Error::Invalid(format!("scene {scene} is placed more than once")));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    fn structure(chapters: &[(&str, &[&str])]) -> Structure {
        Structure {
            chapters: chapters
                .iter()
                .map(|(id, scenes)| Chapter {
                    id: slug(id),
                    title: id.to_string(),
                    scenes: scenes.iter().map(|s| slug(s)).collect(),
                })
                .collect(),
        }
    }

    fn layout(s: &Structure) -> Vec<Vec<&str>> {
        s.chapters.iter().map(|c| c.scenes.iter().map(Slug::as_str).collect()).collect()
    }

    #[test]
    fn scenes_step_within_and_across_chapters() {
        let mut s = structure(&[("one", &["a", "b"]), ("two", &["c"])]);
        assert!(s.step_scene(&slug("b"), true));
        assert_eq!(layout(&s), vec![vec!["b", "a"], vec!["c"]]);
        assert!(s.step_scene(&slug("a"), false));
        assert_eq!(layout(&s), vec![vec!["b"], vec!["a", "c"]]);
        assert!(s.step_scene(&slug("a"), true));
        assert_eq!(layout(&s), vec![vec!["b", "a"], vec!["c"]]);
        assert!(!s.step_scene(&slug("b"), true), "first scene can't go up");
        assert!(!s.step_scene(&slug("c"), false), "last scene can't go down");
        assert!(s.step_scene(&slug("loose"), true), "unplaced scene joins the last chapter");
        assert_eq!(layout(&s), vec![vec!["b", "a"], vec!["c", "loose"]]);
    }

    #[test]
    fn scene_steps_into_empty_chapter() {
        let mut s = structure(&[("one", &["a"]), ("two", &[]), ("three", &["b"])]);
        assert!(s.step_scene(&slug("a"), false));
        assert_eq!(layout(&s), vec![vec![], vec!["a"], vec!["b"]]);
    }

    #[test]
    fn chapters_step() {
        let mut s = structure(&[("one", &[]), ("two", &[])]);
        assert!(!s.step_chapter(&slug("one"), true));
        assert!(s.step_chapter(&slug("one"), false));
        assert_eq!(s.chapters[0].id.as_str(), "two");
        assert!(!s.step_chapter(&slug("one"), false));
    }
}
