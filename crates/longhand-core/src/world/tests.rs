//! Tests for units, currencies, coordinate frames, routes, travel-time floors,
//! brachistochrone physics, geography/politics resolution, and travel audits.

use serde_json::json;

use crate::entity::{ChangeAnchor, FieldChange, StoryPoint};
use crate::story::records::{Event, Fact, StoryRecord as _};
use crate::story::structured::{FactObject, FactSpan, FactStructure, SpanAnchor};
use crate::story::time::TimeSpec;
use crate::world::modes::{brachistochrone_secs, parse_duration_secs};
use crate::world::units::{DIM_LENGTH, LIGHT_YEAR_METERS, SPEED_OF_LIGHT_MPS, STANDARD_GRAVITY_MPS2};
use crate::world::{
    CoordinateFrame, Coordinates, DistanceSource, FrameKind, GeometryWarningKind, Quantity, Route, RouteKind,
    TravelMedium, TravelMode, TravelModel, TravelVerdict, UnitCatalog, UnitDef, audit_travel, check_geometry,
    estimate_travel, format_duration_secs, location_context_at, polity_context_at,
};
use crate::{Project, Slug};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn new_project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "World Test").unwrap();
    (dir, project)
}

#[test]
fn units_handle_meters_to_lightyears_and_custom_fantasy_units() {
    let catalog = UnitCatalog::with_custom(vec![
        UnitDef {
            id: "pace".into(),
            singular: "pace".into(),
            plural: "paces".into(),
            symbol: None,
            aliases: vec![],
            dimension: DIM_LENGTH.into(),
            base: false,
            value: Some(1.5),
            in_unit: Some("m".into()),
            note: String::new(),
        },
        UnitDef {
            id: "league".into(),
            singular: "league".into(),
            plural: "leagues".into(),
            symbol: Some("lg".into()),
            aliases: vec!["leagues".into()],
            dimension: DIM_LENGTH.into(),
            base: false,
            value: Some(3000.0),
            in_unit: Some("pace".into()),
            note: String::new(),
        },
        UnitDef {
            id: "copper".into(),
            singular: "copper".into(),
            plural: "coppers".into(),
            symbol: Some("cp".into()),
            aliases: vec![],
            dimension: "currency:calder".into(),
            base: true,
            value: None,
            in_unit: None,
            note: String::new(),
        },
        UnitDef {
            id: "gold".into(),
            singular: "gold crown".into(),
            plural: "gold crowns".into(),
            symbol: Some("gp".into()),
            aliases: vec![],
            dimension: "currency:calder".into(),
            base: false,
            value: Some(240.0),
            in_unit: Some("copper".into()),
            note: String::new(),
        },
    ]);
    assert!(catalog.problems().is_empty(), "{:?}", catalog.problems());

    // 1 league = 3000 paces = 4500 m = 4.5 km
    let m = catalog.to_meters(&Quantity::parse_text("2 leagues").unwrap()).unwrap();
    assert!((m - 9_000.0).abs() < 1e-6);

    // Lightyears work without overflow
    let ly = catalog.to_meters(&Quantity::new(4.2, "ly")).unwrap();
    assert!((ly - 4.2 * LIGHT_YEAR_METERS).abs() / ly < 1e-9);

    // Compound speed with custom fantasy length unit
    let mps = catalog.to_mps(&Quantity::new(10.0, "league/d"), 24.0).unwrap();
    assert!((mps - 45_000.0 / 86_400.0).abs() < 1e-6);

    // Currency conversion
    let cp = catalog.convert(&Quantity::new(2.0, "gp"), "cp", 24.0).unwrap();
    assert!((cp.value - 480.0).abs() < 1e-6);

    // Shared symbol "g": gram for mass, standard gravity for acceleration!
    let mass = catalog.to_base(&Quantity::new(500.0, "g"), Some("mass"), 24.0).unwrap();
    assert!((mass.1 - 0.5).abs() < 1e-9);
    let accel = catalog.to_mps2(&Quantity::new(1.0, "g")).unwrap();
    assert!((accel - STANDARD_GRAVITY_MPS2).abs() < 1e-6);
}

