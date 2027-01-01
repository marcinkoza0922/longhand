//! Hint-guided manuscript collation with smart hierarchy auto-detection and
//! ephemeral per-run overrides (`docs/design/sections/collation.md`).
//!
//! [`CollationPlan`] walks the binder in canonical reading order, filters out
//! excluded subtrees, unwraps transparent `Group` folders, honors explicit
//! [`CollationHint`] values (including arbitrary nesting such as `Act` inside
//! `Act`), and auto-detects clean folder hierarchies for unhinted items.
//! Per-item overrides live only in [`CollationOverrides`] during an interactive
//! collation session and are never persisted to `structure.toml`.

use std::collections::HashMap;

use crate::annotation::Kind;
use crate::structure::CollationHint;
use crate::{Project, Slug};

mod plan;
pub use plan::Navigation;
#[cfg(test)]
mod tests;

/// Base rule applied to unhinted items during collation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CollationRule {
    /// Detect clean folder hierarchies automatically while honoring hints.
    #[default]
    Auto,
    /// Unhinted folders become chapters; unhinted documents become scenes.
    ChaptersAndScenes,
    /// Unhinted outer folders become parts, inner folders chapters, documents scenes.
    PartsChaptersScenes,
    /// Every unhinted document becomes its own chapter; unhinted folders are transparent groups.
    EveryDocumentChapter,
    /// All unhinted documents flow in one untitled run; unhinted folders are transparent groups.
    SingleRun,
}

impl CollationRule {
    pub const ALL: [Self; 5] = [
        Self::Auto,
        Self::ChaptersAndScenes,
        Self::PartsChaptersScenes,
        Self::EveryDocumentChapter,
        Self::SingleRun,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto-detect",
            Self::ChaptersAndScenes => "Folders as Chapters",
            Self::PartsChaptersScenes => "Parts › Chapters › Scenes",
            Self::EveryDocumentChapter => "Every Document as Chapter",
            Self::SingleRun => "Single Continuous Draft",
        }
    }
}

/// Effective structural designation of an item in a collation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CollationRole {
    /// Major division (`Volume`, `Book`, `Part`, `Act`).
    Division(CollationHint),
    /// Numbered chapter opening.
    Chapter,
    /// Unnumbered special section (`Prologue`, `Interlude`, `Epilogue`, etc.).
    Special(CollationHint),
    /// Unit of prose separated from the preceding scene by a scene break.
    Scene,
    /// Unit of prose merged seamlessly into the preceding scene with no break.
    Continue,
    /// Transparent organizational folder that prints no heading.
    Group,
}

impl CollationRole {
    pub const fn from_hint(hint: CollationHint, is_document: bool) -> Self {
        match hint {
            CollationHint::Volume | CollationHint::Book | CollationHint::Part | CollationHint::Act => {
                Self::Division(hint)
            }
            CollationHint::Chapter => Self::Chapter,
            CollationHint::Scene => Self::Scene,
            // docs/spec/interchange.md#io-010 — only documents join prose.
            CollationHint::Section if is_document => Self::Continue,
            CollationHint::Section => Self::Group,
            CollationHint::Group => Self::Group,
            CollationHint::Dedication
            | CollationHint::Foreword
            | CollationHint::Preface
            | CollationHint::Introduction
            | CollationHint::Prologue
            | CollationHint::Interlude
            | CollationHint::Plate
            | CollationHint::Denouement
            | CollationHint::Epilogue
            | CollationHint::Afterword
            | CollationHint::Acknowledgments
            | CollationHint::Appendix
            | CollationHint::Glossary => Self::Special(hint),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Division(hint) | Self::Special(hint) => hint.name(),
            Self::Chapter => "Chapter",
            Self::Scene => "Scene",
            Self::Continue => "Continue (no break)",
            Self::Group => "Group (no heading)",
        }
    }

    pub const fn is_chapter_like(self) -> bool {
        matches!(self, Self::Chapter | Self::Special(_))
    }

    pub const fn is_division(self) -> bool {
        matches!(self, Self::Division(_))
    }

