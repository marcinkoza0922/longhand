//! Automatic entity links (`docs/design.md` §5): finding entity names and
//! aliases in prose, and the index of which scenes mention which entities.
//!
//! Matching rules:
//! - A name or alias matches only at word boundaries: the characters before
//!   and after the match are not letters or digits. So possessives match
//!   ("Mara's", "Voss’"), and "Marabel" doesn't match "Mara".
//! - Matching is case-sensitive, except that a name written with a lowercase
//!   first letter ("the Voss girl") also matches with it capitalized, as at
//!   the start of a sentence ("The Voss girl").
//! - Overlapping matches resolve leftmost, then longest: "Mara Voss" wins over
//!   "Mara" at the same place.
//! - A name shared by two or more entities is never linked automatically; it
//!   is reported as [`Ambiguous`] instead.
//! - Names shorter than two characters are ignored.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::Slug;

/// One linked occurrence of an entity in some prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// Byte range of the matched name in the prose (without a possessive `'s`).
    pub range: Range<usize>,
    pub entity: Slug,
}

/// A name that more than one entity uses, so it isn't linked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ambiguous {
    pub name: String,
    /// The entities that use the name, sorted.
    pub entities: Vec<Slug>,
}

/// An occurrence of an ambiguous name in some prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbiguousMention {
    pub range: Range<usize>,
    /// Index into [`Linker::ambiguous`].
    pub name: usize,
}

/// Finds entity names in prose. Built once from the bible and reused for
/// every scene; rebuild it when an entity's name or aliases change.
#[derive(Debug, Clone, Default)]
pub struct Linker {
    // Implementation detail; see `new`.
}

impl Linker {
    /// Build a linker from `(entity id, name, aliases)` triples.
    pub fn new<'a>(entities: impl IntoIterator<Item = (&'a Slug, &'a str, &'a [String])>) -> Self {
        let _ = entities.into_iter().count();
        todo!("core agent")
    }

    /// Linked mentions in `text`, sorted by start and non-overlapping.
    pub fn find(&self, text: &str) -> Vec<Mention> {
        let _ = text;
        todo!("core agent")
    }

    /// Occurrences of ambiguous names in `text`, sorted and non-overlapping
    /// with each other and with [`Self::find`]'s results.
    pub fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention> {
        let _ = text;
        todo!("core agent")
    }

    /// Names shared by more than one entity, sorted by name.
    pub fn ambiguous(&self) -> &[Ambiguous] {
        todo!("core agent")
    }

    /// Whether the linker has no names at all.
    pub fn is_empty(&self) -> bool {
        todo!("core agent")
    }
}

/// Which scenes mention which entities, with counts. Always rebuilt from
/// the files; never stored.
#[derive(Debug, Clone, Default)]
pub struct MentionIndex {
    /// scene → entity → number of mentions.
    by_scene: BTreeMap<Slug, BTreeMap<Slug, usize>>,
}

impl MentionIndex {
    /// Replace the counts for one scene from its prose.
    pub fn update_scene(&mut self, linker: &Linker, scene: &Slug, prose: &str) {
        let _ = (linker, scene, prose, &self.by_scene);
        todo!("core agent")
    }

    pub fn remove_scene(&mut self, scene: &Slug) {
        self.by_scene.remove(scene);
    }

    /// Entities mentioned in a scene with their counts, most mentioned first,
    /// then by id.
    pub fn entities_in(&self, scene: &Slug) -> Vec<(Slug, usize)> {
        let _ = scene;
        todo!("core agent")
    }

    /// Scenes that mention an entity, with counts, sorted by scene id.
    /// (Callers order them by reading order.)
    pub fn scenes_mentioning(&self, entity: &Slug) -> Vec<(Slug, usize)> {
        let _ = entity;
        todo!("core agent")
    }
}
