//! Optional coordinate frames (`codex/travel/frames.toml`) and location
//! coordinates for deriving straight-line / geodesic `raw` distances
//! (`docs/design/file-formats/world-data.md`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::units::{Quantity, UnitCatalog};
use crate::{Error, Result, Slug};

/// Mean Earth radius in meters (default for `Spherical` frames).
pub const EARTH_RADIUS_METERS: f64 = 6_371_000.0;

/// Geometry of a coordinate frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameKind {
    /// 2D map `(x, y)` in `unit` (Euclidean distance).
    #[default]
    Planar2d,
    /// Planet / globe `(lat, lon)` in degrees with `radius` (great-circle haversine distance).
    Spherical,
    /// 3D space `(x, y, z)` in `unit` (Euclidean distance, e.g. `au`, `ly`, `pc`).
    Space3d,
}

impl FrameKind {
    pub const ALL: [Self; 3] = [Self::Planar2d, Self::Spherical, Self::Space3d];

    pub fn label(self) -> &'static str {
        match self {
            Self::Planar2d => "2D map (x, y)",
            Self::Spherical => "Globe (lat, lon)",
            Self::Space3d => "3D space (x, y, z)",
        }
    }
}

/// One coordinate frame defined in `codex/travel/frames.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoordinateFrame {
    pub id: Slug,
    pub name: String,
    #[serde(default)]
    pub kind: FrameKind,
    /// Length unit for `Planar2d` / `Space3d` axes (e.g. `"km"`, `"league"`, `"ly"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Radius for `Spherical` frames (defaults to Earth `6371 km` when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<Quantity>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl CoordinateFrame {
    pub fn radius_meters(&self, units: &UnitCatalog) -> f64 {
        self.radius
            .as_ref()
            .and_then(|q| units.to_meters(q).ok())
            .filter(|r| r.is_finite() && *r > 0.0)
            .unwrap_or(EARTH_RADIUS_METERS)
    }

    pub fn axis_unit(&self) -> &str {
        match self.kind {
            FrameKind::Planar2d => self.unit.as_deref().unwrap_or("km"),
            FrameKind::Space3d => self.unit.as_deref().unwrap_or("ly"),
            FrameKind::Spherical => "deg",
        }
    }
}

/// File layout of `codex/travel/frames.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FramesFile {
    #[serde(default, rename = "frame", skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<CoordinateFrame>,
}

impl FramesFile {
    pub fn from_toml(text: &str) -> std::result::Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| Error::serialize("coordinate frames", e))
    }
}

/// Optional coordinates stored on a Location entry (and time-spannable via `changes`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coordinates {
    /// Coordinate frame ID (from `codex/travel/frames.toml`), or `"earth"` for built-in Earth lat/lon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
}

impl Coordinates {
    pub fn from_json(value: &Value) -> Option<Self> {
        if let Some(s) = value.as_str() {
            return Self::parse_text(s).ok();
        }
        serde_json::from_value(value.clone()).ok()
    }