    /// Choices offered for ephemeral per-item overrides in the Collate UI.
    pub fn override_choices(is_document: bool) -> Vec<Self> {
        let mut out = Vec::new();
        if !is_document {
            out.push(Self::Division(CollationHint::Volume));
            out.push(Self::Division(CollationHint::Book));
            out.push(Self::Division(CollationHint::Part));
            out.push(Self::Division(CollationHint::Act));
            out.push(Self::Chapter);
            out.push(Self::Group);
        } else {
            out.push(Self::Chapter);
            out.push(Self::Scene);
            out.push(Self::Continue);
        }
        for hint in CollationHint::FRONT_MATTER
            .into_iter()
            .chain(CollationHint::BODY_SPECIAL)
            .chain(CollationHint::BACK_MATTER)
        {
            out.push(Self::Special(hint));
        }
        out
    }
}

/// Where an item's effective [`CollationRole`] came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesignationSource {
    Auto,
    Hint,
    Override,
}

impl DesignationSource {
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Hint => "hint",
            Self::Override => "override",
        }
    }
}

/// Ephemeral per-session collation tweaks. Never saved to `structure.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollationOverrides {
    /// Optional folder scoping the collation to one subtree (e.g. one book).
    pub root: Option<Slug>,
    /// Base rule for unhinted items.
    pub rule: CollationRule,
    /// Per-item include (`true`) or exclude (`false`) overrides.
    pub include: HashMap<Slug, bool>,
    /// Per-item designation overrides.
    pub designations: HashMap<Slug, CollationRole>,
}

impl CollationOverrides {
    pub fn for_root(root: Option<Slug>) -> Self {
        Self { root, ..Self::default() }
    }

    pub fn is_default(&self) -> bool {
        self.rule == CollationRule::Auto && self.include.is_empty() && self.designations.is_empty()
    }

    fn excluded(&self, section: &crate::structure::Section, inherited: bool) -> bool {
        self.include.get(&section.id).map_or(section.excluded || inherited, |&include| !include)
    }

    /// A child may override this run's exclusion of a parent. Remove the
    /// choice only when the child would already have that state without its
    /// own override (docs/spec/interchange.md#io-009).
    pub fn set_included(&mut self, project: &Project, id: &Slug, include: bool) {
        let Some(section) = project.structure.section(id) else { return };
        let inherited = project.structure.ancestors(id).into_iter().fold(false, |excluded, parent| {
            self.excluded(parent, excluded)
        });
        let included_by_default = !(section.excluded || inherited);
        if include != included_by_default {
            self.include.insert(id.clone(), include);
        } else {
            self.include.remove(id);
        }
    }

    pub fn reset_overrides(&mut self) {
        self.rule = CollationRule::Auto;
        self.include.clear();
        self.designations.clear();
    }
}

/// Counts of TODO and provisional passages in a document, section or collation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DraftMarkCounts {
    pub todo: usize,
    pub provisional: usize,
}

impl DraftMarkCounts {
    pub fn is_empty(self) -> bool {
        self.todo == 0 && self.provisional == 0
    }

    pub fn add(&mut self, other: Self) {
        self.todo += other.todo;
        self.provisional += other.provisional;
    }

    /// Human-readable summary like `"2 TODO and 1 provisional passage"`.
    pub fn summary(self) -> String {
        match (self.todo, self.provisional) {
            (0, 0) => String::new(),
            (t, 0) => format!("{t} TODO"),
            (0, 1) => "1 provisional passage".into(),
            (0, p) => format!("{p} provisional passages"),
            (t, 1) => format!("{t} TODO and 1 provisional passage"),
            (t, p) => format!("{t} TODO and {p} provisional passages"),
        }
    }
}

/// One binder item as resolved for the Collate workspace tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollatedItem {
    pub id: Slug,
    pub parent: Option<Slug>,
    pub title: String,
    pub depth: usize,
    pub is_document: bool,
    pub excluded: bool,
    pub binder_excluded: bool,
    pub role: CollationRole,
    pub source: DesignationSource,
    /// 1-based chapter number when this item opens a numbered chapter.
    pub chapter_number: Option<usize>,
    /// Words contributed by this item (own prose or included descendants).
    pub words: usize,
    /// TODO and provisional passages in this item (own prose or included descendants).
    pub draft_marks: DraftMarkCounts,
}

