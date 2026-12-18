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
        let names: Vec<(&Slug, &str, Vec<String>)> = self
            .entities
            .iter()
            .map(|(id, e)| {
                let no_auto = self.resolved_entity_type(&e.meta().kind).is_some_and(|ty| ty.no_auto_link);
                if no_auto {
                    (id, "", e.meta().aliases.clone())
                } else {
                    (id, e.meta().name.as_str(), crate::entity::link_names(e.meta()))
                }
            })
            .collect();
        self.linker = Linker::new(names.iter().map(|(id, name, aliases)| (*id, *name, aliases.as_slice())));
        self.mentions = MentionIndex::default();
        if self.linker.is_empty() && self.annotations.is_empty() {
            return;
        }
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get).min(8);
        if self.scenes.len() < 16 || threads <= 1 {
            for (id, scene) in &self.scenes {
                let overrides = self.annotations.get(id).map(SceneAnnotations::link_overrides).unwrap_or_default();
                self.mentions.update_scene(&self.linker, id, scene.prose(), &overrides);
            }
            return;
        }
        let entries: Vec<(&Slug, &str, Option<&SceneAnnotations>)> = self
            .scenes
            .iter()
            .map(|(id, scene)| (id, scene.prose(), self.annotations.get(id)))
            .collect();
        let linker = &self.linker;
        let chunk_size = entries.len().div_ceil(threads);
        let chunks: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = entries
                .chunks(chunk_size)
                .map(|chunk| {
                    scope.spawn(move || {
                        let mut out = Vec::with_capacity(chunk.len());
                        for &(id, prose, annotations) in chunk {
                            let overrides = annotations.map(SceneAnnotations::link_overrides).unwrap_or_default();
                            let mut counts: std::collections::BTreeMap<Slug, usize> = std::collections::BTreeMap::new();
                            for mention in linker.find_with(prose, &overrides) {
                                *counts.entry(mention.entity).or_default() += 1;
                            }
                            if !counts.is_empty() {
                                out.push((id.clone(), counts));
                            }
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for chunk in chunks {
            for (id, counts) in chunk {
                self.mentions.insert_counts(id, counts);
            }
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