    /// Parse shorthand text such as `"42.5, -71.2"` (lat/lon or x/y),
    /// `"10, 20, -5 @ milky-way"`, or `"120, 45 @ calder-map"`.
    pub fn parse_text(input: &str) -> Result<Self> {
        let trimmed = input.trim();
        let (coords_str, frame) = match trimmed.split_once('@') {
            Some((left, right)) => {
                let id = Slug::new(right.trim())?;
                (left.trim(), Some(id))
            }
            None => (trimmed, None),
        };
        let nums: Vec<f64> = coords_str
            .split(',')
            .map(|p| {
                p.trim()
                    .parse::<f64>()
                    .map_err(|_| Error::Invalid(format!("Invalid coordinate number “{}”", p.trim())))
            })
            .collect::<Result<Vec<_>>>()?;
        if nums.iter().any(|n| !n.is_finite()) {
            return Err(Error::Invalid("Coordinates must be finite numbers".into()));
        }
        match nums.as_slice() {
            [a, b] => {
                if frame.as_ref().is_none_or(|f| f.as_str() == "earth") {
                    Ok(Self { frame, x: Some(*a), y: Some(*b), z: None, lat: Some(*a), lon: Some(*b) })
                } else {
                    Ok(Self { frame, x: Some(*a), y: Some(*b), z: None, lat: None, lon: None })
                }
            }
            [x, y, z] => Ok(Self { frame, x: Some(*x), y: Some(*y), z: Some(*z), lat: None, lon: None }),
            _ => Err(Error::Invalid("Enter 2 coordinates (x, y or lat, lon) or 3 (x, y, z)".into())),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        if let Some(frame) = &self.frame {
            map.insert("frame".into(), json!(frame.as_str()));
        }
        if let (Some(lat), Some(lon)) = (self.lat, self.lon)
            && self.z.is_none()
            && self.frame.as_ref().is_none_or(|f| f.as_str() == "earth")
        {
            map.insert("lat".into(), json!(lat));
            map.insert("lon".into(), json!(lon));
            return Value::Object(map);
        }
        if let Some(x) = self.x {
            map.insert("x".into(), json!(x));
        }
        if let Some(y) = self.y {
            map.insert("y".into(), json!(y));
        }
        if let Some(z) = self.z {
            map.insert("z".into(), json!(z));
        }
        if let Some(lat) = self.lat {
            map.insert("lat".into(), json!(lat));
        }
        if let Some(lon) = self.lon {
            map.insert("lon".into(), json!(lon));
        }
        Value::Object(map)
    }

    pub fn display(&self) -> String {
        let body = if let (Some(lat), Some(lon)) = (self.lat, self.lon) {
            format!("{lat}, {lon}")
        } else if let (Some(x), Some(y), Some(z)) = (self.x, self.y, self.z) {
            format!("{x}, {y}, {z}")
        } else if let (Some(x), Some(y)) = (self.x, self.y) {
            format!("{x}, {y}")
        } else {
            return String::new();
        };
        match &self.frame {
            Some(f) => format!("{body} @ {f}"),
            None => body,
        }
    }
}

/// Built-in Earth spherical frame (used when `frame` is omitted or `"earth"` and `lat`/`lon` are set).
pub fn builtin_earth_frame() -> CoordinateFrame {
    CoordinateFrame {
        id: Slug::new("earth").expect("earth slug is valid"),
        name: "Earth (lat, lon)".into(),
        kind: FrameKind::Spherical,
        unit: None,
        radius: Some(Quantity::new(6_371.0, "km")),
        note: "Built-in Earth WGS-84 mean spherical radius.".into(),
    }
}

/// Compute straight-line / geodesic `raw` distance in meters between two
/// [`Coordinates`] if they share a frame and have matching components.
pub fn coordinate_distance_meters(
    a: &Coordinates,
    b: &Coordinates,
    frames: &[CoordinateFrame],
    units: &UnitCatalog,
) -> Option<f64> {
    let frame_a = a.frame.as_ref().map(Slug::as_str).unwrap_or("earth");
    let frame_b = b.frame.as_ref().map(Slug::as_str).unwrap_or("earth");
    if frame_a != frame_b {
        return None;
    }
    let earth = builtin_earth_frame();
    let frame = frames.iter().find(|f| f.id.as_str() == frame_a).or_else(|| (frame_a == "earth").then_some(&earth))?;
    match frame.kind {
        FrameKind::Spherical => {
            let lat1 = a.lat.or(a.x)?.to_radians();
            let lon1 = a.lon.or(a.y)?.to_radians();
            let lat2 = b.lat.or(b.x)?.to_radians();
            let lon2 = b.lon.or(b.y)?.to_radians();
            let dlat = lat2 - lat1;
            let dlon = lon2 - lon1;
            let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
            let angle = 2.0 * h.clamp(0.0, 1.0).sqrt().asin();
            Some(frame.radius_meters(units) * angle)
        }
        FrameKind::Planar2d => {
            let dx = b.x? - a.x?;
            let dy = b.y? - a.y?;
            let dist = dx.hypot(dy);
            units.to_meters(&Quantity::new(dist, frame.axis_unit())).ok()
        }
        FrameKind::Space3d => {
            let dx = b.x? - a.x?;
            let dy = b.y? - a.y?;
            let dz = b.z.unwrap_or(0.0) - a.z.unwrap_or(0.0);
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            units.to_meters(&Quantity::new(dist, frame.axis_unit())).ok()
        }
    }
}
