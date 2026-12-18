//! Geometric sanity checks on recorded raw distances and routes (routes
//! shorter than straight-line raw distance, and triangle-inequality checks).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::routes::{Route, RouteKind};
use super::solver::raw_distance_between;
use super::units::UnitCatalog;
use crate::entity::StoryPoint;
use crate::story::structured::{ValidityStatus, validity_at_point};
use crate::{Project, Slug};

/// Kind of geometric inconsistency between recorded routes/raw distances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeometryWarningKind {
    RouteShorterThanRaw,
    TriangleInequality,
}

/// One geometry sanity warning produced by [`check_geometry`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeometryWarning {
    pub kind: GeometryWarningKind,
    pub routes: Vec<Slug>,
    pub locations: Vec<Slug>,
    pub message: String,
}

/// Run geometric sanity checks on active routes at `point`:
/// 1. Any non-portal route shorter than the active `raw` distance between its endpoints.
/// 2. Any triangle of active `raw` distances violating `d(A, C) <= d(A, B) + d(B, C)`.
pub fn check_geometry(project: &Project, point: Option<&StoryPoint>) -> Vec<GeometryWarning> {
    let timeline = project.timeline();
    let reading = project.reading_order();
    let units = project.units();
    let active: Vec<&Route> = project
        .routes()
        .values()
        .filter(|r| validity_at_point(project, &timeline, &reading, r.valid.as_ref(), point) == ValidityStatus::Active)
        .collect();

    let mut warnings = Vec::new();
    for route in &active {
        if matches!(route.kind, RouteKind::Raw | RouteKind::Portal) {
            continue;
        }
        let Some(len) = &route.length else { continue };
        let Ok(route_m) = units.to_meters(len) else { continue };
        let Some(raw_m) = raw_distance_between(project, &timeline, &reading, &active, &route.from, &route.to, point)
        else {
            continue;
        };
        if route_m + 1e-3 < raw_m {
            warnings.push(GeometryWarning {
                kind: GeometryWarningKind::RouteShorterThanRaw,
                routes: vec![route.id.clone()],
                locations: vec![route.from.clone(), route.to.clone()],
                message: format!(
                    "Route “{}” ({}) is shorter than straight-line raw distance ({})",
                    route.display_name(),
                    units.format(len),
                    UnitCatalog::format_meters(raw_m)
                ),
            });
        }
    }

    let mut raw_edges: BTreeMap<(Slug, Slug), (f64, Slug)> = BTreeMap::new();
    let mut nodes: Vec<Slug> = Vec::new();
    for route in &active {
        if route.kind != RouteKind::Raw {
            continue;
        }
        let Some(len) = &route.length else { continue };
        let Ok(m) = units.to_meters(len) else { continue };
        let pair = if route.from <= route.to {
            (route.from.clone(), route.to.clone())
        } else {
            (route.to.clone(), route.from.clone())
        };
        raw_edges.insert(pair, (m, route.id.clone()));
        for n in [&route.from, &route.to] {
            if !nodes.contains(n) {
                nodes.push(n.clone());
            }
        }
    }
    let get_raw = |a: &Slug, b: &Slug| -> Option<&(f64, Slug)> {
        let key = if a <= b { (a.clone(), b.clone()) } else { (b.clone(), a.clone()) };
        raw_edges.get(&key)
    };
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            for k in (j + 1)..nodes.len() {
                let (Some(a), Some(b), Some(c)) = (nodes.get(i), nodes.get(j), nodes.get(k)) else { continue };
                let (Some((ab, r_ab)), Some((bc, r_bc)), Some((ac, r_ac))) =
                    (get_raw(a, b), get_raw(b, c), get_raw(a, c))
                else {
                    continue;
                };
                let eps = 1e-3;
                let broken = (*ac > *ab + *bc + eps) || (*ab > *ac + *bc + eps) || (*bc > *ab + *ac + eps);
                if broken {
                    warnings.push(GeometryWarning {
                        kind: GeometryWarningKind::TriangleInequality,
                        routes: vec![r_ab.clone(), r_bc.clone(), r_ac.clone()],
                        locations: vec![a.clone(), b.clone(), c.clone()],
                        message: format!(
                            "Raw distances between {a}, {b}, and {c} ({}, {}, {}) violate the triangle inequality",
                            UnitCatalog::format_meters(*ab),
                            UnitCatalog::format_meters(*bc),
                            UnitCatalog::format_meters(*ac),
                        ),
                    });
                }
            }
        }
    }
    warnings
}
