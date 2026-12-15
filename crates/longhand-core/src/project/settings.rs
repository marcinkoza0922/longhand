//! The writer's settings in `longhand.toml` that the app changes: language
//! (the checker and the project dictionary), goals and versioning; and the
//! whole file as Novel settings write it, one key at a time.

use super::{MANIFEST_FILE, Manifest, write_atomic, write_toml};
use crate::manifest::FORMAT_VERSION;
use crate::{Error, Project, Result};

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
        self.change_manifest(|manifest| manifest.language.dictionary.push(word.to_owned()))
    }

    /// Replace `[goals]` in `longhand.toml`
    /// (`docs/design/editor/writing-aids.md`) and write the manifest,
    /// if they changed.
    pub fn set_goals(&mut self, goals: crate::manifest::Goals) -> Result<()> {
        if self.manifest.goals == goals {
            return Ok(());
        }
        self.change_manifest(|manifest| manifest.goals = goals)
    }

    /// Replace `[versioning]` in `longhand.toml`
    /// (`docs/design/version-control/milestone-9.md#remotes`) and write the
    /// manifest, if it changed.
    pub fn set_versioning(&mut self, versioning: crate::manifest::Versioning) -> Result<()> {
        if self.manifest.versioning == versioning {
            return Ok(());
        }
        self.change_manifest(|manifest| manifest.versioning = versioning)
    }

    /// Change the manifest and write it. After a failed write the one in
    /// memory is as it was, so trying again writes it.
    pub(super) fn change_manifest(&mut self, change: impl FnOnce(&mut Manifest)) -> Result<()> {
        let mut manifest = self.manifest.clone();
        change(&mut manifest);
        write_toml(&self.root.join(MANIFEST_FILE), &manifest, "manifest")?;
        self.manifest = manifest;
        Ok(())
    }

    /// Replace `longhand.toml` with `text` (Novel settings change one key
    /// with `toml_edit`, keeping the rest of the file), if it reads as a
    /// manifest of this project: the same id, a format this version knows.
    /// Nothing is written otherwise.
    pub fn write_manifest_text(&mut self, text: &str) -> Result<()> {
        let path = self.root.join(MANIFEST_FILE);
        let manifest: Manifest = toml::from_str(text).map_err(|e| Error::parse(&path, e))?;
        if manifest.id != self.manifest.id || manifest.format != FORMAT_VERSION {
            return Err(Error::Invalid(format!("{}: the project's id and format can't change", path.display())));
        }
        write_atomic(&path, text.as_bytes())?;
        let calendar = manifest.timeline.calendar != self.manifest.timeline.calendar;
        self.replace_manifest(manifest);
        if calendar {
            self.rebuild_calendars();
        }
        Ok(())
    }
}
