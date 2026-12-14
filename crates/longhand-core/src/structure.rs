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