#[test]
fn units_detect_cycles() {
    let catalog = UnitCatalog::with_custom(vec![
        UnitDef {
            id: "a".into(),
            singular: "a".into(),
            plural: "as".into(),
            symbol: None,
            aliases: vec![],
            dimension: DIM_LENGTH.into(),
            base: false,
            value: Some(2.0),
            in_unit: Some("b".into()),
            note: String::new(),
        },
        UnitDef {
            id: "b".into(),
            singular: "b".into(),
            plural: "bs".into(),
            symbol: None,
            aliases: vec![],
            dimension: DIM_LENGTH.into(),
            base: false,
            value: Some(2.0),
            in_unit: Some("a".into()),
            note: String::new(),
        },
    ]);
    assert!(!catalog.problems().is_empty());
}

#[test]
fn raw_vs_route_distances_time_spans_and_hierarchy_inheritance() {
    let (_dir, mut p) = new_project();
    let calder = p.create_entity(&slug("polity"), "Kingdom of Calder").unwrap();
    let empire = p.create_entity(&slug("polity"), "Vaelish Empire").unwrap();
    let port = p.create_entity(&slug("location"), "Port Calder").unwrap();
    let tavern = p.create_entity(&slug("location"), "The Salt Tavern").unwrap();
    let ashwatch = p.create_entity(&slug("location"), "Ashwatch").unwrap();

    // Events for time-spanning changes
    let mut snow = Event::new(slug("first-snow"), "First Snow");
    snow.time = Some(TimeSpec::at("1182-11-01"));
    p.overwrite_record(snow).unwrap();

    let mut treaty = Event::new(slug("the-treaty"), "The Treaty");
    treaty.time = Some(TimeSpec::at("1182-12-01"));
    p.overwrite_record(treaty).unwrap();

    // Climate changes at First Snow
    let mut meta = p.entity(&port).unwrap().meta().clone();
    meta.set_field("kind", Some(json!("city")));
    meta.set_field("climate", Some(json!("temperate")));
    meta.set_field("sovereignty", Some(json!("part-of")));
    meta.changes.push(FieldChange {
        field: "climate".into(),
        from: ChangeAnchor::event(slug("first-snow")),
        until: None,
        value: json!("polar"),
        note: "Magical winter begins".into(),
    });
    p.save_entity(meta, "").unwrap();

    // Structured geography & politics facts
    let mut loc_fact = Fact::new(slug("tavern-in-port"), "Tavern is in Port Calder.");
    loc_fact.structure = Some(FactStructure::new(slug("located-in"), tavern.clone(), FactObject::Entity(port.clone())));
    p.overwrite_record(loc_fact).unwrap();

    let mut pol1 = Fact::new(slug("port-in-calder"), "Port Calder is part of Kingdom of Calder.");
    pol1.structure = Some(FactStructure::new(slug("part-of-polity"), port.clone(), FactObject::Entity(calder.clone())));
    pol1.valid = Some(FactSpan { from: Some(SpanAnchor::Start), until: Some(SpanAnchor::Event(slug("the-treaty"))) });
    p.overwrite_record(pol1).unwrap();

    let mut pol2 = Fact::new(slug("port-in-empire"), "Port Calder is part of Vaelish Empire.");
    pol2.structure = Some(FactStructure::new(slug("part-of-polity"), port.clone(), FactObject::Entity(empire.clone())));
    pol2.valid = Some(FactSpan { from: Some(SpanAnchor::Event(slug("the-treaty"))), until: None });
    p.overwrite_record(pol2).unwrap();

    // Check geography & politics resolution before and after the treaty
    let before = location_context_at(&p, &port, Some(&StoryPoint::Date { at: "1182-06-01".into(), calendar: None })).unwrap();
    assert_eq!(before.climate.as_deref(), Some("temperate"));
    assert_eq!(before.polity_chain.len(), 1);
    assert_eq!(before.polity_chain[0].0, calder);

    let after = location_context_at(&p, &port, Some(&StoryPoint::Date { at: "1182-12-15".into(), calendar: None })).unwrap();
    assert_eq!(after.climate.as_deref(), Some("polar"));
    assert_eq!(after.polity_chain[0].0, empire);

    let pol_ctx = polity_context_at(&p, &empire, Some(&StoryPoint::Date { at: "1182-12-15".into(), calendar: None })).unwrap();
    assert_eq!(pol_ctx.territories.len(), 1);
    assert_eq!(pol_ctx.territories[0].0, port);

    // Raw distance = 60 km, King's Road = 95 km, Ash Pass = 68 km (closed at First Snow, walking only)
    let raw = Route::new(slug("raw-port-ash"), port.clone(), ashwatch.clone(), RouteKind::Raw, Some(Quantity::new(60.0, "km")));
    p.save_route(raw).unwrap();

    let mut road = Route::new(slug("kings-road"), port.clone(), ashwatch.clone(), RouteKind::Road, Some(Quantity::new(95.0, "km")));
    road.name = "King's Road".into();
    p.save_route(road).unwrap();

    let mut pass = Route::new(slug("ash-pass"), port.clone(), ashwatch.clone(), RouteKind::Trail, Some(Quantity::new(68.0, "km")));
    pass.name = "Ash Pass".into();
    pass.allowed_modes = vec![slug("walking")];
    pass.valid = Some(FactSpan { from: Some(SpanAnchor::Start), until: Some(SpanAnchor::Event(slug("first-snow"))) });
    p.save_route(pass).unwrap();

    // Summer walking from Tavern -> Ashwatch inherits Port Calder and picks Ash Pass (68 km)
    let summer = StoryPoint::Date { at: "1182-06-01".into(), calendar: None };
    let est_summer = estimate_travel(&p, &tavern, &ashwatch, Some(&summer), Some(&slug("walking")));
    assert_eq!(est_summer.resolved_from, port);
    assert_eq!(est_summer.estimates[0].source, DistanceSource::Inherited);
    assert_eq!(est_summer.estimates[0].route_ids, vec![slug("ash-pass")]);

    // Winter walking drops Ash Pass and uses King's Road (95 km)
    let winter = StoryPoint::Date { at: "1182-12-15".into(), calendar: None };
    let est_winter = estimate_travel(&p, &port, &ashwatch, Some(&winter), Some(&slug("walking")));
    assert_eq!(est_winter.estimates[0].route_ids, vec![slug("kings-road")]);
    assert!(est_winter.estimates[0].floor_secs.unwrap() > est_summer.estimates[0].floor_secs.unwrap());

    // Air uses straight-line raw distance (60 km), not the 95 km winding road!
    let est_air = estimate_travel(&p, &port, &ashwatch, Some(&winter), Some(&slug("commercial-jet")));
    assert!((est_air.estimates[0].distance_meters.unwrap() - 60_000.0).abs() < 1.0);
}

