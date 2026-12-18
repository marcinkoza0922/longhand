//! Travel-time floor solver (Dijkstra over active routes, `raw` vs `route`
//! distance semantics, `located-in` hierarchy inheritance) and geometry
//! consistency checks.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use super::frames::coordinate_distance_meters;
use super::geography::{entity_coordinates_at, entity_display_name, resolve_entity_opt, walk_parent_chain};
use super::modes::{TravelMedium, TravelMode, TravelModel, vehicle_travel_mode};
use super::routes::{Route, RouteKind};
use super::routing::dijkstra_route;
use super::units::UnitCatalog;
use crate::entity::StoryPoint;
use crate::story::structured::{ValidityStatus, validity_at_point};
use crate::story::timeline::Timeline;
use crate::{Project, Slug};

/// Default road/trail circuity multiplier when estimating realistic land/sea
/// travel from a straight-line `raw` distance with no route recorded.
pub const DEFAULT_CIRCUITY_FACTOR: f64 = 1.25;

/// How a travel estimate obtained its distance between `from` and `to`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistanceSource {
    /// Direct explicit route between the two endpoints.
    DirectRoute,
    /// Multi-hop shortest path across intermediate locations.
    RoutedPath,
    /// Straight-line `raw` distance (explicit `kind = "raw"` or coordinates).
    RawDistance,
    /// Inherited from a parent `located-in` location.
    Inherited,
    /// Both endpoints resolve to the same location.
    SameLocation,
    /// No connecting distance or route exists for this mode.
    Unknown,
}

/// Travel-time estimate for one [`TravelMode`] (or `Vehicle`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TravelModeEstimate {
    pub mode_id: Slug,
    pub mode_name: String,
    pub from_vehicle: bool,
    pub medium: TravelMedium,
    pub source: DistanceSource,
    /// Effective path length in meters (for Euclidean distances).
    pub distance_meters: Option<f64>,
    /// Human-readable distance label (e.g. `"24 leagues (95 km)"`).
    pub distance_display: Option<String>,
    /// Strict minimum travel time in seconds (the floor).
    pub floor_secs: Option<f64>,
    /// Realistic / typical travel time in seconds (optional).
    pub typical_secs: Option<f64>,
    /// Sequence of location IDs along the path.
    pub path: Vec<Slug>,
    /// Route IDs traversed (empty for coordinate-derived raw distances).
    pub route_ids: Vec<Slug>,
    /// Explanatory note (e.g. inherited parent, missing straight-line for air, circuity).
    pub note: Option<String>,
}

/// Complete travel estimate between two locations at a [`StoryPoint`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TravelEstimate {
    pub from: Slug,
    pub from_name: String,
    pub to: Slug,
    pub to_name: String,
    /// Effective endpoints used (may be parent locations when inherited).
    pub resolved_from: Slug,
    pub resolved_to: Slug,
    pub raw_distance_meters: Option<f64>,
    pub raw_distance_display: Option<String>,
    pub estimates: Vec<TravelModeEstimate>,
}

/// Collect all travel modes active at `point`: built-in/custom modes plus any
/// `Vehicle` Codex entries with speed/travel fields.
pub fn available_modes_at(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    point: Option<&StoryPoint>,
) -> Vec<TravelMode> {
    let mut modes = Vec::new();
    for mode in project.travel_modes().all() {
        if validity_at_point(project, timeline, reading, mode.valid.as_ref(), point) == ValidityStatus::Active {
            modes.push(mode.clone());
        }
    }
    for (id, file) in project.entities() {
        let is_vehicle = project.entity_type_is_or_subtype_of(&file.meta().kind, &Slug::new("vehicle").expect("slug"))
            || file.meta().kind.as_str() == "vessel";
        if !is_vehicle {
            continue;
        }
        if let Some((name, fields)) = resolve_entity_opt(project, timeline, reading, id, point)
            && let Some(mode) = vehicle_travel_mode(id, &name, &fields)
        {
            modes.push(mode);
        }
    }
    modes
}

/// Estimate travel-time floors between `from` and `to` at `point` (`None` = latest).
/// If `mode_filter` is `Some`, computes only that mode (or Vehicle ID); otherwise
/// computes all active modes that can traverse the link.
pub fn estimate_travel(
    project: &Project,
    from: &Slug,
    to: &Slug,
    point: Option<&StoryPoint>,
    mode_filter: Option<&Slug>,
) -> TravelEstimate {
    let timeline = project.timeline();
    let reading = project.reading_order();
    estimate_travel_with(project, &timeline, &reading, from, to, point, mode_filter)
}

