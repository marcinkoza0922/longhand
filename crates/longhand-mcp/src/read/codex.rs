//! The Codex: list_entity_types, list_entities, read_entity, and
//! list_mentions (where an entity is mentioned in the manuscript).

use std::fmt::Write as _;

use longhand_core::entity::{FieldDef, FieldKind};
use longhand_core::proposal::{Proposal, Target};
use longhand_core::story::RecordRef;

use super::{
    article, find_entity, find_scene, one_line, provenance_key, provenance_rule, reading_order, relative, toml_block,
    truncate, type_ids,
};
use crate::server::{Server, plural};
use crate::story::stale_text;
use crate::tools::{Args, ToolResult};

pub fn list_entity_types(server: &mut Server) -> ToolResult {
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
        out.push_str("\nNo entity types. Create one with upsert_entity_type.\n");
    }
    Ok(out)
}

pub fn list_entities(server: &mut Server, args: &Args) -> ToolResult {
    let only = args.slug("type")?;
    let project = &server.project;
    if let Some(kind) = &only
        && project.entity_type(kind).is_none()
    {
        return Err(format!("there's no entity type `{kind}`; the types are: {}", type_ids(project)));
    }
    let group = args.str("group")?.map(str::trim).filter(|g| !g.is_empty());
    if let Some(group) = group {
        let ty = only.as_ref().and_then(|kind| project.entity_type(kind)).ok_or("to list a `group`, give its `type`")?;
        if ty.group(group).is_none() {
            let groups: Vec<String> = ty.groups.iter().map(|g| format!("`{}`", g.id)).collect();
            let groups = if groups.is_empty() { "it has none".to_owned() } else { groups.join(", ") };
            return Err(format!("{} has no group `{group}`; its groups: {groups}", ty.name));
        }
    }
    let mut out = String::new();
    let mut total = 0;
    for (kind, ty) in project.entity_types() {
        if only.as_ref().is_some_and(|o| o != kind) {
            continue;
        }
        let mut entities = project.entities_of(kind);
        entities.retain(|e| group.is_none() || e.meta().group.as_deref() == group);
        total += entities.len();
        if entities.is_empty() && only.is_none() {
            continue;
        }
        writeln!(out, "## {} (type `{kind}`)\n", ty.name).ok();
        if entities.is_empty() {
            out.push_str("None yet.\n");
        }
        for entity in entities {
            let meta = entity.meta();
            write!(out, "- `{}`: {}", meta.id, meta.name).ok();
            if !meta.aliases.is_empty() {
                write!(out, " (aliases: {})", meta.aliases.join(", ")).ok();
            }
            if let Some(group) = ty.group_of(meta) {
                write!(out, "; group `{}`", group.id).ok();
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
    }
    let header = match total {
        0 => "No entities yet. Create them with upsert_entity.\n".to_owned(),
        n => format!("{n} entit{}. Provenance `agent` is yours to overwrite; `human` and `confirmed` only get proposals.\n\n", if n == 1 { "y" } else { "ies" }),
    };
    Ok(format!("# Entities\n\n{header}{}", out.trim_end()))
}

pub fn read_entity(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    let project = &server.project;
    let entity = find_entity(project, &id)?;
    let meta = entity.meta();
    let ty = project.entity_type(&meta.kind);
    let type_name = ty.map_or(meta.kind.as_str(), |t| t.name.as_str()).to_lowercase();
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
    let proposals: Vec<Proposal> = project
        .proposals()
        .0
        .into_iter()
        .filter(|p| p.target == Target::Entity(id.clone()))
        .collect();
    for p in &proposals {
        writeln!(out, "Open proposal `{}` by {}: {}", p.id, p.author, one_line(&p.note)).ok();
    }
    let scenes = project.mentions().scenes_mentioning(&id);
    if !scenes.is_empty() {
        let count: usize = scenes.iter().map(|(_, n)| n).sum();
        let n = scenes.len();
        writeln!(out, "Mentioned {count} time{} in {n} scene{} (list_mentions).", plural(count), plural(n)).ok();
    }

    write!(out, "\n## Fields\n\n{}\n", toml_block(meta)).ok();
    let prose = entity.prose().trim();
    writeln!(out, "\n## Prose\n\n{}", if prose.is_empty() { "(empty)" } else { prose }).ok();

    match ty {
        Some(ty) => {
            if !ty.groups.is_empty() {
                let groups: Vec<String> = ty.groups.iter().map(|g| format!("`{}` ({})", g.id, g.name)).collect();
                writeln!(out, "\nGroups of type `{}`: {}.", meta.kind, groups.join(", ")).ok();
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
            write!(out, ": {count} {}", field.options.join(", ")).ok();
        }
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
            let file = find_scene(project, &scene)?;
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
            let counts = project.mentions().scenes_mentioning(&entity);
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
                let title = project.scene(&scene).map_or("?", |s| s.meta().title.as_str());
                let chapter = project.structure.section_of(&scene).map_or_else(
                    || format!("no {}", project.levels().lowest().lower()),
                    |section| format!("{} `{}`", project.level_name(section).to_lowercase(), section.id),
                );
                writeln!(out, "- `{scene}`: {title} ({chapter}), {n} time{}", plural(*n)).ok();
            }
            Ok(out)
        }
        _ => Err("give either `scene` (the entities it mentions) or `entity` (the scenes that mention it)".into()),
    }
}
