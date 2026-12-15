//! Mentions: the linker that finds entity names in prose, and the index of
//! which scenes mention which entities.

use crate::annotation::SceneAnnotations;
use crate::mentions::{Linker, MentionIndex};
use crate::{Project, Slug};

impl Project {
    /// Finds entity names in prose; current with the Codex.
    pub fn linker(&self) -> &Linker {
        &self.linker
    }

    /// Which scenes mention which entities; current with the saved prose.
    pub fn mentions(&self) -> &MentionIndex {
        &self.mentions
    }

    /// Rebuild the linker from the Codex and the index from every scene.
    pub(super) fn rebuild_mentions(&mut self) {
        self.linker = Linker::new(
            self.entities.iter().map(|(id, e)| (id, e.meta().name.as_str(), e.meta().aliases.as_slice())),
        );
        self.mentions = MentionIndex::default();
        for (id, scene) in &self.scenes {
            let overrides = self.annotations.get(id).map(SceneAnnotations::link_overrides).unwrap_or_default();
            self.mentions.update_scene(&self.linker, id, scene.prose(), &overrides);
        }
    }

    /// Recount one scene's mentions from its prose in memory.
    pub(super) fn update_scene_mentions(&mut self, id: &Slug) {
        match self.scenes.get(id) {
            Some(scene) => {
                let overrides = self.annotations.get(id).map(SceneAnnotations::link_overrides).unwrap_or_default();
                self.mentions.update_scene(&self.linker, id, scene.prose(), &overrides)
            }
            None => self.mentions.remove_scene(id),
        }
    }
}
