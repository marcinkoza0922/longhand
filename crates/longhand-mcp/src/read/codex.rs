//! The Codex: list_types, list_entries, read_entry, and
//! list_mentions (where an entity is mentioned in the manuscript).

use std::fmt::Write as _;

use longhand_core::entity::{FieldDef, FieldKind, StoryPoint};
use longhand_core::record_suggestion::{RecordSuggestion, Target};
use longhand_core::story::RecordRef;

use super::{
    article, find_entity, find_document, one_line, provenance_key, provenance_rule, reading_order, relative, toml_block,
    truncate, type_ids,
};
use crate::server::{Server, plural};
use crate::story::stale_text;
use crate::tools::{Args, ToolResult};

pub fn list_types(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let mut out = String::from("# Entity types\n");
    for (id, ty) in project.entity_types() {
        let count = project.entities_of(id).len();
        // Writing to a `String` can't fail, here and throughout this file.
        writeln!(
            out,
            "\n## {} (`{id}`): {count} sheet{} in codex/{}/\n\n{}",
            ty.name,
            plural(count),
            ty.plural,
            toml_block(ty)
        ).ok();
    }
    if project.entity_types().next().is_none() {
        out.push_str("\nNo entity types. Create one with upsert_type.\n");
    }
    Ok(out)
}

pub fn list_entries(server: &mut Server, args: &Args) -> ToolResult {
    let only = args.slug("type")?;
    let point = story_point_arg(&server.project, args)?;
    let project = &server.project;
    if let Some(kind) = &only
        && project.entity_type(kind).is_none()
    {
        return Err(format!("there's no entity type `{kind}`; the types are: {}", type_ids(project)));
    }
    let reading = point.as_ref().map(|_| project.reading_order());
    let timeline = point.as_ref().map(|_| project.timeline());
    let mut out = String::new();
    let mut total = 0;
    for (kind, ty) in project.entity_types() {
        if only.as_ref().is_some_and(|o| !project.entity_type_is_or_subtype_of(kind, o)) {
            continue;
        }
        let entities = project.entities_of(kind);
        total += entities.len();
        if entities.is_empty() && only.as_ref() != Some(kind) {
            continue;
        }
        writeln!(out, "## {} (type `{kind}`)\n", project.entity_type_breadcrumb(kind)).ok();
        if entities.is_empty() {
            out.push_str("None yet.\n");
        }
        for entity in entities {
            let meta = entity.meta();
            let resolved = point.as_ref().zip(timeline.as_ref()).zip(reading.as_ref()).map(|((pt, tl), rd)| {
                longhand_core::entity::resolve_entity_at_with(project, tl, rd, meta, pt)
            });
            match &resolved {
                Some(r) if r.name_changed => write!(out, "- `{}`: {} (base: {})", meta.id, r.display_name, meta.name).ok(),
                _ => write!(out, "- `{}`: {}", meta.id, meta.name).ok(),
            };
            if !meta.aliases.is_empty() {
                write!(out, " (aliases: {})", meta.aliases.join(", ")).ok();
            }
            if !meta.changes.is_empty() {
                write!(out, " ({} timed change{})", meta.changes.len(), plural(meta.changes.len())).ok();
            }
            write!(out, "; provenance `{}`", provenance_key(meta.provenance)).ok();
            if let Some(stale) = project.staleness(&RecordRef::Entity(meta.id.clone())) {
                write!(out, "; **stale**: {}", stale_text(&stale.scenes)).ok();
            }
            if let Some(summary) = meta.extra.get("summary").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty())
            {
                write!(out, "; {}", truncate(&one_line(summary), 160)).ok();
            }
            out.push('\n');
        }
        out.push('\n');
        let _ = ty;
    }
    let header = match total {
        0 => "No entities yet. Create them with upsert_entry.\n".to_owned(),
        n => format!("{n} entit{}. Provenance `agent` is yours to overwrite; `human` and `confirmed` only get suggestions.\n\n", if n == 1 { "y" } else { "ies" }),
    };
    Ok(format!("# Entities\n\n{header}{}", out.trim_end()))
}

