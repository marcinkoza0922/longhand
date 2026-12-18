//! Travel modes (`codex/travel/modes.toml`), built-in presets, Vehicle
//! derivation, and physics models (constant speed, brachistochrone
//! flip-and-burn, and non-Euclidean hops).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::units::{Quantity, SPEED_OF_LIGHT_MPS, UnitCatalog, time_unit_seconds};
use crate::story::structured::FactSpan;
use crate::{Error, Result, Slug};

/// Physical medium a travel mode or route uses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelMedium {
    #[default]
    Land,
    Sea,
    Air,
    Space,
    Portal,
    #[serde(untagged)]
    Custom(String),
}

impl TravelMedium {
    pub const BUILTIN: [&'static str; 5] = ["land", "sea", "air", "space", "portal"];

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "land" | "road" | "ground" => Self::Land,
            "sea" | "water" | "river" => Self::Sea,
            "air" | "flight" => Self::Air,
            "space" | "void" => Self::Space,
            "portal" | "teleport" | "wormhole" => Self::Portal,
            other => Self::Custom(other.to_owned()),
        }
    }

    pub fn key(&self) -> &str {
        match self {
            Self::Land => "land",
            Self::Sea => "sea",
            Self::Air => "air",
            Self::Space => "space",
            Self::Portal => "portal",
            Self::Custom(s) => s.as_str(),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Land => "Land".into(),
            Self::Sea => "Sea".into(),
            Self::Air => "Air".into(),
            Self::Space => "Space".into(),
            Self::Portal => "Portal".into(),
            Self::Custom(s) => crate::entity::humanize(s),
        }
    }

    /// Air and space modes travel along straight-line `raw` distances directly.
    pub fn uses_raw_distance(&self) -> bool {
        matches!(self, Self::Air | Self::Space)
    }
}

/// Travel-time calculation model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelModel {
    /// `time = distance / speed`, adjusted for `max_hours_per_day` and `fixed_overhead`.
    #[default]
    ConstantSpeed,
    /// Constant acceleration flip-and-burn (`accel`, optional `max_speed` cap, relativistic near `c`).
    Brachistochrone,
    /// Non-Euclidean custom dimension (e.g. `hyperspace` `jump`s at `min_time_per_unit`).
    NonEuclidean,
}

impl TravelModel {
    pub fn label(self) -> &'static str {
        match self {
            Self::ConstantSpeed => "Constant speed",
            Self::Brachistochrone => "Constant acceleration (brachistochrone)",
            Self::NonEuclidean => "Non-Euclidean units (jumps / hops)",
        }
    }
}

/// One travel mode (built-in preset, custom entry in `codex/travel/modes.toml`,
/// or derived from a `Vehicle` Codex entry).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TravelMode {
    pub id: Slug,
    pub name: String,
    #[serde(default)]
    pub medium: TravelMedium,
    #[serde(default)]
    pub model: TravelModel,
    /// Maximum / optimistic speed used for the travel-time **floor** (or speed cap for brachistochrone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_speed: Option<Quantity>,
    /// Typical / sustained cruising speed (optional, for realistic estimate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typical_speed: Option<Quantity>,
    /// Maximum active travel hours per day (default 24; e.g. 10 for marching/riding).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_hours_per_day: Option<f64>,
    /// Fixed embarkation / launch / jump-spool overhead (e.g. `"2h"`, `"30m"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_overhead: Option<String>,
    /// Advanced: constant acceleration for `Brachistochrone` (e.g. `{ value = 1, unit = "g" }`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accel: Option<Quantity>,
    /// Advanced: custom unit dimension for `NonEuclidean` (e.g. `"hyperspace"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<String>,
    /// Advanced: minimum duration per base unit for `NonEuclidean` (e.g. `"6h"` per jump).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_time_per_unit: Option<String>,
    /// Optional story-time availability span (e.g. tech invented or magic lost at an event).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid: Option<FactSpan>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Set to the Vehicle entity ID when derived dynamically from a `Vehicle` Codex entry.
    #[serde(skip)]
    pub from_vehicle: Option<Slug>,
}

