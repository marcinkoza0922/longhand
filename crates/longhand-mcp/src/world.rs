//! MCP handlers for structured world data: units, coordinate frames, travel
//! modes, pairwise raw/route distances, `estimate_travel`, and `audit_travel`.

use std::fmt::Write as _;
use std::path::PathBuf;

use longhand_core::Slug;
use longhand_core::story::structured::{FactSpan, SpanAnchor};
use longhand_core::world::{
    CoordinateFrame, FRAMES_FILE, FrameKind, MODES_FILE, Quantity, Route, RouteKind, TravelMedium, TravelMode,
    TravelModel, UNITS_FILE, UnitDef, audit_travel as core_audit_travel, check_geometry,
    estimate_travel as core_estimate_travel, format_duration_secs,
};
use serde_json::Value;

use crate::read::codex::story_point_arg;
use crate::server::Server;
use crate::tools::{Args, ToolResult};

pub fn get_world_travel(server: &mut Server, args: &Args) -> ToolResult {
    let location = args.slug("location")?;
    let project = &server.project;
    let units = project.units();
    let hours = project.default_hours_per_day();
    let mut out = String::from("# World units, coordinates and travel\n");

    // 1. Units
    out.push_str("\n## Custom units (`codex/units.toml`)\n");
    if units.custom().is_empty() {
        out.push_str("None (built-in metric, imperial, nautical, astronomical, mass, speed and acceleration units are active).\n");
    } else {
        for u in units.custom() {
            let def_str = if u.base {
                format!("base unit of `{}`", u.dimension)
            } else {
                format!(
                    "= {} {} (`{}`)",
                    u.value.unwrap_or(1.0),
                    u.in_unit.as_deref().unwrap_or("?"),
                    u.dimension
                )
            };
            writeln!(out, "- `{}` ({} / {}): {def_str}", u.id, u.singular, u.plural).ok();
        }
    }

    // 2. Coordinate frames
    out.push_str("\n## Coordinate frames (`codex/travel/frames.toml`)\n");
    out.push_str("- `earth` (built-in): Globe (lat, lon), radius 6371 km\n");
    for f in project.frames() {
        writeln!(out, "- `{}` ({}): {} (axis unit: {})", f.id, f.name, f.kind.label(), f.axis_unit()).ok();
    }

    // 3. Travel modes
    out.push_str("\n## Travel modes (`codex/travel/modes.toml` + built-ins)\n");
    for m in project.travel_modes().all() {
        let spec = match m.model {
            TravelModel::ConstantSpeed => {
                let max = m.max_speed.as_ref().map_or_else(|| "?".into(), |q| units.format(q));
                let typ = m.typical_speed.as_ref().map(|q| format!(", typical {}", units.format(q))).unwrap_or_default();
                let hrs = m.max_hours_per_day.map(|h| format!(", {h}h/day")).unwrap_or_default();
                format!("max {max}{typ}{hrs}")
            }
            TravelModel::Brachistochrone => {
                let acc = m.accel.as_ref().map_or_else(|| "?".into(), |q| units.format(q));
                let cap = m.max_speed.as_ref().map(|q| format!(", cap {}", units.format(q))).unwrap_or_default();
                format!("brachistochrone {acc}{cap}")
            }
            TravelModel::NonEuclidean => format!(
                "non-Euclidean `{}` at {}/unit",
                m.dimension.as_deref().unwrap_or("?"),
                m.min_time_per_unit.as_deref().unwrap_or("?")
            ),
        };
        writeln!(out, "- `{}` ({}, {}): {spec}", m.id, m.name, m.medium.key()).ok();
    }

    // 4. Routes
    out.push_str("\n## Distances & routes (`codex/travel/routes/`)\n");
    let mut count = 0;
    for route in project.routes().values() {
        if let Some(loc) = &location
            && !route.involves(loc)
        {
            continue;
        }
        count += 1;
        let arrow = if route.bidirectional { "↔" } else { "→" };
        let len = route.length.as_ref().map(|q| units.format(q)).unwrap_or_else(|| "—".into());
        let min_t = route.min_time.as_deref().map(|t| format!(", min_time {t}")).unwrap_or_default();
        let span = longhand_core::story::structured::format_span_label(project, route.valid.as_ref())
            .map(|s| format!(" [{s}]"))
            .unwrap_or_default();
        writeln!(
            out,
            "- `{}` ({}, {}): `{}` {arrow} `{}` = {len}{min_t}{span}",
            route.id,
            route.display_name(),
            route.kind.key(),
            route.from,
            route.to
        )
        .ok();
    }
    if count == 0 {
        out.push_str("None recorded yet. Add them with `upsert_route`.\n");
    }

    // 5. Geometry warnings
    let warnings = check_geometry(project, None);
    if !warnings.is_empty() {
        out.push_str("\n## Geometry warnings\n");
        for w in warnings {
            writeln!(out, "- {}", w.message).ok();
        }
    }
    let _ = hours;
    Ok(out)
}