#[test]
fn coordinates_geometry_checks_brachistochrone_and_audit_travel() {
    let (_dir, mut p) = new_project();
    let mara = p.create_entity(&slug("character"), "Mara").unwrap();
    let city_a = p.create_entity(&slug("location"), "City A").unwrap();
    let city_b = p.create_entity(&slug("location"), "City B").unwrap();

    // 2D map coordinate frame: (0, 0) to (300, 400) km => raw = 500 km
    p.upsert_frame(CoordinateFrame {
        id: slug("world-map"),
        name: "World Map".into(),
        kind: FrameKind::Planar2d,
        unit: Some("km".into()),
        radius: None,
        note: String::new(),
    })
    .unwrap();

    for (id, coord) in [(&city_a, "0, 0 @ world-map"), (&city_b, "300, 400 @ world-map")] {
        let mut meta = p.entity(id).unwrap().meta().clone();
        meta.set_field("coordinates", Some(json!(coord)));
        p.save_entity(meta, "").unwrap();
    }

    // Add an impossible shortcut road (400 km < 500 km raw) -> geometry check catches it
    let bad_road = Route::new(slug("bad-road"), city_a.clone(), city_b.clone(), RouteKind::Road, Some(Quantity::new(400.0, "km")));
    p.save_route(bad_road).unwrap();
    let warns = check_geometry(&p, None);
    assert!(warns.iter().any(|w| w.kind == GeometryWarningKind::RouteShorterThanRaw), "{warns:?}");
    p.delete_route(&slug("bad-road")).unwrap();

    // Mara appears in City A at 08:00 and City B at 12:00 on the same day (4 hours for 500 km on horse -> Impossible!)
    let mut e1 = Event::new(slug("morning"), "Morning in City A");
    e1.time = Some(TimeSpec::at("1182-03-14T08:00"));
    e1.location = Some(city_a.clone());
    e1.participants = vec![mara.clone()];
    p.overwrite_record(e1).unwrap();

    let mut e2 = Event::new(slug("noon"), "Noon in City B");
    e2.time = Some(TimeSpec::at("1182-03-14T12:00"));
    e2.location = Some(city_b.clone());
    e2.participants = vec![mara.clone()];
    p.overwrite_record(e2).unwrap();

    let audit = audit_travel(&p, Some(&mara), Some(&slug("riding-horse")), true);
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].verdict, TravelVerdict::Impossible);

    // Vehicle Codex entry acts as a travel mode directly
    let starship = p.create_entity(&slug("vehicle"), "Albatross").unwrap();
    let mut vmeta = p.entity(&starship).unwrap().meta().clone();
    vmeta.set_field("medium", Some(json!("space")));
    vmeta.set_field("accel", Some(json!({"value": 1.0, "unit": "g"})));
    vmeta.set_field("max_speed", Some(json!({"value": 0.1, "unit": "c"})));
    p.save_entity(vmeta, "").unwrap();

    let est_ship = estimate_travel(&p, &city_a, &city_b, None, Some(&starship));
    assert_eq!(est_ship.estimates.len(), 1);
    assert!(est_ship.estimates[0].from_vehicle);
    assert!(est_ship.estimates[0].floor_secs.unwrap() > 0.0);

    // Brachistochrone classical check: 1g over 1000 m -> 2 * sqrt(1000 / 9.80665) ~ 20.2s
    let t = brachistochrone_secs(1_000.0, STANDARD_GRAVITY_MPS2, None);
    assert!((t - 2.0 * (1_000.0 / STANDARD_GRAVITY_MPS2).sqrt()).abs() < 1e-6);

    // Relativistic check: 1g over 4 ly cannot exceed light travel time (> 4 yr)
    let t_ly = brachistochrone_secs(4.0 * LIGHT_YEAR_METERS, STANDARD_GRAVITY_MPS2, Some(0.99 * SPEED_OF_LIGHT_MPS));
    assert!(t_ly > 4.0 * 31_557_600.0);

    // Non-Euclidean custom dimension (hyperspace jumps)
    p.upsert_unit(UnitDef {
        id: "jump".into(),
        singular: "jump".into(),
        plural: "jumps".into(),
        symbol: None,
        aliases: vec![],
        dimension: "hyperspace".into(),
        base: true,
        value: None,
        in_unit: None,
        note: String::new(),
    })
    .unwrap();
    p.upsert_travel_mode(TravelMode {
        id: slug("hyperdrive"),
        name: "Hyperdrive".into(),
        medium: TravelMedium::Space,
        model: TravelModel::NonEuclidean,
        max_speed: None,
        typical_speed: None,
        max_hours_per_day: None,
        fixed_overhead: Some("1h".into()),
        accel: None,
        dimension: Some("hyperspace".into()),
        min_time_per_unit: Some("4h".into()),
        valid: None,
        note: String::new(),
        from_vehicle: None,
    })
    .unwrap();
    let lane = Route::new(slug("hyper-ab"), city_a.clone(), city_b.clone(), RouteKind::Hyperlane, Some(Quantity::new(3.0, "jump")));
    p.save_route(lane).unwrap();
    let est_h = estimate_travel(&p, &city_a, &city_b, None, Some(&slug("hyperdrive")));
    // 1h overhead + 3 * 4h = 13h
    assert!((est_h.estimates[0].floor_secs.unwrap() - 13.0 * 3_600.0).abs() < 1e-6);
    assert_eq!(parse_duration_secs("1d 6h", 24.0), Some(30.0 * 3_600.0));
    assert_eq!(format_duration_secs(30.0 * 3_600.0, 24.0), "1d 6h");
    assert_eq!(Coordinates::parse_text("12, 34 @ world-map").unwrap().display(), "12, 34 @ world-map");
}
