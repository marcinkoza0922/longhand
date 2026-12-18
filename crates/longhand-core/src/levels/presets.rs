//! Structure presets and optional special leaf sections offered when creating
//! a new project.

use super::{Level, Levels};
use crate::Slug;

/// Structure presets offered when creating a new project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPreset {
    ActChapter,
    ChapterOnly,
    BookActChapter,
    Series,
}

/// Optional front- and back-matter leaf levels that can be included alongside
/// any [`ProjectPreset`]. Each is a standalone leaf text-file level whose
/// heading prints in the manuscript (`in_book = true`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpecialLeaf {
    Dedication,
    Foreword,
    Preface,
    Introduction,
    Prologue,
    Denouement,
    Epilogue,
    Afterword,
    Acknowledgments,
    Appendix,
}

impl SpecialLeaf {
    /// Front-matter leaf nodes in canonical book order (before the main body).
    pub const FRONT: [Self; 5] = [
        Self::Dedication,
        Self::Foreword,
        Self::Preface,
        Self::Introduction,
        Self::Prologue,
    ];

    /// Back-matter leaf nodes in canonical book order (after the main body).
    pub const BACK: [Self; 5] = [
        Self::Denouement,
        Self::Epilogue,
        Self::Afterword,
        Self::Acknowledgments,
        Self::Appendix,
    ];

    /// Every special leaf node in canonical reading order.
    pub const ALL: [Self; 10] = [
        Self::Dedication,
        Self::Foreword,
        Self::Preface,
        Self::Introduction,
        Self::Prologue,
        Self::Denouement,
        Self::Epilogue,
        Self::Afterword,
        Self::Acknowledgments,
        Self::Appendix,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Dedication => "Dedication",
            Self::Foreword => "Foreword",
            Self::Preface => "Preface",
            Self::Introduction => "Introduction",
            Self::Prologue => "Prologue",
            Self::Denouement => "Denouement",
            Self::Epilogue => "Epilogue",
            Self::Afterword => "Afterword",
            Self::Acknowledgments => "Acknowledgments",
            Self::Appendix => "Appendix",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Dedication => "dedication",
            Self::Foreword => "foreword",
            Self::Preface => "preface",
            Self::Introduction => "introduction",
            Self::Prologue => "prologue",
            Self::Denouement => "denouement",
            Self::Epilogue => "epilogue",
            Self::Afterword => "afterword",
            Self::Acknowledgments => "acknowledgments",
            Self::Appendix => "appendix",
        }
    }

    pub fn slug(self) -> Slug {
        Slug::new(self.key()).expect("special leaf key is a valid slug")
    }

    pub const fn is_front(self) -> bool {
        match self {
            Self::Dedication | Self::Foreword | Self::Preface | Self::Introduction | Self::Prologue => true,
            Self::Denouement | Self::Epilogue | Self::Afterword | Self::Acknowledgments | Self::Appendix => false,
        }
    }
}

impl ProjectPreset {
    pub const ALL: [Self; 4] = [
        Self::ActChapter,
        Self::ChapterOnly,
        Self::BookActChapter,
        Self::Series,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ActChapter => "Act › Chapter › Scene",
            Self::ChapterOnly => "Chapter › Scene",
            Self::BookActChapter => "Book › Act › Chapter › Scene",
            Self::Series => "Series (Volume › Act › Chapter › Scene)",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::ActChapter => "Standard novel with optional acts, chapters and scenes",
            Self::ChapterOnly => "Chapters holding scenes",
            Self::BookActChapter => "One work divided into books, acts, chapters and scenes",
            Self::Series => "Multiple volumes sharing a Codex",
        }
    }

    pub fn levels(self) -> Levels {
        match self {
            Self::ActChapter => Levels::from_chain_scene(&["Act", "Chapter", "Scene"], None),
            Self::ChapterOnly => Levels::from_chain_scene(&["Chapter", "Scene"], None),
            Self::BookActChapter => Levels::from_chain_scene(&["Book", "Act", "Chapter", "Scene"], None),
            Self::Series => Levels::from_chain_scene(&["Volume", "Act", "Chapter", "Scene"], Some(0)),
        }
    }

    /// Build this preset's levels with the selected special leaf nodes appended
    /// in canonical order under the manuscript level (for a series) or at root.
    pub fn levels_with(self, specials: &[SpecialLeaf]) -> Levels {
        let base = self.levels();
        if specials.is_empty() {
            return base;
        }
        let parent = base.manuscript().map(|m| m.id.clone());
        let mut out: Vec<Level> = base.into();
        for special in SpecialLeaf::ALL {
            if !specials.contains(&special) {
                continue;
            }
            let id = special.slug();
            let level = match parent.clone() {
                Some(p) => Level::under(id, special.name(), p),
                None => Level::new(id, special.name()),
            };
            out.push(level);
        }
        Levels::try_from(out).expect("preset with special leaf levels is valid")
    }
}