pub fn estimate_travel(server: &mut Server, args: &Args) -> ToolResult {
    let from = args.required_slug("from")?;
    let to = args.required_slug("to")?;
    let mode = args.slug("mode")?;
    let point = story_point_arg(&server.project, args)?;
    let project = &server.project;
    if project.entity(&from).is_none() {
        return Err(format!("no location entity `{from}`"));
    }
    if project.entity(&to).is_none() {
        return Err(format!("no location entity `{to}`"));
    }
    let est = core_estimate_travel(project, &from, &to, point.as_ref(), mode.as_ref());
    let hours = project.default_hours_per_day();
    let mut out = format!("# Travel estimate: {} (`{from}`) → {} (`{to}`)\n\n", est.from_name, est.to_name);
    if est.resolved_from != from || est.resolved_to != to {
        writeln!(out, "Resolved via parent locations: `{}` → `{}`.\n", est.resolved_from, est.resolved_to).ok();
    }
    if let Some(raw) = &est.raw_distance_display {
        writeln!(out, "Straight-line (raw) distance: **{raw}**\n").ok();
    }
    if est.estimates.is_empty() {
        out.push_str("No active route or raw distance connects these locations for the requested mode(s).\n");
        return Ok(out);
    }
    for m in &est.estimates {
        let floor = m.floor_secs.map_or_else(|| "unknown".into(), |s| format_duration_secs(s, hours));
        let typ = m.typical_secs.map(|s| format!(" (typical {})", format_duration_secs(s, hours))).unwrap_or_default();
        let dist = m.distance_display.as_deref().unwrap_or("—");
        let tag = if m.from_vehicle { " [vehicle]" } else { "" };
        writeln!(out, "- **{}** (`{}`{tag}, {}): floor **{floor}**{typ} — {dist}", m.mode_name, m.mode_id, m.medium.key())
            .ok();
        if m.path.len() > 2 {
            let hops: Vec<&str> = m.path.iter().map(Slug::as_str).collect();
            writeln!(out, "  Path: {}", hops.join(" → ")).ok();
        }
        if let Some(note) = &m.note {
            writeln!(out, "  Note: {note}").ok();
        }
    }
    Ok(out)
}

pub fn audit_travel(server: &mut Server, args: &Args) -> ToolResult {
    let character = args.slug("character")?;
    let mode = args.slug("mode")?;
    let only_flagged = args.opt_bool("only_flagged")?.unwrap_or(true);
    let project = &server.project;
    let audit = core_audit_travel(project, character.as_ref(), mode.as_ref(), only_flagged);
    let mut out = format!(
        "# Travel continuity audit\n\nChecked {} location transition(s) ({} without mapped distance).\n",
        audit.checked_transitions, audit.unmapped_transitions
    );
    if audit.entries.is_empty() {
        out.push_str(if only_flagged {
            "\nNo impossible or tight travel transitions found.\n"
        } else {
            "\nNo mapped travel transitions found.\n"
        });
        return Ok(out);
    }
    out.push('\n');
    for e in &audit.entries {
        writeln!(
            out,
            "- **{}** (`{}`): {} → {} — {}\n  From: {} | To: {}",
            e.character_name, e.character, e.from_location_name, e.to_location_name, e.summary, e.from_ref, e.to_ref
        )
        .ok();
    }
    Ok(out)
}

