//! Image and spread AST types for the manuscript model (`Block::Image`,
//! `Inline::Image`) and [`BookAsset`].

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use crate::media::ImageMetrics;
use crate::{Project, media};

/// Inline image inside a paragraph alongside prose or line breaks.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineImage {
    pub path: String,
    pub alt: String,
    /// Height in em (`0.5..=4.0`, default `1.0`).
    pub height_em: f32,
}

/// Horizontal alignment of a block figure within the text column.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImageAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// How an image fills a plate or spread frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    #[default]
    Contain,
    Cover,
}

/// Whether a plate or spread floats cleanly between text or forces a break.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Placement {
    #[default]
    Float,
    Break,
}

/// How a panoramic two-page spread treats the book spine / gutter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpineMode {
    #[default]
    Continuous,
    Gutter,
    Overlap,
}

/// Per-spread spine setting, inheriting the edition's default or overriding it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpreadSpine {
    #[default]
    Edition,
    Override(SpineMode),
}

/// Image specification shared by plates, panoramic spreads and paired sides.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateImage {
    pub path: String,
    pub alt: String,
    pub caption: Option<String>,
    pub fit: FitMode,
    pub bleed: bool,
}

/// One side (verso or recto) of a paired two-page spread.
#[derive(Debug, Clone, PartialEq)]
pub enum SpreadSide {
    Image(PlateImage),
    Text(Vec<super::Block>),
}

/// Standalone block-level image or two-page spread.
#[derive(Debug, Clone, PartialEq)]
pub enum Figure {
    Block {
        path: String,
        alt: String,
        caption: Option<String>,
        /// Percentage of text column width (`10..=100`, default `100`).
        width_pct: u8,
        align: ImageAlign,
    },
    Plate {
        image: PlateImage,
        placement: Placement,
        facing_opening: bool,
    },
    PanoramicSpread {
        image: PlateImage,
        placement: Placement,
        spine: SpreadSpine,
    },
    PairedSpread {
        verso: SpreadSide,
        recto: SpreadSide,
        placement: Placement,
    },
}

/// Loaded manuscript image asset attached to a [`super::Book`].
#[derive(Debug, Clone, PartialEq)]
pub struct BookAsset {
    pub path: String,
    pub bytes: Vec<u8>,
    pub metrics: ImageMetrics,
}

/// Collect every image path referenced in `blocks` into `paths`.
pub(super) fn collect_block_paths(blocks: &[super::Block], paths: &mut BTreeSet<String>) {
    for block in blocks {
        match block {
            super::Block::Paragraph(inlines) | super::Block::Heading { content: inlines, .. } => {
                collect_inline_paths(inlines, paths);
            }
            super::Block::Quote(inner) | super::Block::Centered(inner) => {
                collect_block_paths(inner, paths);
            }
            super::Block::Image(figure) => match figure {
                Figure::Block { path, .. } => {
                    paths.insert(path.clone());
                }
                Figure::Plate { image, .. } | Figure::PanoramicSpread { image, .. } => {
                    paths.insert(image.path.clone());
                }
                Figure::PairedSpread { verso, recto, .. } => {
                    for side in [verso, recto] {
                        match side {
                            SpreadSide::Image(img) => {
                                paths.insert(img.path.clone());
                            }
                            SpreadSide::Text(inner) => collect_block_paths(inner, paths),
                        }
                    }
                }
            },
            super::Block::VisibleBreak | super::Block::SceneBreak | super::Block::Raw(_) => {}
        }
    }
}

fn collect_inline_paths(inlines: &[super::Inline], paths: &mut BTreeSet<String>) {
    for inline in inlines {
        match inline {
            super::Inline::Image(img) => {
                paths.insert(img.path.clone());
            }
            super::Inline::Emphasis(c)
            | super::Inline::Strong(c)
            | super::Inline::SmallCaps(c)
            | super::Inline::Styled(_, _, c) => collect_inline_paths(c, paths),
            super::Inline::Text(_) | super::Inline::Note(_) | super::Inline::LineBreak | super::Inline::Raw(_) => {}
        }
    }
}

/// Load and probe referenced assets from `project`, returning `(assets, missing)`.
pub(super) fn load_assets(
    project: &Project,
    paths: &BTreeSet<String>,
) -> (BTreeMap<String, BookAsset>, Vec<String>) {
    let mut assets = BTreeMap::new();
    let mut missing = Vec::new();
    for path in paths {
        let Ok(file) = media::file_path(project.root(), path) else {
            missing.push(path.clone());
            continue;
        };
        let Ok(bytes) = fs::read(&file) else {
            missing.push(path.clone());
            continue;
        };
        let hint = media::MediaKind::from_path(&file);
        let Ok(metrics) = media::probe_bytes(&file, &bytes, hint) else {
            missing.push(path.clone());
            continue;
        };
        assets.insert(path.clone(), BookAsset { path: path.clone(), bytes, metrics });
    }
    (assets, missing)
}
