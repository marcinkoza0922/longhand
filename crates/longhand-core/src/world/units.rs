//! Measurement units, currencies, custom dimensions (`codex/units.toml`), and
//! unit-bearing [`Quantity`] values (`docs/design/file-formats/world-data.md`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Error, Result};

mod builtin;
pub use builtin::builtin_units;

/// Built-in dimension keys.
pub const DIM_LENGTH: &str = "length";
pub const DIM_MASS: &str = "mass";
pub const DIM_SPEED: &str = "speed";
pub const DIM_ACCELERATION: &str = "acceleration";

/// Speed of light in m/s (exact SI definition).
pub const SPEED_OF_LIGHT_MPS: f64 = 299_792_458.0;
/// Standard gravity in m/s^2.
pub const STANDARD_GRAVITY_MPS2: f64 = 9.806_65;
/// Julian year in seconds (365.25 * 86400, IAU light-year standard).
pub const JULIAN_YEAR_SECS: f64 = 31_557_600.0;
/// Astronomical unit in meters (exact IAU 2012).
pub const AU_METERS: f64 = 149_597_870_700.0;
/// Light-year in meters (exact IAU).
pub const LIGHT_YEAR_METERS: f64 = SPEED_OF_LIGHT_MPS * JULIAN_YEAR_SECS;
/// Parsec in meters (`648_000 / pi` AU).
pub const PARSEC_METERS: f64 = AU_METERS * 648_000.0 / std::f64::consts::PI;

/// A numeric measurement paired with its unit ID/symbol as entered by the writer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub unit: String,
}

impl Quantity {
    pub fn new(value: f64, unit: impl Into<String>) -> Self {
        Self { value, unit: unit.into() }
    }

    /// Parse `"24 leagues"`, `"4.2ly"`, `"12 km/h"`, or `"100"`.
    pub fn parse_text(input: &str) -> Result<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(Error::Invalid("Enter a number and unit (for example “12 km” or “3 leagues”)".into()));
        }
        let split_at = trimmed
            .char_indices()
            .find(|&(ix, ch)| {
                if ix == 0 && matches!(ch, '+' | '-') {
                    return false;
                }
                if ch.is_ascii_digit() || ch == '.' {
                    return false;
                }
                if matches!(ch, 'e' | 'E') {
                    // Scientific notation only if followed by optional sign + digit.
                    let rest = trimmed.get(ix + 1..).unwrap_or_default();
                    let digits = rest.strip_prefix(['+', '-']).unwrap_or(rest);
                    return !digits.starts_with(|c: char| c.is_ascii_digit());
                }
                true
            })
            .map(|(ix, _)| ix);
        let Some(ix) = split_at else {
            return Err(Error::Invalid("Include a unit after the number (for example “12 km”)".into()));
        };
        let num_part = trimmed.get(..ix).unwrap_or_default().trim();
        let unit_part = trimmed.get(ix..).unwrap_or_default().trim();
        if num_part.is_empty() || unit_part.is_empty() {
            return Err(Error::Invalid("Enter a number followed by a unit (for example “12 km”)".into()));
        }
        let value: f64 = num_part
            .parse()
            .map_err(|_| Error::Invalid(format!("“{num_part}” is not a finite number")))?;
        if !value.is_finite() {
            return Err(Error::Invalid("Quantity value must be finite".into()));
        }
        Ok(Self { value, unit: unit_part.to_owned() })
    }

    pub fn from_json(value: &Value) -> Result<Self> {
        if let Some(s) = value.as_str() {
            return Self::parse_text(s);
        }
        let obj = value
            .as_object()
            .ok_or_else(|| Error::Invalid("Quantity must be `{ value, unit }` or text like `12 km`".into()))?;
        let num = obj
            .get("value")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .ok_or_else(|| Error::Invalid("Quantity needs a finite numeric `value`".into()))?;
        let unit = obj
            .get("unit")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| Error::Invalid("Quantity needs a non-empty `unit`".into()))?;
        Ok(Self { value: num, unit: unit.to_owned() })
    }

    pub fn to_json(&self) -> Value {
        json!({ "value": self.value, "unit": self.unit })
    }

    pub fn format_plain(&self) -> String {
        format!("{} {}", format_number(self.value), self.unit)
    }
}