pub fn upsert_route(server: &mut Server, args: &Args) -> ToolResult {
    let delete = args.bool("delete")?;
    if delete {
        let id = args.required_slug("id")?;
        let path = server.project.route_path(&id);
        server.project.delete_route(&id).map_err(|e| e.to_string())?;
        server.record_write([path], format!("Delete route {id}"));
        return Ok(format!("Deleted route `{id}`."));
    }
    let existing = args.slug("id")?.and_then(|id| server.project.route(&id).cloned());
    let from = match args.slug("from")? {
        Some(s) => s,
        None => existing.as_ref().map(|r| r.from.clone()).ok_or_else(|| "`from` is required".to_owned())?,
    };
    let to = match args.slug("to")? {
        Some(s) => s,
        None => existing.as_ref().map(|r| r.to.clone()).ok_or_else(|| "`to` is required".to_owned())?,
    };
    if server.project.entity(&from).is_none() {
        return Err(format!("no location entity `{from}`"));
    }
    if server.project.entity(&to).is_none() {
        return Err(format!("no location entity `{to}`"));
    }
    let kind = match args.str("kind")? {
        Some(k) => parse_route_kind(k)?,
        None => existing.as_ref().map_or(RouteKind::Raw, |r| r.kind),
    };
    let mut route = existing.unwrap_or_else(|| {
        Route::new(args.slug("id").ok().flatten().unwrap_or_else(|| Slug::new("route").expect("slug")), from.clone(), to.clone(), kind, None)
    });
    route.from = from;
    route.to = to;
    route.kind = kind;
    if let Some(name) = args.str("name")? {
        route.name = name.trim().to_owned();
    }
    if let Some(val) = args.get("length") {
        route.length = if val.is_null() {
            None
        } else {
            Some(Quantity::from_json(val).map_err(|e| e.to_string())?)
        };
    }
    if let Some(med) = args.str("medium")? {
        route.medium = (!med.trim().is_empty()).then(|| TravelMedium::from_str_lossy(med));
    }
    if let Some(bi) = args.opt_bool("bidirectional")? {
        route.bidirectional = bi;
    }
    if let Some(tf) = args.get("terrain_factor").and_then(Value::as_f64) {
        route.terrain_factor = Some(tf);
    }
    if let Some(rf) = args.get("reverse_factor").and_then(Value::as_f64) {
        route.reverse_factor = Some(rf);
    }
    if let Some(mt) = args.str("min_time")? {
        route.min_time = (!mt.trim().is_empty()).then(|| mt.trim().to_owned());
    }
    if let Some(list) = args.slug_list("allowed_modes")? {
        route.allowed_modes = list;
    }
    if let Some(list) = args.slug_list("blocked_modes")? {
        route.blocked_modes = list;
    }
    if let Some(valid_val) = args.get("valid") {
        route.valid = parse_span_value(valid_val)?;
    }
    if let Some(note) = args.str("note")? {
        route.note = note.trim().to_owned();
    }
    let id = if args.slug("id")?.is_some() {
        server.project.save_route(route.clone()).map_err(|e| e.to_string())?;
        route.id
    } else {
        server.project.create_route(route).map_err(|e| e.to_string())?
    };
    let path = server.project.route_path(&id);
    server.record_write([path], format!("Update route {id}"));
    Ok(format!("Saved route `{id}`."))
}

pub fn upsert_unit(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_str("id")?.trim().to_owned();
    if args.bool("delete")? {
        let removed = server.project.delete_unit(&id).map_err(|e| e.to_string())?;
        if removed {
            server.record_write([PathBuf::from(UNITS_FILE)], format!("Delete unit {id}"));
            return Ok(format!("Deleted custom unit `{id}`."));
        }
        return Err(format!("no custom unit `{id}`"));
    }
    let singular = args.str("singular")?.unwrap_or(&id).trim().to_owned();
    let plural = args.str("plural")?.map(str::trim).unwrap_or("").to_owned();
    let dimension = args.required_str("dimension")?.trim().to_owned();
    let base = args.bool("base")?;
    let value = args.get("value").and_then(Value::as_f64);
    let in_unit = args.str("in_unit")?.map(|s| s.trim().to_owned());
    let symbol = args.str("symbol")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let aliases = args
        .get("aliases")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(ToOwned::to_owned).collect())
        .unwrap_or_default();
    let note = args.str("note")?.unwrap_or("").trim().to_owned();
    let def = UnitDef { id: id.clone(), singular, plural, symbol, aliases, dimension, base, value, in_unit, note };
    server.project.upsert_unit(def).map_err(|e| e.to_string())?;
    server.record_write([PathBuf::from(UNITS_FILE)], format!("Update unit {id}"));
    Ok(format!("Saved custom unit `{id}`."))
}

pub fn upsert_travel_mode(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    if args.bool("delete")? {
        let removed = server.project.delete_travel_mode(&id).map_err(|e| e.to_string())?;
        if removed {
            server.record_write([PathBuf::from(MODES_FILE)], format!("Delete travel mode {id}"));
            return Ok(format!("Deleted custom travel mode `{id}`."));
        }
        return Err(format!("no custom travel mode `{id}`"));
    }
    let name = args.required_str("name")?.trim().to_owned();
    let medium = args.str("medium")?.map(TravelMedium::from_str_lossy).unwrap_or(TravelMedium::Land);
    let model = match args.str("model")?.unwrap_or("constant_speed") {
        "constant_speed" => TravelModel::ConstantSpeed,
        "brachistochrone" => TravelModel::Brachistochrone,
        "non_euclidean" => TravelModel::NonEuclidean,
        other => return Err(format!("unknown travel model `{other}`; use constant_speed, brachistochrone, or non_euclidean")),
    };
    let max_speed = args.get("max_speed").filter(|v| !v.is_null()).map(Quantity::from_json).transpose().map_err(|e| e.to_string())?;
    let typical_speed = args.get("typical_speed").filter(|v| !v.is_null()).map(Quantity::from_json).transpose().map_err(|e| e.to_string())?;
    let accel = args.get("accel").filter(|v| !v.is_null()).map(Quantity::from_json).transpose().map_err(|e| e.to_string())?;
    let max_hours_per_day = args.get("max_hours_per_day").and_then(Value::as_f64);
    let fixed_overhead = args.str("fixed_overhead")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let dimension = args.str("dimension")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let min_time_per_unit = args.str("min_time_per_unit")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let valid = args.get("valid").map(parse_span_value).transpose()?.flatten();
    let note = args.str("note")?.unwrap_or("").trim().to_owned();
    let mode = TravelMode {
        id: id.clone(),
        name,
        medium,
        model,
        max_speed,
        typical_speed,
        max_hours_per_day,
        fixed_overhead,
        accel,
        dimension,
        min_time_per_unit,
        valid,
        note,
        from_vehicle: None,
    };
    server.project.upsert_travel_mode(mode).map_err(|e| e.to_string())?;
    server.record_write([PathBuf::from(MODES_FILE)], format!("Update travel mode {id}"));
    Ok(format!("Saved travel mode `{id}`."))
}