pub(crate) fn estimate_travel_with(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    from: &Slug,
    to: &Slug,
    point: Option<&StoryPoint>,
    mode_filter: Option<&Slug>,
) -> TravelEstimate {
    let from_name = entity_display_name(project, timeline, reading, from, point);
    let to_name = entity_display_name(project, timeline, reading, to, point);
    let hours_per_day = project.default_hours_per_day();
    let units = project.units();

    let active_routes: Vec<&Route> = project
        .routes()
        .values()
        .filter(|r| validity_at_point(project, timeline, reading, r.valid.as_ref(), point) == ValidityStatus::Active)
        .collect();

    // Resolve endpoints, walking up `located-in` if an endpoint has no direct
    // routes or coordinates of its own.
    let (resolved_from, inherited_from) = resolve_travel_endpoint(project, timeline, reading, &active_routes, from, point);
    let (resolved_to, inherited_to) = resolve_travel_endpoint(project, timeline, reading, &active_routes, to, point);
    let inherited = inherited_from || inherited_to;

    let raw_m = raw_distance_between(project, timeline, reading, &active_routes, &resolved_from, &resolved_to, point);
    let raw_display = raw_m.map(UnitCatalog::format_meters);

    let all_modes = available_modes_at(project, timeline, reading, point);
    let modes: Vec<&TravelMode> = match mode_filter {
        Some(id) => all_modes.iter().filter(|m| &m.id == id).collect(),
        None => all_modes.iter().collect(),
    };

    let mut estimates = Vec::new();
    for mode in modes {
        let est = estimate_for_mode(
            project,
            timeline,
            reading,
            &active_routes,
            &resolved_from,
            &resolved_to,
            inherited,
            raw_m,
            mode,
            units,
            hours_per_day,
            point,
        );
        if mode_filter.is_some() || est.floor_secs.is_some() || est.note.is_some() {
            estimates.push(est);
        }
    }
    estimates.sort_by(|a, b| match (a.floor_secs, b.floor_secs) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.mode_name.cmp(&b.mode_name),
    });

    TravelEstimate {
        from: from.clone(),
        from_name,
        to: to.clone(),
        to_name,
        resolved_from,
        resolved_to,
        raw_distance_meters: raw_m,
        raw_distance_display: raw_display,
        estimates,
    }
}

fn resolve_travel_endpoint(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    active_routes: &[&Route],
    loc: &Slug,
    point: Option<&StoryPoint>,
) -> (Slug, bool) {
    let has_own = active_routes.iter().any(|r| r.involves(loc))
        || entity_coordinates_at(project, timeline, reading, loc, point).is_some();
    if has_own {
        return (loc.clone(), false);
    }
    for (ancestor, _) in walk_parent_chain(project, timeline, reading, loc, point, true) {
        let anc_has = active_routes.iter().any(|r| r.involves(&ancestor))
            || entity_coordinates_at(project, timeline, reading, &ancestor, point).is_some();
        if anc_has {
            return (ancestor, true);
        }
    }
    (loc.clone(), false)
}

/// Active `raw` straight-line distance in meters between `a` and `b`, preferring
/// an explicit active `kind = "raw"` route and falling back to coordinates.
pub fn raw_distance_between(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    active_routes: &[&Route],
    a: &Slug,
    b: &Slug,
    point: Option<&StoryPoint>,
) -> Option<f64> {
    if a == b {
        return Some(0.0);
    }
    let units = project.units();
    let explicit = active_routes
        .iter()
        .filter(|r| r.kind == RouteKind::Raw)
        .filter(|r| (&r.from == a && &r.to == b) || (r.bidirectional && &r.from == b && &r.to == a))
        .filter_map(|r| r.length.as_ref().and_then(|q| units.to_meters(q).ok()))
        .min_by(|x, y| x.partial_cmp(y).unwrap_or(Ordering::Equal));
    if explicit.is_some() {
        return explicit;
    }
    let ca = entity_coordinates_at(project, timeline, reading, a, point)?;
    let cb = entity_coordinates_at(project, timeline, reading, b, point)?;
    coordinate_distance_meters(&ca, &cb, project.frames(), units)
}