impl TravelMode {
    /// Parse `fixed_overhead` (e.g. `"2h"`, `"1d 6h"`, `"30m"`) into seconds.
    pub fn overhead_secs(&self, hours_per_day: f64) -> f64 {
        self.fixed_overhead
            .as_deref()
            .and_then(|s| parse_duration_secs(s, hours_per_day))
            .unwrap_or(0.0)
    }

    /// Estimate travel duration in seconds over `distance_meters` (for Euclidean models).
    /// When `floor = true`, uses `max_speed`; otherwise prefers `typical_speed`.
    pub fn estimate_meters_secs(
        &self,
        distance_meters: f64,
        terrain_factor: f64,
        units: &UnitCatalog,
        hours_per_day: f64,
        floor: bool,
    ) -> Option<f64> {
        if !distance_meters.is_finite() || distance_meters < 0.0 {
            return None;
        }
        let eff_dist = distance_meters * terrain_factor.max(0.01);
        let overhead = self.overhead_secs(hours_per_day);
        match self.model {
            TravelModel::ConstantSpeed => {
                let speed_q = if floor {
                    self.max_speed.as_ref().or(self.typical_speed.as_ref())?
                } else {
                    self.typical_speed.as_ref().or(self.max_speed.as_ref())?
                };
                let speed_mps = units.to_mps(speed_q, hours_per_day).ok()?;
                if speed_mps <= 0.0 {
                    return None;
                }
                let moving_secs = eff_dist / speed_mps;
                Some(overhead + apply_daily_rest(moving_secs, self.max_hours_per_day, hours_per_day))
            }
            TravelModel::Brachistochrone => {
                let accel_q = self.accel.as_ref()?;
                let accel = units.to_mps2(accel_q).ok()?;
                if accel <= 0.0 {
                    return None;
                }
                let cap_mps = self
                    .max_speed
                    .as_ref()
                    .and_then(|q| units.to_mps(q, hours_per_day).ok())
                    .filter(|v| *v > 0.0);
                let moving_secs = brachistochrone_secs(eff_dist, accel, cap_mps);
                Some(overhead + moving_secs)
            }
            TravelModel::NonEuclidean => None,
        }
    }

    /// Estimate travel duration in seconds for a `NonEuclidean` custom-dimension distance.
    pub fn estimate_custom_secs(&self, base_units: f64, hours_per_day: f64) -> Option<f64> {
        if self.model != TravelModel::NonEuclidean || !base_units.is_finite() || base_units < 0.0 {
            return None;
        }
        let rate = parse_duration_secs(self.min_time_per_unit.as_deref()?, hours_per_day)?;
        let overhead = self.overhead_secs(hours_per_day);
        Some(overhead + base_units * rate)
    }
}

/// Apply daily rest pauses when a trip exceeds `max_hours_per_day`.
fn apply_daily_rest(moving_secs: f64, max_hours_per_day: Option<f64>, hours_per_day: f64) -> f64 {
    let day_hours = hours_per_day.max(1.0);
    let Some(active_hours) = max_hours_per_day.filter(|h| *h > 0.0 && *h < day_hours) else {
        return moving_secs;
    };
    let active_secs = active_hours * 3_600.0;
    if moving_secs <= active_secs {
        return moving_secs;
    }
    let full_days = (moving_secs / active_secs).floor();
    let remainder = moving_secs - full_days * active_secs;
    let day_secs = day_hours * 3_600.0;
    if remainder < 1e-6 {
        (full_days - 1.0) * day_secs + active_secs
    } else {
        full_days * day_secs + remainder
    }
}