pub fn read_entry(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    let point = story_point_arg(&server.project, args)?;
    let project = &server.project;
    let entity = find_entity(project, &id)?;
    let meta = entity.meta();
    let ty = project.resolved_entity_type(&meta.kind);
    let type_name = ty.as_ref().map_or(meta.kind.as_str(), |t| t.name.as_str()).to_lowercase();
    let mut out = format!("# {} (`{id}`), {}\n\n", meta.name, article(&type_name));
    if let Some(path) = project.entity_path(&id) {
        writeln!(out, "File: {}", relative(project, &path)).ok();
    }
    writeln!(out, "Provenance: `{}`: {}", provenance_key(meta.provenance), provenance_rule(meta.provenance)).ok();
    if let Some(stale) = project.staleness(&RecordRef::Entity(id.clone())) {
        writeln!(
            out,
            "Stale: {} since it was written; re-read and update it with the scene in `sources` (list_stale).",
            stale_text(&stale.scenes)
        ).ok();
    }
    let suggestions: Vec<RecordSuggestion> = project
        .open_record_suggestions()
        .0
        .into_iter()
        .filter(|p| p.target == Target::Entity(id.clone()))
        .collect();
    for p in &suggestions {
        writeln!(out, "Open suggestion `record:{}` by {}: {}", p.id, p.author, one_line(&p.note)).ok();
    }
    let documents = project.mentions().documents_mentioning(&id);
    if !documents.is_empty() {
        let count: usize = documents.iter().map(|(_, n)| n).sum();
        let n = documents.len();
        writeln!(out, "Mentioned {count} time{} in {n} scene{} (list_mentions).", plural(count), plural(n)).ok();
    }

    write!(out, "\n## Fields\n\n{}\n", toml_block(meta)).ok();
    if let Some(point) = &point {
        let resolved = longhand_core::entity::resolve_entity_at(project, meta, point);
        writeln!(out, "\n## Resolved at {}\n", describe_point(project, point)).ok();
        if resolved.name_changed {
            writeln!(out, "- Display name: **{}** (base: {})", resolved.display_name, meta.name).ok();
        } else {
            writeln!(out, "- Display name: {}", resolved.display_name).ok();
        }
        for (key, fv) in resolved.changed_fields() {
            let val = fv.value.as_ref().map_or_else(|| "(cleared)".to_owned(), ToString::to_string);
            let why = fv
                .change_index
                .and_then(|i| meta.changes.get(i))
                .map(|c| {
                    let from = c.from.display(project);
                    if c.note.is_empty() { format!(" (from {from})") } else { format!(" (from {from}: {})", c.note) }
                })
                .unwrap_or_default();
            writeln!(out, "- `{key}`: {val}{why}").ok();
        }
        if !resolved.unplaced_changes.is_empty() {
            writeln!(out, "- Unplaced timed changes: {}", resolved.unplaced_changes.len()).ok();
        }
    } else if !meta.changes.is_empty() {
        writeln!(out, "\n## Time-spanned changes\n").ok();
        for c in &meta.changes {
            let from = c.from.display(project);
            let until = c.until.as_ref().map(|u| format!(" until {}", u.display(project))).unwrap_or_default();
            let val = if c.value.is_null() { "(cleared)".to_owned() } else { c.value.to_string() };
            let note = if c.note.is_empty() { String::new() } else { format!(" — {}", c.note) };
            writeln!(out, "- `{}` → {val} (from {from}{until}){note}", c.field).ok();
        }
    }
    if let Some(loc_slug) = longhand_core::Slug::new("location").ok()
        && project.entity_type_is_or_subtype_of(&meta.kind, &loc_slug)
        && let Some(ctx) = longhand_core::world::location_context_at(project, &id, point.as_ref())
    {
        writeln!(out, "\n## Geography, politics & distances\n").ok();
        if let Some(bc) = ctx.breadcrumb() {
            writeln!(out, "- Context: {bc}").ok();
        }
        if !ctx.borders.is_empty() {
            let b: Vec<String> = ctx.borders.iter().map(|(bid, n, q)| match q {
                Some(q) => format!("{n} (`{bid}`, {q})"),
                None => format!("{n} (`{bid}`)"),
            }).collect();
            writeln!(out, "- Borders: {}", b.join(", ")).ok();
        }
        if !ctx.ruled_by.is_empty() {
            let r: Vec<String> = ctx.ruled_by.iter().map(|(rid, n, _)| format!("{n} (`{rid}`)")).collect();
            writeln!(out, "- Ruled by: {}", r.join(", ")).ok();
        }
        let routes = project.routes_for(&id);
        if !routes.is_empty() {
            for r in routes {
                let other = r.other_end(&id).map_or("?", longhand_core::Slug::as_str);
                let len = r.length.as_ref().map(|q| project.units().format(q)).unwrap_or_else(|| "—".into());
                writeln!(out, "- Route `{}` ({}, {}): to `{other}` = {len}", r.id, r.display_name(), r.kind.key()).ok();
            }
        }
    } else if let Some(pol_slug) = longhand_core::Slug::new("polity").ok()
        && project.entity_type_is_or_subtype_of(&meta.kind, &pol_slug)
        && let Some(ctx) = longhand_core::world::polity_context_at(project, &id, point.as_ref())
    {
        writeln!(out, "\n## Polity context\n").ok();
        if !ctx.capitals.is_empty() {
            let c: Vec<String> = ctx.capitals.iter().map(|(cid, n)| format!("{n} (`{cid}`)")).collect();
            writeln!(out, "- Capital: {}", c.join(", ")).ok();
        }
        if !ctx.parent_polities.is_empty() {
            let p: Vec<String> = ctx.parent_polities.iter().map(|(pid, n)| format!("{n} (`{pid}`)")).collect();
            writeln!(out, "- Part of: {}", p.join(" › ")).ok();
        }
        if !ctx.territories.is_empty() {
            let t: Vec<String> = ctx.territories.iter().map(|(tid, n)| format!("{n} (`{tid}`)")).collect();
            writeln!(out, "- Governs: {}", t.join(", ")).ok();
        }
        if !ctx.borders.is_empty() {
            let b: Vec<String> = ctx.borders.iter().map(|(bid, n, _)| format!("{n} (`{bid}`)")).collect();
            writeln!(out, "- Borders: {}", b.join(", ")).ok();
        }
    }
    let prose = entity.prose().trim();
    writeln!(out, "\n## Prose\n\n{}", if prose.is_empty() { "(empty)" } else { prose }).ok();

    match ty {
        Some(ty) => {
            if let Some(parent) = &ty.parent {
                writeln!(out, "\nSubtype of `{parent}`.").ok();
            }
            writeln!(out, "\n## Fields of type `{}`\n", meta.kind).ok();
            if ty.fields.is_empty() {
                out.push_str("None: only `name`, `aliases` and the prose.\n");
            }
            for field in &ty.fields {
                writeln!(out, "- {}", describe_field(field)).ok();
            }
            let extra: Vec<&String> =
                meta.extra.keys().filter(|k| !ty.fields.iter().any(|f| &f.key == *k)).collect();
            if !extra.is_empty() {
                let keys: Vec<String> = extra.iter().map(|k| format!("`{k}`")).collect();
                writeln!(out, "\nThis sheet also has fields its type doesn't define: {}.", keys.join(", ")).ok();
            }
        }
        None => {
            writeln!(out, "\nIts type `{}` doesn't exist.", meta.kind).ok();
        }
    }
    Ok(out)
}