/// One document placed inside a [`CollatedChapter`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollatedScene {
    pub id: Slug,
    /// The scene boundary still applies if a later export filter removes
    /// the first section in this folder.
    pub(crate) scene_folder: Option<Slug>,
    /// When `true`, join blocks directly onto the preceding scene with no break.
    pub continue_prev: bool,
}

/// One chapter, special section, or untitled run assembled by collation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollatedChapter {
    pub id: Slug,
    pub title: String,
    /// `Some(n)` for numbered chapters; `None` for special sections and untitled runs.
    pub numbered: Option<usize>,
    /// Whether the section's title/opening should be printed.
    pub print_title: bool,
    /// Enclosing divisions `(id, title, depth 1..=4)`, outermost first.
    pub divisions: Vec<(Slug, String, u8)>,
    pub scenes: Vec<CollatedScene>,
}

/// The resolved collation plan, shared by the Collate UI, `Book` builder and live views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollationPlan {
    pub root: Option<Slug>,
    pub rule: CollationRule,
    pub items: Vec<CollatedItem>,
    pub chapters: Vec<CollatedChapter>,
    pub total_words: usize,
    pub included_documents: usize,
    /// Total TODO and provisional passages across included documents.
    pub draft_marks: DraftMarkCounts,
}

/// Count open TODO and provisional annotations in a single document.
pub fn document_draft_marks(project: &Project, document: &Slug) -> DraftMarkCounts {
    document_draft_marks_in(project, document, |_| true)
}

pub(crate) fn document_draft_marks_in(
    project: &Project,
    document: &Slug,
    included: impl Fn(&std::ops::Range<usize>) -> bool,
) -> DraftMarkCounts {
    let mut counts = DraftMarkCounts::default();
    for (annotation, range) in project.saved_annotations(document).iter() {
        if annotation.status.is_open() && annotation.is_draft_mark() && !annotation.is_reply()
            && range.is_some_and(|r| !r.is_empty() && included(r))
        {
            match annotation.kind {
                Kind::Todo => counts.todo += 1,
                Kind::Provisional => counts.provisional += 1,
                Kind::Comment
                | Kind::Suggestion
                | Kind::Link
                | Kind::NoLink
                | Kind::NextTime
                | Kind::Cut
                | Kind::SceneVersion
                | Kind::ReaderHighlight
                | Kind::Other(_) => {}
            }
        }
    }
    counts
}

/// Sum TODO and provisional passages for every scoped item (including
/// non-excluded descendants) and the overall included total.
pub(crate) fn compute_draft_marks(
    project: &Project,
    scoped: &[crate::structure::Section],
    children: &[Vec<usize>],
    excluded: &[bool],
) -> (Vec<DraftMarkCounts>, DraftMarkCounts) {
    let mut item_marks = vec![DraftMarkCounts::default(); scoped.len()];
    for ix in (0..scoped.len()).rev() {
        let mut own = DraftMarkCounts::default();
        if let Some(section) = scoped.get(ix) {
            for id in &section.scenes {
                own.add(document_draft_marks(project, id));
            }
        }
        if let Some(kids) = children.get(ix) {
            for &k in kids {
                if !excluded.get(k).copied().unwrap_or(false)
                    && let Some(&child) = item_marks.get(k)
                {
                    own.add(child);
                }
            }
        }
        if let Some(slot) = item_marks.get_mut(ix) {
            *slot = own;
        }
    }
    let mut total = DraftMarkCounts::default();
    for (ix, section) in scoped.iter().enumerate() {
        if !excluded.get(ix).copied().unwrap_or(false) {
            for id in &section.scenes {
                total.add(document_draft_marks(project, id));
            }
        }
    }
    (item_marks, total)
}
