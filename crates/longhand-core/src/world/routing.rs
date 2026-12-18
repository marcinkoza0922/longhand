//! Shortest-path routing (Dijkstra) over active travel routes for one mode.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

use super::modes::{TravelMedium, TravelMode, TravelModel, parse_duration_secs};
use super::routes::{Route, RouteKind};
use super::units::{DIM_LENGTH, UnitCatalog};
use crate::Slug;

pub(super) struct RoutedResult {
    pub floor_secs: f64,
    pub typical_secs: Option<f64>,
    pub meters: Option<f64>,
    pub display_length: Option<String>,
    pub path: Vec<Slug>,
    pub route_ids: Vec<Slug>,
}

#[derive(Clone)]
struct EdgeCost {
    to: Slug,
    route_id: Slug,
    floor_secs: f64,
    typical_secs: Option<f64>,
    meters: Option<f64>,
    display_length: Option<String>,
}

#[derive(Clone)]
struct HeapState {
    cost: f64,
    node: Slug,
}

impl PartialEq for HeapState {
    fn eq(&self, other: &Self) -> bool {
        self.cost.to_bits() == other.cost.to_bits() && self.node == other.node
    }
}
impl Eq for HeapState {}
impl Ord for HeapState {
    fn cmp(&self, other: &Self) -> Ordering {
        other.cost.partial_cmp(&self.cost).unwrap_or(Ordering::Equal).then_with(|| self.node.cmp(&other.node))
    }
}
impl PartialOrd for HeapState {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub(super) fn dijkstra_route(
    active_routes: &[&Route],
    from: &Slug,
    to: &Slug,
    mode: &TravelMode,
    units: &UnitCatalog,
    hours_per_day: f64,
) -> Option<RoutedResult> {
    let mut adj: BTreeMap<Slug, Vec<EdgeCost>> = BTreeMap::new();
    for route in active_routes {
        if !route_allows_mode(route, mode) {
            continue;
        }
        if let Some(edge) =
            route_edge_cost(route, &route.to, route.terrain_factor.unwrap_or(1.0), mode, units, hours_per_day)
        {
            adj.entry(route.from.clone()).or_default().push(edge);
        }
        if route.bidirectional {
            let rev_factor = route.reverse_factor.or(route.terrain_factor).unwrap_or(1.0);
            if let Some(edge) = route_edge_cost(route, &route.from, rev_factor, mode, units, hours_per_day) {
                adj.entry(route.to.clone()).or_default().push(edge);
            }
        }
    }

    let mut dist: BTreeMap<Slug, f64> = BTreeMap::new();
    let mut prev: BTreeMap<Slug, (Slug, EdgeCost)> = BTreeMap::new();
    let mut heap = BinaryHeap::new();
    dist.insert(from.clone(), 0.0);
    heap.push(HeapState { cost: 0.0, node: from.clone() });

    while let Some(HeapState { cost, node }) = heap.pop() {
        if &node == to {
            break;
        }
        if cost > *dist.get(&node).unwrap_or(&f64::INFINITY) {
            continue;
        }
        let Some(edges) = adj.get(&node) else { continue };
        for edge in edges {
            let next = cost + edge.floor_secs;
            if next < *dist.get(&edge.to).unwrap_or(&f64::INFINITY) {
                dist.insert(edge.to.clone(), next);
                prev.insert(edge.to.clone(), (node.clone(), edge.clone()));
                heap.push(HeapState { cost: next, node: edge.to.clone() });
            }
        }
    }

    let total_floor = *dist.get(to)?;
    let mut path = vec![to.clone()];
    let mut route_ids = Vec::new();
    let mut total_meters = Some(0.0_f64);
    let mut total_typical = Some(0.0_f64);
    let mut single_display: Option<String> = None;
    let mut cur = to.clone();
    while let Some((p, edge)) = prev.get(&cur) {
        path.push(p.clone());
        route_ids.push(edge.route_id.clone());
        total_meters = total_meters.zip(edge.meters).map(|(a, b)| a + b);
        total_typical = total_typical.zip(edge.typical_secs).map(|(a, b)| a + b);
        if route_ids.len() == 1 {
            single_display.clone_from(&edge.display_length);
        } else {
            single_display = None;
        }
        cur = p.clone();
        if &cur == from {
            break;
        }
    }
    path.reverse();
    route_ids.reverse();
    Some(RoutedResult {
        floor_secs: total_floor,
        typical_secs: total_typical,
        meters: total_meters,
        display_length: single_display,
        path,
        route_ids,
    })
}

fn route_allows_mode(route: &Route, mode: &TravelMode) -> bool {
    if route.kind == RouteKind::Raw {
        return mode.medium.uses_raw_distance();
    }
    if route.blocked_modes.contains(&mode.id) {
        return false;
    }
    if !route.allowed_modes.is_empty() {
        return route.allowed_modes.contains(&mode.id);
    }
    let rm = route.effective_medium();
    rm == TravelMedium::Portal || rm == mode.medium
}

fn route_edge_cost(
    route: &Route,
    to: &Slug,
    factor: f64,
    mode: &TravelMode,
    units: &UnitCatalog,
    hours_per_day: f64,
) -> Option<EdgeCost> {
    if let Some(min_str) = &route.min_time
        && let Some(secs) = parse_duration_secs(min_str, hours_per_day)
    {
        let meters = route.length.as_ref().and_then(|q| units.to_meters(q).ok());
        let display_length = route.length.as_ref().map(|q| units.format(q));
        return Some(EdgeCost {
            to: to.clone(),
            route_id: route.id.clone(),
            floor_secs: secs,
            typical_secs: Some(secs),
            meters,
            display_length,
        });
    }
    let len = route.length.as_ref()?;
    if mode.model == TravelModel::NonEuclidean {
        let dim = mode.dimension.as_deref()?;
        let (_, base_units) = units.to_base(len, Some(dim), hours_per_day).ok()?;
        let floor = mode.estimate_custom_secs(base_units * factor.max(0.01), hours_per_day)?;
        return Some(EdgeCost {
            to: to.clone(),
            route_id: route.id.clone(),
            floor_secs: floor,
            typical_secs: Some(floor),
            meters: None,
            display_length: Some(units.format(len)),
        });
    }
    let (_, meters) = units.to_base(len, Some(DIM_LENGTH), hours_per_day).ok()?;
    let floor = mode.estimate_meters_secs(meters, factor, units, hours_per_day, true)?;
    let typical = mode.estimate_meters_secs(meters, factor, units, hours_per_day, false);
    Some(EdgeCost {
        to: to.clone(),
        route_id: route.id.clone(),
        floor_secs: floor,
        typical_secs: typical,
        meters: Some(meters),
        display_length: Some(units.format(len)),
    })
}
