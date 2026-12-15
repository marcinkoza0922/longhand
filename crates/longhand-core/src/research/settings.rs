//! `[images]` settings: what to do with an image added to `research/`.
//!
//! The app's `config.toml` holds [`ImageSettings`]; a project's
//! `longhand.toml` may override any of them with [`ImageOverrides`]
//! (`docs/design/version-control/README.md#images-and-large-files`).

use serde::{Deserialize, Serialize};

use super::Format;

/// The default WebP and JPEG quality.
pub const DEFAULT_QUALITY: u8 = 85;

/// `[images]`: the answers to the two questions asked when images are added,
/// or `ask` to ask them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageSettings {
    pub convert: Convert,
    pub downscale: Downscale,
    /// WebP and JPEG quality, 1–100.
    pub quality: u8,
}

impl Default for ImageSettings {
    fn default() -> Self {
        Self { convert: Convert::Ask, downscale: Downscale::Ask, quality: DEFAULT_QUALITY }
    }
}

impl ImageSettings {
    /// These settings with a project's overrides applied.
    #[must_use]
    pub fn with_overrides(&self, overrides: &ImageOverrides) -> Self {
        Self {
            convert: overrides.convert.unwrap_or(self.convert),
            downscale: overrides.downscale.unwrap_or(self.downscale),
            quality: overrides.quality.unwrap_or(self.quality),
        }
    }

    /// Whether adding images needs the dialog: either question asks.
    pub fn asks(&self) -> bool {
        self.convert.answer().is_none() || self.downscale.answer().is_none()
    }
}

/// `convert` in `[images]`: the format question.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Convert {
    #[default]
    Ask,
    Keep,
    Webp,
    Jpeg,
}

impl Convert {
    /// The format to use, or `None` to ask.
    pub fn answer(self) -> Option<Format> {
        match self {
            Self::Ask => None,
            Self::Keep => Some(Format::Keep),
            Self::Webp => Some(Format::Webp),
            Self::Jpeg => Some(Format::Jpeg),
        }
    }
}

/// `downscale` in `[images]`: the resolution question. Written as `"ask"`,
/// `"keep"` or the longest edge in pixels, such as `1920`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DownscaleRepr", into = "DownscaleRepr")]
pub enum Downscale {
    #[default]
    Ask,
    Keep,
    /// At most this many pixels on the long edge.
    Max(u32),
}

impl Downscale {
    /// `Some(None)` to keep the resolution, `Some(Some(px))` for a largest
    /// long edge, or `None` to ask.
    pub fn answer(self) -> Option<Option<u32>> {
        match self {
            Self::Ask => None,
            Self::Keep => Some(None),
            Self::Max(px) => Some(Some(px)),
        }
    }
}

/// How [`Downscale`] is written in TOML: a word or a number.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum DownscaleRepr {
    Word(String),
    Pixels(u32),
}

impl TryFrom<DownscaleRepr> for Downscale {
    type Error = String;

    fn try_from(repr: DownscaleRepr) -> Result<Self, String> {
        match repr {
            DownscaleRepr::Word(word) if word == "ask" => Ok(Self::Ask),
            DownscaleRepr::Word(word) if word == "keep" => Ok(Self::Keep),
            DownscaleRepr::Pixels(0) => Err("downscale must be at least 1 pixel".to_owned()),
            DownscaleRepr::Pixels(px) => Ok(Self::Max(px)),
            DownscaleRepr::Word(word) => {
                Err(format!("downscale is \"ask\", \"keep\" or a size in pixels, not {word:?}"))
            }
        }
    }
}

impl From<Downscale> for DownscaleRepr {
    fn from(downscale: Downscale) -> Self {
        match downscale {
            Downscale::Ask => Self::Word("ask".to_owned()),
            Downscale::Keep => Self::Word("keep".to_owned()),
            Downscale::Max(px) => Self::Pixels(px),
        }
    }
}

/// `[images]` in `longhand.toml`: the project's own answers, each overriding
/// the app's [`ImageSettings`] when set.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageOverrides {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub convert: Option<Convert>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downscale: Option<Downscale>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<u8>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl ImageOverrides {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}
