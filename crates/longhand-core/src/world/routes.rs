//! Pairwise raw distances and named/typed travel routes
//! (`codex/travel/routes/<slug>.toml`), one TOML file per link.

use serde::{Deserialize, Serialize};

use super::modes::TravelMedium;
use super::units::Quantity;
use crate::entity::Provenance;
use crate::story::records::SourceHashes;
use crate::story::structured::FactSpan;
use crate::{Error, Result, Slug};

/// Kind of distance link between two locations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteKind {
    /// Straight-line / geodesic separation ("as the crow flies").
    #[default]
    Raw,
    Road,
    Trail,
    Rail,
    River,
    Sea,
    AirCorridor,
    Hyperlane,
    Portal,
}

impl RouteKind {
    pub const ALL: [Self; 9] = [
        Self::Raw,
        Self::Road,
        Self::Trail,
        Self::Rail,
        Self::River,
        Self::Sea,
        Self::AirCorridor,
        Self::Hyperlane,
        Self::Portal,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Road => "road",
            Self::Trail => "trail",
            Self::Rail => "rail",
            Self::River => "river",
            Self::Sea => "sea",
            Self::AirCorridor => "air_corridor",
            Self::Hyperlane => "hyperlane",
            Self::Portal => "portal",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Raw => "Raw (straight-line)",
            Self::Road => "Road",
            Self::Trail => "Trail / pass",
            Self::Rail => "Rail",
            Self::River => "River / waterway",
            Self::Sea => "Sea lane",
            Self::AirCorridor => "Air corridor",
            Self::Hyperlane => "Hyperlane / space lane",
            Self::Portal => "Portal / wormhole",
        }
    }

    pub fn default_medium(self) -> TravelMedium {
        match self {
            Self::Raw | Self::Road | Self::Trail | Self::Rail => TravelMedium::Land,
            Self::River | Self::Sea => TravelMedium::Sea,
            Self::AirCorridor => TravelMedium::Air,
            Self::Hyperlane => TravelMedium::Space,
            Self::Portal => TravelMedium::Portal,
        }
    }
}

fn default_true() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

/// One raw distance or travel route file (`codex/travel/routes/<id>.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub id: Slug,
    /// Optional human label (e.g. `"King's Road"`, `"Ash Pass"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub from: Slug,
    pub to: Slug,
    #[serde(default)]
    pub kind: RouteKind,
    /// Distance along this link (`{ value, unit }`). Optional when `min_time` is set directly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Quantity>,
    /// Physical medium; defaults from `kind` when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medium: Option<TravelMedium>,
    /// Whether the link can be traversed from `to` back to `from` (default `true`).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub bidirectional: bool,
    /// Terrain / difficulty multiplier for `from -> to` (default `1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain_factor: Option<f64>,
    /// Optional separate difficulty multiplier for `to -> from` (e.g. upstream river = `2.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse_factor: Option<f64>,
    /// Optional direct minimum travel time floor (e.g. `"3d"` or `"5m"` for a portal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_time: Option<String>,
    /// Restrict this route to specific travel mode / vehicle IDs when non-empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_modes: Vec<Slug>,
    /// Exclude specific travel mode / vehicle IDs from using this route.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_modes: Vec<Slug>,
    /// Story-time span during which this link exists or has this length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid: Option<FactSpan>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default)]
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "SourceHashes::is_empty")]
    pub source_hashes: SourceHashes,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Route {
    pub fn new(id: Slug, from: Slug, to: Slug, kind: RouteKind, length: Option<Quantity>) -> Self {
        Self {
            id,
            name: String::new(),
            from,
            to,
            kind,
            length,
            medium: None,
            bidirectional: true,
            terrain_factor: None,
            reverse_factor: None,
            min_time: None,
            allowed_modes: Vec::new(),
            blocked_modes: Vec::new(),
            valid: None,
            note: String::new(),
            provenance: Provenance::Human,
            source_hashes: SourceHashes::new(),
            extra: toml::Table::new(),
        }
    }

    pub fn effective_medium(&self) -> TravelMedium {
        self.medium.clone().unwrap_or_else(|| self.kind.default_medium())
    }

    pub fn involves(&self, location: &Slug) -> bool {
        &self.from == location || &self.to == location
    }

    pub fn other_end(&self, location: &Slug) -> Option<&Slug> {
        if &self.from == location {
            Some(&self.to)
        } else if &self.to == location {
            Some(&self.from)
        } else {
            None
        }
    }

    pub fn display_name(&self) -> String {
        if !self.name.trim().is_empty() {
            self.name.clone()
        } else {
            self.kind.label().to_owned()
        }
    }

    pub fn from_toml(text: &str) -> std::result::Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| Error::serialize("route", e))
    }
}
