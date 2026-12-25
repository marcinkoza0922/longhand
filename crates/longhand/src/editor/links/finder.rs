//! Finding linked and ambiguous entity names in scene prose, behind a trait
//! so editor tests can substitute a stand-in linker.

use std::ops::Range;

use longhand_core::mentions::{Ambiguous, AmbiguousMention, LinkOverride, Linker, Mention};

/// Finds entity names in text: the [`Linker`], or a stand-in in tests.
pub(in crate::editor) trait Finder {
    fn find(&self, text: &str) -> Vec<Mention>;
    fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention>;
    fn ambiguous(&self) -> &[Ambiguous];

    /// [`Self::find`] with `link` and `no-link` overrides applied (see
    /// [`Linker::find_with`]).
    fn find_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<Mention> {
        let covered = |r: &Range<usize>| overrides.iter().any(|o| o.range.start < r.end && r.start < o.range.end);
        let mut out: Vec<Mention> = self.find(text).into_iter().filter(|m| !covered(&m.range)).collect();
        out.extend(overrides.iter().filter_map(|o| {
            Some(Mention {
                range: o.range.clone(),
                entity: o.target.clone()?,
                field: o.field.clone(),
                field_value: o.field_value.clone(),
                manual: true,
            })
        }));
        out.sort_by_key(|m| (m.range.start, m.range.end));
        out
    }

    /// [`Self::find_ambiguous`] without the names an override covers.
    fn find_ambiguous_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<AmbiguousMention> {
        let covered = |r: &Range<usize>| overrides.iter().any(|o| o.range.start < r.end && r.start < o.range.end);
        self.find_ambiguous(text).into_iter().filter(|m| !covered(&m.range)).collect()
    }

    /// Both linked mentions and ambiguous names together.
    fn find_all_with(&self, text: &str, overrides: &[LinkOverride]) -> (Vec<Mention>, Vec<AmbiguousMention>) {
        (self.find_with(text, overrides), self.find_ambiguous_with(text, overrides))
    }
}

impl Finder for Linker {
    fn find(&self, text: &str) -> Vec<Mention> {
        Linker::find(self, text)
    }

    fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention> {
        Linker::find_ambiguous(self, text)
    }

    fn ambiguous(&self) -> &[Ambiguous] {
        Linker::ambiguous(self)
    }

    fn find_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<Mention> {
        Linker::find_with(self, text, overrides)
    }

    fn find_ambiguous_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<AmbiguousMention> {
        Linker::find_ambiguous_with(self, text, overrides)
    }

    fn find_all_with(&self, text: &str, overrides: &[LinkOverride]) -> (Vec<Mention>, Vec<AmbiguousMention>) {
        Linker::find_all_with(self, text, overrides)
    }
}
