//! Structured world data: units and quantities (`codex/units.toml`),
//! coordinate frames, travel modes, pairwise raw/route distances
//! (`codex/travel/`), live geography/politics resolution, and travel-time
//! floor & continuity audits (`docs/design/file-formats/world-data.md`).

pub mod audit;
pub mod frames;
pub mod geography;
pub mod geometry;
pub mod modes;
pub mod routes;
pub mod routing;
pub mod solver;
pub mod units;

#[cfg(test)]
mod tests;

/// Project-defined units, currencies, and custom dimensions.
pub const UNITS_FILE: &str = "codex/units.toml";
/// Folder holding coordinate frames, travel modes, and route files.
pub const TRAVEL_DIR: &str = "codex/travel";
/// Optional coordinate frames file.
pub const FRAMES_FILE: &str = "codex/travel/frames.toml";
/// Optional custom travel modes file.
pub const MODES_FILE: &str = "codex/travel/modes.toml";
/// Folder holding one TOML file per raw distance or travel route.
pub const ROUTES_DIR: &str = "codex/travel/routes";

pub use audit::{TravelAudit, TravelAuditEntry, TravelVerdict, audit_travel, format_duration_secs};
pub use frames::{CoordinateFrame, Coordinates, FrameKind, FramesFile};
pub use geography::{LocationContext, PolityContext, location_context_at, polity_context_at};
pub use geometry::{GeometryWarning, GeometryWarningKind, check_geometry};
pub use modes::{ModeCatalog, ModesFile, TravelMedium, TravelMode, TravelModel, vehicle_travel_mode};
pub use routes::{Route, RouteKind};
pub use solver::{DistanceSource, TravelEstimate, TravelModeEstimate, estimate_travel};
pub use units::{DIM_ACCELERATION, DIM_LENGTH, DIM_MASS, DIM_SPEED, Quantity, UnitCatalog, UnitDef, UnitsFile};
