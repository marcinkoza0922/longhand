//! MCP tool definitions for structured world data: units, coordinate frames,
//! travel modes, raw/route distances, travel-time floors, and continuity audits.

use serde_json::json;

use super::Tool;
use crate::world;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "get_world_travel",
        title: "Read units, travel modes and routes",
        description: "List custom measurement units and currencies (codex/units.toml), coordinate frames, travel \
            modes, pairwise raw distances and routes (codex/travel/routes/), plus any geometry consistency warnings \
            (routes shorter than raw distance or triangle-inequality violations).",
        read_only: true,
        properties: || {
            json!({
                "location": { "type": "string", "description": "Optional location entity ID to filter routes involving it." },
            })
        },
        required: &[],
        run: world::get_world_travel,
    },
    Tool {
        name: "estimate_travel",
        title: "Estimate travel-time floor between locations",
        description: "Compute the minimum plausible travel time (floor) and typical time between two locations at a \
            given story point. Uses straight-line raw distances for air/space and active shortest-path routes for \
            land/sea, inheriting distances from parent located-in locations when needed. Supports built-in modes, \
            custom modes, and Vehicle Codex entries.",
        read_only: true,
        properties: || {
            json!({
                "from": { "type": "string", "description": "Origin location entity ID." },
                "to": { "type": "string", "description": "Destination location entity ID." },
                "mode": { "type": "string", "description": "Optional travel mode ID or Vehicle entity ID; omit to see all matching modes." },
                "at_scene": { "type": "string", "description": "Optional scene ID for time-spanned routes, coordinates and modes." },
                "at_event": { "type": "string", "description": "Optional event ID for time-spanned resolution." },
                "at_date": { "type": "string", "description": "Optional calendar date for time-spanned resolution." },
                "calendar": { "type": "string", "description": "Calendar ID for at_date." },
            })
        },
        required: &["from", "to"],
        run: world::estimate_travel,
    },
    Tool {
        name: "audit_travel",
        title: "Audit character travel continuity",
        description: "Scan dated events (and dated scenes with a custom `location` field) in story order and compare \
            each character's elapsed window between consecutive locations against travel-time floors. Flags \
            `impossible` transitions (provably too fast even across fuzzy date spans) and `tight` transitions.",
        read_only: true,
        properties: || {
            json!({
                "character": { "type": "string", "description": "Optional character entity ID; omit to audit all characters." },
                "mode": { "type": "string", "description": "Optional travel mode ID or Vehicle entity ID; omit to test against the fastest active mode." },
                "only_flagged": { "type": "boolean", "description": "When true (default), return only impossible and tight transitions." },
            })
        },
        required: &[],
        run: world::audit_travel,
    },
    Tool {
        name: "upsert_route",
        title: "Create, update or propose deleting a raw distance or route",
        description: "Create, update or propose deleting one raw straight-line distance (`kind: \"raw\"`) or named/typed \
            travel route (`road`, `trail`, `rail`, `river`, `sea`, `air_corridor`, `hyperlane`, `portal`) stored in \
            codex/travel/routes/<id>.toml. Supports time-spanned `valid` windows.",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "Route slug; omit to create a new route." },
                "delete": { "type": "boolean", "description": "Queue deletion for writer review. The item stays in place until accepted." },
                "from": { "type": "string", "description": "Origin location entity ID." },
                "to": { "type": "string", "description": "Destination location entity ID." },
                "kind": { "type": "string", "description": "raw, road, trail, rail, river, sea, air_corridor, hyperlane, or portal." },
                "name": { "type": "string", "description": "Optional route name (for example, King's Road)." },
                "length": { "description": "Distance as string (\"95 km\", \"24 leagues\", \"4.2 ly\") or { value, unit }." },
                "medium": { "type": "string", "description": "Optional medium override (land, sea, air, space, portal, or custom)." },
                "bidirectional": { "type": "boolean", "description": "Default true; set false for one-way routes." },
                "terrain_factor": { "type": "number", "description": "Difficulty/time multiplier for from -> to (default 1.0)." },
                "reverse_factor": { "type": "number", "description": "Optional separate multiplier for to -> from (for example, upstream river)." },
                "min_time": { "type": "string", "description": "Optional direct minimum duration floor (for example, \"3d\" or \"5m\")." },
                "allowed_modes": { "type": "array", "items": { "type": "string" }, "description": "Restrict to these mode/vehicle IDs." },
                "blocked_modes": { "type": "array", "items": { "type": "string" }, "description": "Disallow these mode/vehicle IDs." },
                "valid": { "description": "Optional validity span { from?, until? } with \"start\", { scene }, { event }, or { at, calendar? }." },
                "note": { "type": "string", "description": "Optional note." },
            })
        },
        required: &[],
        run: world::upsert_route,
    },
    Tool {
        name: "upsert_unit",
        title: "Create, update or propose deleting a custom unit or currency",
        description: "Define a custom length, mass, currency, or non-Euclidean unit in codex/units.toml. Supports chainable conversions (such as 1 league = 3000 paces) and custom base dimensions (such as currencies or hyperspace jumps).",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "Unit ID (for example, league, pace, gold, jump)." },
                "delete": { "type": "boolean", "description": "Queue deletion for writer review. The item stays in place until accepted." },
                "singular": { "type": "string", "description": "Singular name." },
                "plural": { "type": "string", "description": "Plural name." },
                "symbol": { "type": "string", "description": "Optional short symbol (for example, lg, gp)." },
                "aliases": { "type": "array", "items": { "type": "string" } },
                "dimension": { "type": "string", "description": "Dimension key (length, mass, currency:<name>, or custom like hyperspace)." },
                "base": { "type": "boolean", "description": "True when this is the base unit of a custom dimension." },
                "value": { "type": "number", "description": "Conversion multiplier (`1 id = value * in_unit`)." },
                "in_unit": { "type": "string", "description": "Target unit in the same dimension." },
                "note": { "type": "string" },
            })
        },
        required: &["id"],
        run: world::upsert_unit,
    },
    Tool {
        name: "upsert_travel_mode",
        title: "Create, update or propose deleting a custom travel mode",
        description: "Define or override a travel mode in codex/travel/modes.toml. Supports constant_speed (max_speed floor, typical_speed, max_hours_per_day, fixed_overhead), brachistochrone constant-acceleration physics, and non_euclidean custom dimensions.",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "Mode slug." },
                "delete": { "type": "boolean", "description": "Queue deletion for writer review. The item stays in place until accepted." },
                "name": { "type": "string", "description": "Display name." },
                "medium": { "type": "string", "description": "land, sea, air, space, portal, or custom." },
                "model": { "type": "string", "description": "constant_speed (default), brachistochrone, or non_euclidean." },
                "max_speed": { "description": "Maximum/floor speed (e.g. \"16 km/h\", \"0.2 c\", or { value, unit })." },
                "typical_speed": { "description": "Optional sustained cruising speed." },
                "max_hours_per_day": { "type": "number", "description": "Optional active travel hours per day (for rest)." },
                "fixed_overhead": { "type": "string", "description": "Optional fixed embarkation/launch overhead (e.g. \"1h\")." },
                "accel": { "description": "Advanced: constant acceleration for brachistochrone (e.g. \"1 g\")." },
                "dimension": { "type": "string", "description": "Advanced: custom dimension for non_euclidean (e.g. \"hyperspace\")." },
                "min_time_per_unit": { "type": "string", "description": "Advanced: minimum time per unit for non_euclidean (e.g. \"4h\")." },
                "valid": { "description": "Optional validity span { from?, until? }." },
                "note": { "type": "string" },
            })
        },
        required: &["id"],
        run: world::upsert_travel_mode,
    },
    Tool {
        name: "upsert_coordinate_frame",
        title: "Create, update or propose deleting a coordinate frame",
        description: "Define a 2D map (planar_2d), spherical globe (spherical with optional planet radius), or 3D space (space_3d) coordinate frame in codex/travel/frames.toml for deriving raw straight-line distances between locations.",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "Frame slug." },
                "delete": { "type": "boolean", "description": "Queue deletion for writer review. The item stays in place until accepted." },
                "name": { "type": "string", "description": "Display name." },
                "kind": { "type": "string", "description": "planar_2d, spherical, or space_3d." },
                "unit": { "type": "string", "description": "Axis length unit for planar_2d / space_3d (e.g. km, league, ly)." },
                "radius": { "description": "Planet radius for spherical frames (defaults to Earth 6371 km)." },
                "note": { "type": "string" },
            })
        },
        required: &["id"],
        run: world::upsert_coordinate_frame,
    },
];