/// Flip-and-burn travel time (coordinate time) in seconds for distance `d` at
/// constant proper acceleration `a`, with optional speed cap `v_cap`.
/// Uses relativistic equations when peak classical speed exceeds `0.05 c`.
pub fn brachistochrone_secs(d: f64, a: f64, v_cap: Option<f64>) -> f64 {
    if d <= 0.0 || a <= 0.0 {
        return 0.0;
    }
    let c = SPEED_OF_LIGHT_MPS;
    let max_v = v_cap.map_or(c * 0.999_999, |v| v.min(c * 0.999_999));
    // Classical half-distance peak velocity: sqrt(a * d)
    let v_peak_classical = (a * d).sqrt();
    if v_peak_classical < 0.05 * c && v_peak_classical <= max_v {
        return 2.0 * (d / a).sqrt();
    }
    // Relativistic flip-and-burn (coordinate time, constant proper acceleration `a`):
    // Half distance x = d/2; accel distance to reach max_v:
    // gamma_max = 1 / sqrt(1 - (v/c)^2), x_accel = (c^2 / a) * (gamma_max - 1)
    let beta = (max_v / c).clamp(0.0, 0.999_999);
    let gamma_max = 1.0 / (1.0 - beta * beta).sqrt();
    let x_half = d * 0.5;
    let x_accel = (c * c / a) * (gamma_max - 1.0);
    if x_half <= x_accel {
        // Pure flip-and-burn: t_half = sqrt((x_half / c)^2 + 2 * x_half / a)
        let t_half = ((x_half / c).powi(2) + 2.0 * x_half / a).sqrt();
        2.0 * t_half
    } else {
        // Accelerate to max_v, coast, decelerate.
        let t_accel = (c / a) * (gamma_max * gamma_max - 1.0).sqrt();
        let d_coast = d - 2.0 * x_accel;
        2.0 * t_accel + d_coast / max_v
    }
}

/// Parse a human duration string like `"2h"`, `"3d 6h"`, `"45m"`, `"1w"` into seconds.
pub fn parse_duration_secs(text: &str, hours_per_day: f64) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut total = 0.0;
    let mut matched = false;
    let mut rest = trimmed;
    while !rest.is_empty() {
        rest = rest.trim_start();
        let num_end = rest
            .char_indices()
            .find(|&(_, ch)| !(ch.is_ascii_digit() || ch == '.'))
            .map_or(rest.len(), |(ix, _)| ix);
        if num_end == 0 {
            return None;
        }
        let val: f64 = rest.get(..num_end)?.parse().ok()?;
        rest = rest.get(num_end..)?.trim_start();
        let unit_end = rest
            .char_indices()
            .find(|&(_, ch)| !ch.is_ascii_alphabetic())
            .map_or(rest.len(), |(ix, _)| ix);
        if unit_end == 0 {
            return None;
        }
        let unit = rest.get(..unit_end)?;
        let secs = time_unit_seconds(unit, hours_per_day)?;
        total += val * secs;
        matched = true;
        rest = rest.get(unit_end..)?;
    }
    matched.then_some(total)
}

/// File layout of `codex/travel/modes.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModesFile {
    #[serde(default, rename = "mode", skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<TravelMode>,
}

impl ModesFile {
    pub fn from_toml(text: &str) -> std::result::Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| Error::serialize("travel modes", e))
    }
}

/// Merged catalog of built-in travel modes and project-defined custom modes.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeCatalog {
    all: Vec<TravelMode>,
    custom: Vec<TravelMode>,
}

impl Default for ModeCatalog {
    fn default() -> Self {
        Self::builtin()
    }
}

impl ModeCatalog {
    pub fn builtin() -> Self {
        Self { all: builtin_modes(), custom: Vec::new() }
    }

    pub fn with_custom(custom: Vec<TravelMode>) -> Self {
        let mut all = builtin_modes();
        for mode in &custom {
            if let Some(existing) = all.iter_mut().find(|m| m.id == mode.id) {
                *existing = mode.clone();
            } else {
                all.push(mode.clone());
            }
        }
        Self { all, custom }
    }

    pub fn all(&self) -> &[TravelMode] {
        &self.all
    }

    pub fn custom(&self) -> &[TravelMode] {
        &self.custom
    }

    pub fn get(&self, id: &Slug) -> Option<&TravelMode> {
        self.all.iter().find(|m| &m.id == id)
    }
}