/// One line describing a type field: key, kind and constraints.
pub fn describe_field(field: &FieldDef) -> String {
    let mut out = format!("`{}` ({}", field.key, field.kind.key());
    match field.kind {
        FieldKind::Enum => {
            let count = if field.multiple { "a list from" } else { "one of" };
            let custom = if field.allow_custom { "; or custom value" } else { "" };
            write!(out, ": {count} {}{custom}", field.options.join(", ")).ok();
        }
        FieldKind::Quantity => match &field.dimension {
            Some(dim) => _ = write!(out, ": a {dim} quantity such as \"12 km\" or {{\"value\": 12, \"unit\": \"km\"}}"),
            None => out.push_str(": a quantity such as \"12 km\" or {\"value\": 12, \"unit\": \"km\"}"),
        },
        FieldKind::Ref => {
            match &field.to {
                Some(to) => _ = write!(out, " to a `{to}`"),
                None => out.push_str(" to any entity"),
            }
            if field.multiple {
                out.push_str("; a list of ids");
            } else {
                out.push_str("; one id");
            }
        }
        FieldKind::List => out.push_str(": a list of strings"),
        FieldKind::Date => out.push_str(": a string such as \"1182-03-14\""),
        FieldKind::Time => out.push_str(": a story time such as {\"at\": \"1182-03-14\"}"),
        FieldKind::Number => {
            out.push_str(": a number");
            if let Some(min) = field.min {
                write!(out, ", min {min}").ok();
            }
            if let Some(max) = field.max {
                write!(out, ", max {max}").ok();
            }
        }
        FieldKind::Bool => out.push_str(": true or false"),
        FieldKind::Scene | FieldKind::Section => {
            if let Some(level) = &field.to {
                write!(out, " at level {level}").ok();
            }
            out.push_str(if field.multiple { ": a list of ids" } else { ": one id" });
        }
        FieldKind::Thread => {
            out.push_str(if field.multiple { ": a list of thread ids" } else { ": one thread id" });
        }
        FieldKind::Facts => out.push_str(": facts about this entry (stored in codex/facts/)"),
        FieldKind::Knowledge => out.push_str(": what this entry knows over time (stored in codex/facts/)"),
        FieldKind::Appearance => out.push_str(
            ": {\"traits\": {\"height\": ..., \"eye_color\": ...}, \"features\": [{\"feature\": \"Scar\", \"detail\": ...}]}",
        ),
        FieldKind::AppearanceTable => {
            out.push_str(": list of {\"key\": ..., \"label\": ..., \"placeholder\": ...} trait definitions")
        }
        FieldKind::Lexicon => {
            out.push_str(": list of {\"term\": ..., \"forms\": [...], \"kind\": ..., \"meaning\": ...} lexicon entries")
        }
        FieldKind::Travel => {
            out.push_str(": pairwise distances, routes and travel times (managed in codex/travel/)")
        }
        FieldKind::Text | FieldKind::Longtext => {}
    }
    out.push(')');
    if !field.name.is_empty() {
        write!(out, " {}", one_line(&field.name)).ok();
    }
    if !field.help.trim().is_empty() {
        write!(out, ": {}", one_line(&field.help)).ok();
    }
    out
}

