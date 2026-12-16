//! Revision passes in a project (`docs/design/revision-tools.md`): the
//! passes, kept in `[revision]` of `longhand.toml`, and their marks across
//! the manuscript.

use super::Project;
use crate::manifest::RevisionPass;
use crate::story::records::THREAD_COLORS;
use crate::{Error, Result, Slug};

impl Project {
    /// The project's revision passes, in the order they were made.
    pub fn revision_passes(&self) -> &[RevisionPass] {
        &self.manifest.revision.passes
    }

    pub fn revision_pass(&self, id: &str) -> Option<&RevisionPass> {
        self.revision_passes().iter().find(|p| p.id.as_str() == id)
    }

    /// Replace the revision passes and write `longhand.toml`.
    pub fn set_revision_passes(&mut self, passes: Vec<RevisionPass>) -> Result<()> {
        let mut revision = self.manifest.revision.clone();
        for old in &revision.passes {
            if !passes.iter().any(|p| p.id == old.id) && !revision.retired_ids.contains(&old.id) {
                revision.retired_ids.push(old.id.clone());
            }
        }
        revision.passes = passes;
        self.change_section("revision", |m| &m.revision, &revision)
    }

    /// Add a pass named `name` with the next free color (the first palette
    /// slot no pass uses; when all are taken, round again). Returns its id,
    /// made from the name and unique among the passes.
    pub fn add_revision_pass(&mut self, name: &str) -> Result<Slug> {
        let name = name.trim();
        let base = Slug::from_title(name).ok_or_else(|| Error::Invalid(format!("“{name}” can't name a pass")))?;
        let passes = self.revision_passes();
        let id = Slug::unique(base, |s| {
            passes.iter().any(|p| &p.id == s) || self.manifest.revision.retired_ids.contains(s)
        });
        let color = next_pass_color(passes).to_owned();
        let mut passes = passes.to_vec();
        passes.push(RevisionPass { id: id.clone(), name: name.to_owned(), color, extra: Default::default() });
        self.set_revision_passes(passes)?;
        Ok(id)
    }

    /// Change a pass's name or color (a palette slot) and write
    /// `longhand.toml`. Its id stays, so its marks keep pointing at it.
    pub fn update_revision_pass(&mut self, id: &str, edit: impl FnOnce(&mut RevisionPass)) -> Result<()> {
        let mut passes = self.revision_passes().to_vec();
        let pass = passes.iter_mut().find(|p| p.id.as_str() == id).ok_or_else(|| no_pass(id))?;
        edit(pass);
        self.set_revision_passes(passes)
    }

    /// Delete a pass, accepting its marks in every scene but `except` (the
    /// open scene, whose editor accepts them itself). Returns how many marks
    /// were accepted.
    pub fn delete_revision_pass(&mut self, id: &str, except: Option<&Slug>) -> Result<usize> {
        let accepted = self.accept_revision_pass(id, except)?;
        let passes = self.revision_passes().iter().filter(|p| p.id.as_str() != id).cloned().collect();
        self.set_revision_passes(passes)?;
        Ok(accepted)
    }

    /// Accept every mark of a pass in every scene but `except`: drop the
    /// marks, keep the text. Returns how many were accepted.
    pub fn accept_revision_pass(&mut self, id: &str, except: Option<&Slug>) -> Result<usize> {
        let scenes: Vec<Slug> = self.annotations.keys().filter(|s| Some(*s) != except).cloned().collect();
        let mut accepted = 0;
        for scene in scenes {
            let mut set = self.annotations(&scene);
            let ids = set.accept_pass(id);
            if !ids.is_empty() {
                accepted += ids.len();
                self.set_annotations(&scene, set)?;
            }
        }
        Ok(accepted)
    }

    /// How many marks each pass has across the manuscript, by pass id.
    pub fn revision_mark_counts(&self) -> std::collections::BTreeMap<String, usize> {
        let mut counts = std::collections::BTreeMap::new();
        for set in self.annotations.values() {
            for (a, _) in set.iter().filter(|(a, _)| a.is_revision()) {
                *counts.entry(a.pass.clone().unwrap_or_default()).or_insert(0) += 1;
            }
        }
        counts
    }
}

