//! Structure presets offered when creating a new project.

use super::Levels;

/// Structure presets offered when creating a new project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPreset {
    PartChapter,
    ChapterOnly,
    ActChapter,
    BookPartChapter,
    Series,
}

impl ProjectPreset {
    pub const ALL: [Self; 5] = [
        Self::PartChapter,
        Self::ChapterOnly,
        Self::ActChapter,
        Self::BookPartChapter,
        Self::Series,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::PartChapter => "Part › Chapter",
            Self::ChapterOnly => "Chapter",
            Self::ActChapter => "Act › Chapter",
            Self::BookPartChapter => "Book › Part › Chapter",
            Self::Series => "Series (Manuscript › Part › Chapter)",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::PartChapter => "Standard novel with optional parts and chapters",
            Self::ChapterOnly => "Flat list of chapters",
            Self::ActChapter => "Acts and chapters",
            Self::BookPartChapter => "One work divided into books, parts and chapters",
            Self::Series => "Multiple manuscripts sharing a Codex",
        }
    }

    pub fn levels(self) -> Levels {
        match self {
            Self::PartChapter => Levels::default(),
            Self::ChapterOnly => Levels::from_chain(&["Chapter"], None),
            Self::ActChapter => Levels::from_chain(&["Act", "Chapter"], None),
            Self::BookPartChapter => Levels::from_chain(&["Book", "Part", "Chapter"], None),
            Self::Series => Levels::from_chain(&["Manuscript", "Part", "Chapter"], Some(0)),
        }
    }
}
