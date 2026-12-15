//! The writer's settings in `longhand.toml` that the app changes: language
//! (the checker and the project dictionary), goals and versioning.

use super::{MANIFEST_FILE, write_toml};
use crate::{Project, Result};

impl Project {
    /// A spelling and grammar checker for this project: its `[language]`
    /// settings plus every entity name and alias. Rebuild it when those
    /// change.
    pub fn language_checker(&self) -> crate::language::Checker {
        self.language_checker_builder()()
    }

    /// Like [`Self::language_checker`], but returns the work of building it,
    /// to run on another thread: the first checker in a process takes a few
    /// hundred milliseconds while Harper loads its dictionary.
    pub fn language_checker_builder(&self) -> impl FnOnce() -> crate::language::Checker + Send + 'static {
        let settings = self.manifest.language.clone();
        let names: Vec<String> = self
            .entities
            .values()
            .flat_map(|e| std::iter::once(&e.meta().name).chain(&e.meta().aliases))
            .cloned()
            .collect();
        move || crate::language::Checker::new(&settings, names.iter().map(String::as_str))
    }

    /// Accept `word` as correctly spelled in this project: add it to
    /// `[language] dictionary` in `longhand.toml` (once).
    pub fn add_to_dictionary(&mut self, word: &str) -> Result<()> {
        let word = word.trim();
        if word.is_empty() || self.manifest.language.dictionary.iter().any(|w| w == word) {
            return Ok(());
        }
        self.manifest.language.dictionary.push(word.to_owned());
        write_toml(&self.root.join(MANIFEST_FILE), &self.manifest, "manifest")
    }

    /// Replace `[goals]` in `longhand.toml`
    /// (`docs/design/editor/writing-aids.md`) and write the manifest,
    /// if they changed.
    pub fn set_goals(&mut self, goals: crate::manifest::Goals) -> Result<()> {
        if self.manifest.goals == goals {
            return Ok(());
        }
        self.manifest.goals = goals;
        write_toml(&self.root.join(MANIFEST_FILE), &self.manifest, "manifest")
    }

    /// Replace `[versioning]` in `longhand.toml`
    /// (`docs/design/version-control/milestone-9.md#remotes`) and write the
    /// manifest, if it changed.
    pub fn set_versioning(&mut self, versioning: crate::manifest::Versioning) -> Result<()> {
        if self.manifest.versioning == versioning {
            return Ok(());
        }
        self.manifest.versioning = versioning;
        write_toml(&self.root.join(MANIFEST_FILE), &self.manifest, "manifest")
    }
}