/// The color a new pass gets: the first palette slot no pass uses, or, with
/// all taken, the slot after the last pass's count.
pub fn next_pass_color(passes: &[RevisionPass]) -> &'static str {
    THREAD_COLORS
        .iter()
        .find(|slot| !passes.iter().any(|p| p.color == **slot))
        .or_else(|| THREAD_COLORS.iter().cycle().nth(passes.len()))
        .copied()
        .unwrap_or_default()
}

fn no_pass(id: &str) -> Error {
    Error::Invalid(format!("there's no revision pass {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotation::{Annotation, SceneAnnotations};

    fn project() -> (tempfile::TempDir, Project) {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        (dir, project)
    }

    #[test]
    fn passes_are_saved_in_the_manifest_with_the_next_free_color() {
        let (_dir, mut project) = project();
        let first = project.add_revision_pass("Pass 2 – dialogue").unwrap();
        assert_eq!(first.as_str(), "pass-2-dialogue");
        let second = project.add_revision_pass("Pass 2 – dialogue").unwrap();
        assert_eq!(second.as_str(), "pass-2-dialogue-2", "ids are unique");
        assert!(project.add_revision_pass("  ").is_err());
        let colors: Vec<_> = project.revision_passes().iter().map(|p| p.color.as_str()).collect();
        assert_eq!(colors, ["thread-1", "thread-2"]);
        // A slot freed by recoloring is the next one taken.
        project.update_revision_pass(first.as_str(), |p| p.color = "thread-5".into()).unwrap();
        let third = project.add_revision_pass("Pacing").unwrap();
        assert_eq!(project.revision_pass(third.as_str()).unwrap().color, "thread-1");

        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.revision_passes(), project.revision_passes());
        let toml = std::fs::read_to_string(project.root().join(crate::project::MANIFEST_FILE)).unwrap();
        assert!(toml.contains("[[revision.passes]]"), "{toml}");
        assert!(toml.contains("name = \"Pass 2 – dialogue\""), "{toml}");
    }

    #[test]
    fn all_colors_taken_goes_round_again() {
        let pass = |n: usize| RevisionPass {
            id: Slug::new(format!("p{n}")).unwrap(),
            name: format!("P{n}"),
            color: THREAD_COLORS[n % 8].into(),
            extra: Default::default(),
        };
        let passes: Vec<_> = (0..9).map(pass).collect();
        assert_eq!(next_pass_color(&passes[..8]), "thread-1");
        assert_eq!(next_pass_color(&passes), "thread-2");
    }

    #[test]
    fn deleting_a_pass_accepts_its_marks_everywhere_but_the_open_scene() {
        let (_dir, mut project) = project();
        let pass = project.add_revision_pass("Dialogue").unwrap();
        let other = project.add_revision_pass("Pacing").unwrap();
        let chapter = project.create_chapter("One").unwrap();
        let a = project.create_scene(&chapter, "A").unwrap();
        let b = project.create_scene(&chapter, "B").unwrap();
        for scene in [&a, &b] {
            project.save_scene_prose(scene, "Nobody came. The tide was out.").unwrap();
            let mut set = SceneAnnotations::default();
            let prose = project.scene(scene).unwrap().prose().to_owned();
            set.add(Annotation::revision(pass.as_str(), "Nobody was waiting"), Some(0..11), &prose);
            set.add(Annotation::revision(other.as_str(), "sea"), Some(17..21), &prose);
            project.set_annotations(scene, set).unwrap();
        }
        assert_eq!(project.revision_mark_counts().get(pass.as_str()), Some(&2));
        let accepted = project.delete_revision_pass(pass.as_str(), Some(&b)).unwrap();
        assert_eq!(accepted, 1);
        assert_eq!(project.annotations(&a).count_pass(pass.as_str()), 0);
        assert_eq!(project.annotations(&a).count_pass(other.as_str()), 1, "other passes stay");
        assert_eq!(project.annotations(&b).count_pass(pass.as_str()), 1, "the open scene is left to its editor");
        assert!(project.revision_pass(pass.as_str()).is_none());
        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.annotations(&a).count_pass(pass.as_str()), 0, "saved");
    }
}
