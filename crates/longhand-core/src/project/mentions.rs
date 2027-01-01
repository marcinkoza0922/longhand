//! Mentions: the linker that finds entity names in prose, and the index of
//! which documents mention which entities.

use crate::annotation::DocumentAnnotations;
use crate::entity::{LinkNameParts, link_name_parts};
use crate::mentions::{LinkEntity, Linker, MentionIndex};
use crate::{Project, Slug};

impl Project {
    /// Finds entity names in prose; current with the Codex.
    pub fn linker(&self) -> &Linker {
        &self.linker
    }

    /// Which documents mention which entities; current with the saved prose.
    pub fn mentions(&self) -> &MentionIndex {
        &self.mentions
    }

    /// Rebuild the linker from the Codex and the index from every document.
    pub(super) fn rebuild_mentions(&mut self) {
        let entries: Vec<(&Slug, &str, LinkNameParts)> = self
            .entities
            .iter()
            .map(|(id, e)| {
                let no_auto = self.entity_type(&e.meta().kind).is_some_and(|ty| ty.no_auto_link);
                let parts = link_name_parts(e.meta());
                if no_auto {
                    (id, "", parts)
                } else {
                    (id, e.meta().name.as_str(), parts)
                }
            })
            .collect();
        self.linker = Linker::from_entities(entries.iter().map(|(id, name, parts)| LinkEntity {
            id,
            name,
            first_names: &parts.first_names,
            last_names: &parts.last_names,
            aliases: &parts.aliases,
            extra_names: &parts.extra_names,
        }));
        self.mentions = MentionIndex::default();
        if self.linker.is_empty() && self.annotations.is_empty() {
            return;
        }
        let documents = self.documents.iter().collect();
        let counts = super::map_batch(documents, |(id, document)| {
            let overrides = self.annotations.get(id).map(DocumentAnnotations::link_overrides).unwrap_or_default();
            (id, MentionIndex::counts(&self.linker, document.prose(), &overrides))
        });
        for (id, counts) in counts {
            if !counts.is_empty() {
                self.mentions.insert_counts(id.clone(), counts);
            }
        }
    }

    /// Recount one document's mentions from its prose in memory.
    pub(super) fn update_document_mentions(&mut self, id: &Slug) {
        match self.documents.get(id) {
            Some(document) => {
                let overrides = self.annotations.get(id).map(DocumentAnnotations::link_overrides).unwrap_or_default();
                self.mentions.update_document(&self.linker, id, document.prose(), &overrides)
            }
            None => self.mentions.remove_document(id),
        }
    }
}