/// Derive a [`TravelMode`] from a resolved `Vehicle` Codex entry (respecting
/// any time-spanned `changes` such as battle damage or engine upgrades).
pub fn vehicle_travel_mode(id: &Slug, display_name: &str, fields: &BTreeMap<String, Value>) -> Option<TravelMode> {
    let field = |key: &str| fields.get(key);
    let max_speed = field("max_speed").and_then(|v| Quantity::from_json(v).ok());
    let typical_speed = field("typical_speed").and_then(|v| Quantity::from_json(v).ok());
    let accel = field("accel").and_then(|v| Quantity::from_json(v).ok());
    let dimension = field("dimension").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let min_time_per_unit = field("min_time_per_unit")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if max_speed.is_none() && typical_speed.is_none() && accel.is_none() && min_time_per_unit.is_none() {
        return None;
    }
    let medium = field("medium")
        .and_then(Value::as_str)
        .map(TravelMedium::from_str_lossy)
        .unwrap_or(TravelMedium::Land);
    let model = match field("travel_model").and_then(Value::as_str) {
        Some("brachistochrone") => TravelModel::Brachistochrone,
        Some("non_euclidean") => TravelModel::NonEuclidean,
        _ if accel.is_some() => TravelModel::Brachistochrone,
        _ if dimension.is_some() && min_time_per_unit.is_some() => TravelModel::NonEuclidean,
        _ => TravelModel::ConstantSpeed,
    };
    let max_hours_per_day = field("max_hours_per_day").and_then(Value::as_f64);
    let fixed_overhead = field("fixed_overhead").and_then(Value::as_str).map(str::to_owned);
    Some(TravelMode {
        id: id.clone(),
        name: display_name.to_owned(),
        medium,
        model,
        max_speed,
        typical_speed,
        max_hours_per_day,
        fixed_overhead,
        accel,
        dimension,
        min_time_per_unit,
        valid: None,
        note: String::new(),
        from_vehicle: Some(id.clone()),
    })
}

#[expect(clippy::too_many_arguments, reason = "compact constructor for the static built-in travel mode table")]
fn mode_speed(
    id: &str,
    name: &str,
    medium: TravelMedium,
    max_val: f64,
    typ_val: f64,
    unit: &str,
    hours_per_day: Option<f64>,
    overhead: Option<&str>,
) -> TravelMode {
    TravelMode {
        id: Slug::new(id).expect("built-in travel mode slug is valid"),
        name: name.into(),
        medium,
        model: TravelModel::ConstantSpeed,
        max_speed: Some(Quantity::new(max_val, unit)),
        typical_speed: Some(Quantity::new(typ_val, unit)),
        max_hours_per_day: hours_per_day,
        fixed_overhead: overhead.map(ToOwned::to_owned),
        accel: None,
        dimension: None,
        min_time_per_unit: None,
        valid: None,
        note: String::new(),
        from_vehicle: None,
    }
}

/// Starter travel modes shipped with Longhand.
pub fn builtin_modes() -> Vec<TravelMode> {
    vec![
        mode_speed("walking", "Walking", TravelMedium::Land, 6.0, 4.5, "km/h", Some(10.0), None),
        mode_speed("forced-march", "Forced march / running", TravelMedium::Land, 9.0, 6.5, "km/h", Some(12.0), None),
        mode_speed("riding-horse", "Riding horse", TravelMedium::Land, 16.0, 9.0, "km/h", Some(10.0), None),
        mode_speed("carriage", "Carriage / wagon", TravelMedium::Land, 12.0, 7.0, "km/h", Some(10.0), None),
        mode_speed("sailing-ship", "Sailing ship", TravelMedium::Sea, 14.0, 7.0, "kn", None, Some("1h")),
        mode_speed("steam-train", "Steam train", TravelMedium::Land, 100.0, 65.0, "km/h", None, Some("30m")),
        mode_speed("car", "Car / highway", TravelMedium::Land, 130.0, 90.0, "km/h", Some(14.0), None),
        mode_speed("high-speed-rail", "High-speed rail", TravelMedium::Land, 320.0, 250.0, "km/h", None, Some("30m")),
        mode_speed("commercial-jet", "Commercial jet", TravelMedium::Air, 920.0, 820.0, "km/h", None, Some("2h")),
        TravelMode {
            id: Slug::new("sublight-1g").expect("slug"),
            name: "Sublight (1g flip-and-burn)".into(),
            medium: TravelMedium::Space,
            model: TravelModel::Brachistochrone,
            max_speed: Some(Quantity::new(0.2, "c")),
            typical_speed: None,
            max_hours_per_day: None,
            fixed_overhead: Some("1h".into()),
            accel: Some(Quantity::new(1.0, "g")),
            dimension: None,
            min_time_per_unit: None,
            valid: None,
            note: "Constant 1g acceleration to midpoint, then flip and decelerate.".into(),
            from_vehicle: None,
        },
    ]
}