pub fn list_mentions(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    match (args.slug("scene")?, args.slug("entity")?) {
        (Some(scene), None) => {
            let file = find_document(project, &scene)?;
            let found = project.mentions().entities_in(&scene);
            if found.is_empty() {
                return Ok(format!(
                    "Scene `{scene}` ({}) mentions no entity by name or alias.\n",
                    file.meta().title
                ));
            }
            let mut out = format!("# Entities mentioned in scene `{scene}` ({}), most first\n\n", file.meta().title);
            for (id, n) in found {
                let (name, kind) = project
                    .entity(&id)
                    .map_or(("?".to_owned(), "?".to_owned()), |e| (e.meta().name.clone(), e.meta().kind.to_string()));
                writeln!(out, "- `{id}`: {name} ({kind}), {n} time{}", plural(n)).ok();
            }
            Ok(out)
        }
        (None, Some(entity)) => {
            let file = find_entity(project, &entity)?;
            let counts = project.mentions().documents_mentioning(&entity);
            let name = &file.meta().name;
            if counts.is_empty() {
                return Ok(format!(
                    "No scene mentions {name} (`{entity}`) by name or alias. If the text calls them something \
                     else, add it to `aliases`.\n"
                ));
            }
            let mut out = format!("# Scenes mentioning {name} (`{entity}`), in reading order\n\n");
            for scene in reading_order(project) {
                let Some((_, n)) = counts.iter().find(|(s, _)| s == &scene) else { continue };
                let title = project.document(&scene).map_or("?", |s| s.meta().title.as_str());
                let chapter = project.chapter_place(&scene).map(|p| p.section).map_or_else(
                    || format!("no {}", project.levels().chapter_level().lower()),
                    |section| format!("{} `{}`", project.level_name(section).to_lowercase(), section.id),
                );
                writeln!(out, "- `{scene}`: {title} ({chapter}), {n} time{}", plural(*n)).ok();
            }
            Ok(out)
        }
        _ => Err("give either `scene` (the entities it mentions) or `entity` (the scenes that mention it)".into()),
    }
}

pub(crate) fn story_point_arg(project: &longhand_core::Project, args: &Args) -> Result<Option<StoryPoint>, String> {
    let scene = args.slug("at_scene")?;
    let event = args.slug("at_event")?;
    let date = args.str("at_date")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let calendar = args.slug("calendar")?;
    let count = usize::from(scene.is_some()) + usize::from(event.is_some()) + usize::from(date.is_some());
    if count > 1 {
        return Err("pass at most one of `at_scene`, `at_event`, or `at_date`".into());
    }
    if let Some(scene) = scene {
        find_document(project, &scene)?;
        return Ok(Some(StoryPoint::Scene(scene)));
    }
    if let Some(event) = event {
        if project.record::<longhand_core::story::Event>(&event).is_none() {
            return Err(format!("there's no event `{event}`"));
        }
        return Ok(Some(StoryPoint::Event(event)));
    }
    if let Some(at) = date {
        project.calendars().span(&at, calendar.as_ref())?;
        return Ok(Some(StoryPoint::Date { at, calendar }));
    }
    Ok(None)
}

fn describe_point(project: &longhand_core::Project, point: &StoryPoint) -> String {
    match point {
        StoryPoint::Scene(id) => project
            .document(id)
            .map_or_else(|| format!("scene `{id}`"), |s| format!("scene `{id}` ({})", s.meta().title)),
        StoryPoint::Event(id) => project
            .record::<longhand_core::story::Event>(id)
            .map_or_else(|| format!("event `{id}`"), |e| format!("event `{id}` ({})", e.title)),
        StoryPoint::Tick(t) => format!("tick {t}"),
        StoryPoint::Date { at, calendar } => match project.calendars().span(at, calendar.as_ref()) {
            Ok(span) => project.calendars().format(&span, calendar.as_ref()),
            Err(_) => at.clone(),
        },
    }
}