#[expect(clippy::too_many_arguments, reason = "internal solver helper threading precomputed timeline and mode context")]
fn estimate_for_mode(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    active_routes: &[&Route],
    from: &Slug,
    to: &Slug,
    inherited: bool,
    raw_m: Option<f64>,
    mode: &TravelMode,
    units: &UnitCatalog,
    hours_per_day: f64,
    point: Option<&StoryPoint>,
) -> TravelModeEstimate {
    let base_note = inherited.then(|| {
        format!(
            "Inherited from parent locations ({} → {})",
            entity_display_name(project, timeline, reading, from, point),
            entity_display_name(project, timeline, reading, to, point)
        )
    });

    if from == to {
        return TravelModeEstimate {
            mode_id: mode.id.clone(),
            mode_name: mode.name.clone(),
            from_vehicle: mode.from_vehicle.is_some(),
            medium: mode.medium.clone(),
            source: DistanceSource::SameLocation,
            distance_meters: Some(0.0),
            distance_display: Some("0 m".into()),
            floor_secs: Some(0.0),
            typical_secs: Some(0.0),
            path: vec![from.clone()],
            route_ids: Vec::new(),
            note: base_note,
        };
    }

    // 1. Try shortest path across matching routes (including portals).
    if let Some(routed) = dijkstra_route(active_routes, from, to, mode, units, hours_per_day) {
        let source = if inherited {
            DistanceSource::Inherited
        } else if routed.route_ids.len() == 1 {
            DistanceSource::DirectRoute
        } else {
            DistanceSource::RoutedPath
        };
        let dist_display = routed.display_length.or_else(|| routed.meters.map(UnitCatalog::format_meters));
        return TravelModeEstimate {
            mode_id: mode.id.clone(),
            mode_name: mode.name.clone(),
            from_vehicle: mode.from_vehicle.is_some(),
            medium: mode.medium.clone(),
            source,
            distance_meters: routed.meters,
            distance_display: dist_display,
            floor_secs: Some(routed.floor_secs),
            typical_secs: routed.typical_secs,
            path: routed.path,
            route_ids: routed.route_ids,
            note: base_note,
        };
    }

    // 2. Fall back to straight-line `raw` distance if available (Euclidean modes only).
    if let Some(meters) = raw_m
        && mode.model != TravelModel::NonEuclidean
        && let Some(floor) = mode.estimate_meters_secs(meters, 1.0, units, hours_per_day, true)
    {
        let (typical, extra_note) = if mode.medium.uses_raw_distance() {
            (mode.estimate_meters_secs(meters, 1.0, units, hours_per_day, false), None)
        } else {
            let typ = mode.estimate_meters_secs(meters, DEFAULT_CIRCUITY_FACTOR, units, hours_per_day, false);
            (typ, Some("Estimated from straight-line raw distance; no route recorded".to_owned()))
        };
        let note = combine_notes(base_note, extra_note);
        return TravelModeEstimate {
            mode_id: mode.id.clone(),
            mode_name: mode.name.clone(),
            from_vehicle: mode.from_vehicle.is_some(),
            medium: mode.medium.clone(),
            source: if inherited { DistanceSource::Inherited } else { DistanceSource::RawDistance },
            distance_meters: Some(meters),
            distance_display: Some(UnitCatalog::format_meters(meters)),
            floor_secs: Some(floor),
            typical_secs: typical,
            path: vec![from.clone(), to.clone()],
            route_ids: Vec::new(),
            note,
        };
    }

    // 3. Air/Space with only a land/sea route recorded: refuse to treat road length as air floor.
    let note = if mode.medium.uses_raw_distance() {
        let has_non_raw = active_routes
            .iter()
            .any(|r| r.kind != RouteKind::Raw && ((&r.from == from && &r.to == to) || (&r.from == to && &r.to == from)));
        if has_non_raw {
            Some("Only route distance is recorded; straight-line raw distance not set (air/space travel may be shorter)".into())
        } else {
            None
        }
    } else {
        None
    };

    TravelModeEstimate {
        mode_id: mode.id.clone(),
        mode_name: mode.name.clone(),
        from_vehicle: mode.from_vehicle.is_some(),
        medium: mode.medium.clone(),
        source: DistanceSource::Unknown,
        distance_meters: None,
        distance_display: None,
        floor_secs: None,
        typical_secs: None,
        path: Vec::new(),
        route_ids: Vec::new(),
        note: combine_notes(base_note, note),
    }
}

fn combine_notes(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(x), Some(y)) => Some(format!("{x}; {y}")),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}