/// Format a finite float cleanly without trailing `.0`.
pub fn format_number(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if v.fract().abs() < 1e-9 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// Definition of one built-in or project-defined unit in `codex/units.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitDef {
    pub id: String,
    pub singular: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plural: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Dimension key, e.g. `"length"`, `"mass"`, `"currency:calder"`, `"hyperspace"`.
    pub dimension: String,
    /// `true` when this unit is the canonical base of a custom dimension.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub base: bool,
    /// Conversion multiplier: `1 <id> = value * <in_unit>` (omitted when `base = true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// Unit this one converts to (omitted when `base = true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_unit: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl UnitDef {
    pub fn display_unit(&self, amount: f64) -> &str {
        if let Some(sym) = self.symbol.as_deref().filter(|s| !s.is_empty()) {
            return sym;
        }
        if (amount - 1.0).abs() < 1e-9 {
            &self.singular
        } else if !self.plural.is_empty() {
            &self.plural
        } else {
            &self.singular
        }
    }
}

/// File layout of `codex/units.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UnitsFile {
    #[serde(default, rename = "unit", skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<UnitDef>,
}

impl UnitsFile {
    pub fn from_toml(text: &str) -> std::result::Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| Error::serialize("units", e))
    }
}

/// Resolved factor for a unit in its dimension's canonical base unit.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedUnit {
    pub def: UnitDef,
    /// Value of 1 of this unit in its dimension's base unit.
    pub to_base: f64,
}

/// Merged catalog of built-in units and project-defined units (`codex/units.toml`).
#[derive(Debug, Clone, PartialEq)]
pub struct UnitCatalog {
    custom: Vec<UnitDef>,
    units: BTreeMap<String, ResolvedUnit>,
    lookup: BTreeMap<String, Vec<String>>,
    problems: Vec<String>,
}

impl Default for UnitCatalog {
    fn default() -> Self {
        Self::builtin()
    }
}

impl UnitCatalog {
    pub fn builtin() -> Self {
        Self::with_custom(Vec::new())
    }

    pub fn with_custom(custom: Vec<UnitDef>) -> Self {
        let mut raw: BTreeMap<String, UnitDef> = BTreeMap::new();
        for def in builtin_units() {
            raw.insert(def.id.to_lowercase(), def);
        }
        for def in &custom {
            let key = def.id.trim().to_lowercase();
            if !key.is_empty() {
                raw.insert(key, def.clone());
            }
        }
        let mut problems = Vec::new();
        let mut resolved = BTreeMap::new();
        for key in raw.keys() {
            let mut visiting = BTreeSet::new();
            match resolve_factor(key, &raw, &mut resolved, &mut visiting) {
                Ok(_) => {}
                Err(msg) => problems.push(msg),
            }
        }
        let mut lookup: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (key, res) in &resolved {
            register_alias(&mut lookup, key, key);
            register_alias(&mut lookup, &res.def.singular, key);
            register_alias(&mut lookup, &res.def.plural, key);
            if let Some(sym) = &res.def.symbol {
                register_alias(&mut lookup, sym, key);
            }
            for alias in &res.def.aliases {
                register_alias(&mut lookup, alias, key);
            }
        }
        Self { custom, units: resolved, lookup, problems }
    }

    pub fn custom(&self) -> &[UnitDef] {
        &self.custom
    }

    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    pub fn all(&self) -> impl Iterator<Item = &ResolvedUnit> {
        self.units.values()
    }

    pub fn in_dimension(&self, dimension: &str) -> Vec<&ResolvedUnit> {
        self.units.values().filter(|u| u.def.dimension == dimension).collect()
    }

    pub fn dimensions(&self) -> Vec<String> {
        let mut dims: BTreeSet<String> = BTreeSet::new();
        dims.insert(DIM_LENGTH.into());
        dims.insert(DIM_MASS.into());
        dims.insert(DIM_SPEED.into());
        dims.insert(DIM_ACCELERATION.into());
        for u in self.units.values() {
            dims.insert(u.def.dimension.clone());
        }
        dims.into_iter().collect()
    }

    /// Look up a simple unit by ID, symbol, singular, plural, or alias.
    pub fn resolve(&self, token: &str) -> Option<&ResolvedUnit> {
        self.resolve_in(token, None)
    }

