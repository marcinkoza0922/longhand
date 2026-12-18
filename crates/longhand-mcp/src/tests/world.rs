//! MCP tests for custom units, polities, routes, travel-time floors, and
//! character travel continuity audits.

use serde_json::json;

use super::Harness;

#[test]
fn world_units_routes_estimate_and_audit_travel() {
    let mut h = Harness::new();

    // Create a second location and a polity
    let ash = h.ok("upsert_entity", json!({
        "type": "location",
        "name": "Ashwatch",
        "fields": { "kind": "mountain-fortress", "climate": "alpine" },
    }));
    assert!(ash.contains("ashwatch"), "{ash}");

    let calder = h.ok("upsert_entity", json!({
        "type": "polity",
        "name": "Kingdom of Calder",
        "fields": { "kind": "kingdom", "sovereignty": "sovereign" },
    }));
    assert!(calder.contains("kingdom-of-calder"), "{calder}");

    // Define custom fantasy unit: 1 league = 5 km
    let u = h.ok("upsert_unit", json!({
        "id": "league",
        "singular": "league",
        "plural": "leagues",
        "dimension": "length",
        "value": 5.0,
        "in_unit": "km",
    }));
    assert!(u.contains("league"), "{u}");

    // Add both raw distance (60 km) and winding King's Road (20 leagues = 100 km)
    h.ok("upsert_route", json!({
        "id": "raw-port-ash",
        "from": "port-calder",
        "to": "ashwatch",
        "kind": "raw",
        "length": "60 km",
    }));
    h.ok("upsert_route", json!({
        "id": "kings-road",
        "from": "port-calder",
        "to": "ashwatch",
        "kind": "road",
        "name": "King's Road",
        "length": "20 leagues",
    }));

    // Estimate travel: horse uses King's Road (100 km); jet uses raw distance (60 km)
    let est = h.ok("estimate_travel", json!({
        "from": "port-calder",
        "to": "ashwatch",
    }));
    assert!(est.contains("60 km") && est.contains("20 leagues") && est.contains("Riding horse"), "{est}");

    // Schedule two events for Mara 2 hours apart across the 100 km road -> audit flags Impossible
    h.ok("upsert_event", json!({
        "title": "Leaves Port Calder",
        "time": "1182-03-14T08:00",
        "location": "port-calder",
        "participants": ["mara-voss"],
    }));
    h.ok("upsert_event", json!({
        "title": "Arrives at Ashwatch",
        "time": "1182-03-14T10:00",
        "location": "ashwatch",
        "participants": ["mara-voss"],
    }));

    let audit = h.ok("audit_travel", json!({
        "character": "mara-voss",
        "mode": "riding-horse",
    }));
    assert!(audit.contains("Impossible") && audit.contains("Port Calder") && audit.contains("Ashwatch"), "{audit}");

    // World travel overview lists the custom unit and routes
    let overview = h.ok("get_world_travel", json!({}));
    assert!(overview.contains("league") && overview.contains("kings-road"), "{overview}");

    // read_entity for Port Calder surfaces its connected routes
    let port = h.ok("read_entity", json!({ "id": "port-calder" }));
    assert!(port.contains("Geography, politics & distances") && port.contains("kings-road"), "{port}");
}