pub fn upsert_coordinate_frame(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    if args.bool("delete")? {
        let removed = server.project.delete_frame(&id).map_err(|e| e.to_string())?;
        if removed {
            server.record_write([PathBuf::from(FRAMES_FILE)], format!("Delete coordinate frame {id}"));
            return Ok(format!("Deleted coordinate frame `{id}`."));
        }
        return Err(format!("no coordinate frame `{id}`"));
    }
    let name = args.required_str("name")?.trim().to_owned();
    let kind = match args.str("kind")?.unwrap_or("planar_2d") {
        "planar_2d" => FrameKind::Planar2d,
        "spherical" => FrameKind::Spherical,
        "space_3d" => FrameKind::Space3d,
        other => return Err(format!("unknown frame kind `{other}`; use planar_2d, spherical, or space_3d")),
    };
    let unit = args.str("unit")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let radius = args.get("radius").filter(|v| !v.is_null()).map(Quantity::from_json).transpose().map_err(|e| e.to_string())?;
    let note = args.str("note")?.unwrap_or("").trim().to_owned();
    let frame = CoordinateFrame { id: id.clone(), name, kind, unit, radius, note };
    server.project.upsert_frame(frame).map_err(|e| e.to_string())?;
    server.record_write([PathBuf::from(FRAMES_FILE)], format!("Update coordinate frame {id}"));
    Ok(format!("Saved coordinate frame `{id}`."))
}

fn parse_route_kind(s: &str) -> Result<RouteKind, String> {
    match s.trim().to_lowercase().as_str() {
        "raw" | "direct" | "straight" => Ok(RouteKind::Raw),
        "road" => Ok(RouteKind::Road),
        "trail" | "pass" | "path" => Ok(RouteKind::Trail),
        "rail" | "railway" => Ok(RouteKind::Rail),
        "river" | "waterway" => Ok(RouteKind::River),
        "sea" | "ocean" => Ok(RouteKind::Sea),
        "air_corridor" | "air" => Ok(RouteKind::AirCorridor),
        "hyperlane" | "space_lane" | "space" => Ok(RouteKind::Hyperlane),
        "portal" | "wormhole" => Ok(RouteKind::Portal),
        other => Err(format!("unknown route kind `{other}`")),
    }
}

fn parse_span_value(val: &Value) -> Result<Option<FactSpan>, String> {
    if val.is_null() {
        return Ok(None);
    }
    let obj = val.as_object().ok_or_else(|| "`valid` must be an object with optional `from` and `until`".to_owned())?;
    let parse_anchor = |v: &Value| -> Result<SpanAnchor, String> {
        if v.as_str() == Some("start") {
            return Ok(SpanAnchor::Start);
        }
        let m = v.as_object().ok_or_else(|| "span anchor must be \"start\" or { scene | event | date }".to_owned())?;
        if let Some(s) = m.get("scene").and_then(Value::as_str) {
            return Ok(SpanAnchor::Scene(Slug::new(s).map_err(|e| e.to_string())?));
        }
        if let Some(e) = m.get("event").and_then(Value::as_str) {
            return Ok(SpanAnchor::Event(Slug::new(e).map_err(|e| e.to_string())?));
        }
        if let Some(at) = m.get("at").and_then(Value::as_str) {
            let cal = m.get("calendar").and_then(Value::as_str).map(Slug::new).transpose().map_err(|e| e.to_string())?;
            return Ok(SpanAnchor::Date { at: at.to_owned(), calendar: cal });
        }
        Err("span anchor must specify `scene`, `event`, or `at`".into())
    };
    let from = obj.get("from").filter(|v| !v.is_null()).map(parse_anchor).transpose()?;
    let until = obj.get("until").filter(|v| !v.is_null()).map(parse_anchor).transpose()?;
    let span = FactSpan { from, until };
    Ok((!span.is_empty()).then_some(span))
}