    /// Look up a simple unit, preferring `expected_dim` when a symbol is shared
    /// across dimensions (e.g. `"g"` for gram vs. standard gravity).
    pub fn resolve_in(&self, token: &str, expected_dim: Option<&str>) -> Option<&ResolvedUnit> {
        let trimmed = token.trim();
        let candidates = self.lookup.get(trimmed).or_else(|| self.lookup.get(&trimmed.to_lowercase()))?;
        if let Some(dim) = expected_dim
            && let Some(hit) = candidates
                .iter()
                .filter_map(|k| self.units.get(k))
                .find(|u| dimension_matches(&u.def.dimension, dim))
        {
            return Some(hit);
        }
        candidates.first().and_then(|k| self.units.get(k))
    }

    /// Resolve a unit string (simple or compound speed like `"km/h"` or `"league/d"`)
    /// into `(dimension, factor_to_base)`.
    pub fn resolve_dimension_factor(
        &self,
        unit: &str,
        expected_dim: Option<&str>,
        hours_per_day: f64,
    ) -> Option<(String, f64)> {
        if let Some(u) = self.resolve_in(unit, expected_dim) {
            return Some((u.def.dimension.clone(), u.to_base));
        }
        // Compound speed: `<length>/<time>` (e.g. `km/h`, `league/d`, `ly/yr`).
        let (num, den) = unit.split_once('/')?;
        let len = self.resolve_in(num.trim(), Some(DIM_LENGTH))?;
        if len.def.dimension != DIM_LENGTH {
            return None;
        }
        let secs = time_unit_seconds(den.trim(), hours_per_day)?;
        Some((DIM_SPEED.to_owned(), len.to_base / secs))
    }

    /// Convert `qty` to its dimension's canonical base value, optionally checking
    /// an expected dimension (or prefix, e.g. `"currency"` matches `"currency:calder"`).
    pub fn to_base(&self, qty: &Quantity, expected_dim: Option<&str>, hours_per_day: f64) -> Result<(String, f64)> {
        if !qty.value.is_finite() {
            return Err(Error::Invalid("Quantity value must be finite".into()));
        }
        let (dim, factor) = self
            .resolve_dimension_factor(&qty.unit, expected_dim, hours_per_day)
            .ok_or_else(|| Error::Invalid(format!("Unknown unit “{}”", qty.unit)))?;
        if let Some(exp) = expected_dim
            && !dimension_matches(&dim, exp)
        {
            return Err(Error::Invalid(format!(
                "Unit “{}” is a {dim} unit, expected {exp}",
                qty.unit
            )));
        }
        Ok((dim, qty.value * factor))
    }

    /// Convert `qty` to meters if it is a length unit.
    pub fn to_meters(&self, qty: &Quantity) -> Result<f64> {
        self.to_base(qty, Some(DIM_LENGTH), 24.0).map(|(_, v)| v)
    }

    /// Convert `qty` to m/s if it is a speed unit.
    pub fn to_mps(&self, qty: &Quantity, hours_per_day: f64) -> Result<f64> {
        self.to_base(qty, Some(DIM_SPEED), hours_per_day).map(|(_, v)| v)
    }

    /// Convert `qty` to m/s^2 if it is an acceleration unit.
    pub fn to_mps2(&self, qty: &Quantity) -> Result<f64> {
        self.to_base(qty, Some(DIM_ACCELERATION), 24.0).map(|(_, v)| v)
    }

    /// Convert `qty` into `target_unit` if they share a dimension.
    pub fn convert(&self, qty: &Quantity, target_unit: &str, hours_per_day: f64) -> Result<Quantity> {
        let (src_dim, base_val) = self.to_base(qty, None, hours_per_day)?;
        let (dst_dim, dst_factor) = self
            .resolve_dimension_factor(target_unit, Some(&src_dim), hours_per_day)
            .ok_or_else(|| Error::Invalid(format!("Unknown unit “{target_unit}”")))?;
        if src_dim != dst_dim {
            return Err(Error::Invalid(format!(
                "Cannot convert from {src_dim} ({}) to {dst_dim} ({target_unit})",
                qty.unit
            )));
        }
        Ok(Quantity::new(base_val / dst_factor, target_unit))
    }

    /// Format a quantity cleanly using the resolved unit's symbol or plural form.
    pub fn format(&self, qty: &Quantity) -> String {
        match self.resolve(&qty.unit) {
            Some(u) => format!("{} {}", format_number(qty.value), u.def.display_unit(qty.value)),
            None => qty.format_plain(),
        }
    }

    /// Format a canonical meter distance in a human-friendly built-in unit.
    pub fn format_meters(meters: f64) -> String {
        let abs = meters.abs();
        if abs >= LIGHT_YEAR_METERS * 1_000.0 {
            format!("{} kly", format_number(meters / (LIGHT_YEAR_METERS * 1_000.0)))
        } else if abs >= LIGHT_YEAR_METERS * 0.1 {
            format!("{} ly", format_number(meters / LIGHT_YEAR_METERS))
        } else if abs >= AU_METERS * 0.1 {
            format!("{} au", format_number(meters / AU_METERS))
        } else if abs >= 1_000.0 {
            format!("{} km", format_number(meters / 1_000.0))
        } else {
            format!("{} m", format_number(meters))
        }
    }
}

/// Check if an actual dimension matches a field's dimension filter.
/// `"currency"` matches both `"currency"` and `"currency:calder"`.
pub fn dimension_matches(actual: &str, expected: &str) -> bool {
    actual == expected || actual.strip_prefix(expected).is_some_and(|rest| rest.starts_with(':'))
}

/// Time unit denominator in seconds (`s`, `m`/`min`, `h`/`hr`, `d`/`day`, `w`/`wk`, `y`/`yr`).
pub fn time_unit_seconds(token: &str, hours_per_day: f64) -> Option<f64> {
    let day = hours_per_day.max(1.0) * 3_600.0;
    match token.to_lowercase().as_str() {
        "s" | "sec" | "second" | "seconds" => Some(1.0),
        "m" | "min" | "minute" | "minutes" => Some(60.0),
        "h" | "hr" | "hour" | "hours" => Some(3_600.0),
        "d" | "day" | "days" => Some(day),
        "w" | "wk" | "week" | "weeks" => Some(day * 7.0),
        "y" | "yr" | "year" | "years" => Some(JULIAN_YEAR_SECS),
        _ => None,
    }
}

fn register_alias(lookup: &mut BTreeMap<String, Vec<String>>, alias: &str, target: &str) {
    let trimmed = alias.trim();
    if trimmed.is_empty() {
        return;
    }
    for key in [trimmed.to_owned(), trimmed.to_lowercase()] {
        let list = lookup.entry(key).or_default();
        if !list.iter().any(|existing| existing == target) {
            list.push(target.to_owned());
        }
    }
}

fn resolve_factor(
    key: &str,
    raw: &BTreeMap<String, UnitDef>,
    resolved: &mut BTreeMap<String, ResolvedUnit>,
    visiting: &mut BTreeSet<String>,
) -> std::result::Result<f64, String> {
    if let Some(done) = resolved.get(key) {
        return Ok(done.to_base);
    }
    let def = raw.get(key).ok_or_else(|| format!("unit “{key}” is not defined"))?;
    if !visiting.insert(key.to_owned()) {
        return Err(format!("unit “{}” has a circular conversion", def.id));
    }
    let to_base = if def.base {
        1.0
    } else {
        let Some(mult) = def.value.filter(|v| v.is_finite() && *v > 0.0) else {
            visiting.remove(key);
            return Err(format!("unit “{}” needs a positive `value` (or `base = true`)", def.id));
        };
        let Some(target) = def.in_unit.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            visiting.remove(key);
            return Err(format!("unit “{}” needs `in_unit` (or `base = true`)", def.id));
        };
        let target_key = target.to_lowercase();
        let target_factor = resolve_factor(&target_key, raw, resolved, visiting)?;
        if let Some(target_res) = resolved.get(&target_key)
            && target_res.def.dimension != def.dimension
        {
            visiting.remove(key);
            return Err(format!(
                "unit “{}” ({}) cannot convert to “{}” ({})",
                def.id, def.dimension, target_res.def.id, target_res.def.dimension
            ));
        }
        mult * target_factor
    };
    visiting.remove(key);
    resolved.insert(key.to_owned(), ResolvedUnit { def: def.clone(), to_base });
    Ok(to_base)
}
