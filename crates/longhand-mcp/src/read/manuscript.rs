//! The manuscript: list_structure (its levels and documents in reading order)
//! and read_document.

use std::collections::HashMap;
use std::fmt::Write as _;

use longhand_core::annotation::Kind;
use longhand_core::levels::plural as plural_name;
use longhand_core::text::paragraphs;
use longhand_core::{Project, Slug};

use super::{find_document, one_line, toml_block};
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

pub fn list_structure(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let levels = project.levels();
    let lowest = levels.chapter_level().lower();
    let kinds: Vec<String> = levels.field_types().filter(|level| !project.structure.has_roles()
        && levels.get(&level.id).is_some() || project.structure.sections.iter().any(|s| s.level == level.id)).map(|level| plural_name(&level.lower())).collect();
    let mut out = format!("# {}: {} in reading order\n", project.title(), list(&kinds));
    writeln!(out, "Project default stage: {}", project.effective_stage(None).key()).ok();
    if project.structure.sections.is_empty() {
        // Writing to a `String` can't fail, here and throughout this file.
        writeln!(out, "\nNo {} yet.", plural_name(&lowest)).ok();
    }
    for level in levels.manuscript_levels() {
        writeln!(out, "\n{} (`{}`) has role `manuscript`. Use a section id to scope issues to a book.", level.name, level.id).ok();
    }
    let mut numbers: HashMap<&Slug, usize> = HashMap::new();
    let mut leaf_in_parent: HashMap<Option<Slug>, usize> = HashMap::new();
    for (section, depth) in project.structure.sections.iter().zip(project.structure.depths()) {
        if section.role.is_none() && section.is_file(levels) && !section.is_manuscript(levels)
            && !section.is_chapter(levels)
            && let [document_id] = section.scenes.as_slice()
        {
            let count = leaf_in_parent.entry(section.parent.clone()).or_default();
            *count += 1;
            if *count == 1 {
                out.push('\n');
            }
            scene_line(&mut out, project, &format!("{count}."), document_id);
            continue;
        }
        if section.is_manuscript(levels) {
            writeln!(out, "\nManuscript `{}` stage: {}", section.id, project.effective_stage(Some(&section.id)).key()).ok();
            numbers.retain(|level, _| **level == section.level);
        }
        let number = numbers.entry(&section.level).or_default();
        *number += 1;
        writeln!(
            out,
            "\n{} {} {number}: {} (`{}`), {} words",
            "#".repeat(depth + 2),
            project.level_name(section),
            section.title,
            section.id,
            project.section_word_count(&section.id)
        ).ok();
        let kind = if section.is_file(levels) { "document" } else { "folder" };
        let mut flags = Vec::new();
        if !section.opening.is_default() {
            flags.push(format!("opening `{}`", section.opening.label()));
        }
        if !section.show_in_contents {
            flags.push("hidden from contents".into());
        }
        if let Some(hint) = section.hint {
            flags.push(format!("hint `{}`", hint.name().to_lowercase()));
        } else if let Some(role) = section.role {
            flags.push(format!("role `{}`", role.name().to_lowercase()));
        }
        if section.excluded {
            flags.push("excluded".to_owned());
        }
        if !flags.is_empty() {
            writeln!(out, "{kind}, {}", flags.join(", ")).ok();
        }
        if !section.synopsis.trim().is_empty() {
            writeln!(out, "Synopsis: {}", one_line(&section.synopsis)).ok();
        }
        if let Some(author) = section.author.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            writeln!(out, "author = {author}").ok();
        }
        let holds_sections = project.structure.subtree(&section.id).is_some_and(|inside| inside.len() > 1);
        if section.is_chapter(levels) && !holds_sections && section.scenes.is_empty() {
            out.push_str("\nNo scenes.\n");
        } else if section.scenes.is_empty() && !holds_sections {
            out.push_str("\nEmpty.\n");
        } else if !section.scenes.is_empty() {
            out.push('\n');
        }
        for (n, id) in section.scenes.iter().enumerate() {
            scene_line(&mut out, project, &format!("{}.", n + 1), id);
        }
    }
    let unplaced = project.unplaced_documents();
    if !unplaced.is_empty() {
        writeln!(out, "\n## Not placed in any {lowest}\n").ok();
        for id in unplaced {
            scene_line(&mut out, project, "-", id);
        }
    }
    Ok(out)
}

/// "parts, chapters and scenes".
fn list(names: &[String]) -> String {
    match names {
        [names @ .., last] if !names.is_empty() => format!("{} and {last}", names.join(", ")),
        names => names.concat(),
    }
}

fn scene_line(out: &mut String, project: &Project, bullet: &str, id: &Slug) {
    let Some(document) = project.document(id) else {
        writeln!(out, "{bullet} `{id}`: its file is missing").ok();
        return;
    };
    let meta = document.meta();
    write!(
        out,
        "{bullet} `{id}`: {} ({}, {} words",
        meta.title,
        meta.status.label().to_lowercase(),
        project.document_word_count(id)
    ).ok();
    if let Some(pov) = &meta.pov {
        write!(out, ", POV `{pov}`").ok();
    }
    if let Some(location) = &meta.location {
        write!(out, ", location `{location}`").ok();
    }
    let author = project.effective_author_for_document(id, None);
    if !author.is_empty() {
        write!(out, ", author {author}").ok();
    }
    out.push(')');
    if !meta.synopsis.trim().is_empty() {
        write!(out, ": {}", one_line(&meta.synopsis)).ok();
    }
    out.push('\n');
}

pub fn read_document(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("scene")?;
    let numbered = args.bool("numbered")?;
    let project = &server.project;
    let document = find_document(project, &id)?;
    let meta = document.meta();
    let mut out = format!("# Scene `{id}`: {}\n\n", meta.title);

    match project.chapter_place(&id) {
        Some(place) => {
            let section = place.section;
            write!(
                out,
                "Scene {} of {} in {} {}, {} (`{}`)",
                place.scene,
                project.structure.documents_in(&section.id).count(),
                project.level_name(section).to_lowercase(),
                place.number,
                section.title,
                section.id
            ).ok();
            let path = project.section_path(&section.id);
            if !path.is_empty() {
                write!(out, ", in {path}").ok();
            }
        }
        None => {
            write!(out, "Not placed in any {}", project.levels().chapter_level().lower()).ok();
        }
    }
    write!(out, "; {} words", project.document_word_count(&id)).ok();
    let annotations = project.annotations(&id);
    let open = annotations
        .iter()
        .filter(|(a, _)| a.status.is_open() && matches!(a.kind, Kind::Comment | Kind::Suggestion) && !a.is_reply())
        .count();
    if open > 0 {
        write!(out, "; {open} open comment{} or suggestion{} (list_annotations)", plural(open), plural(open)).ok();
    }
    out.push_str(".\n");

    let mentions = project.mentions().entities_in(&id);
    if !mentions.is_empty() {
        let point = longhand_core::entity::StoryPoint::Scene(id.clone());
        let names: Vec<String> = mentions
            .iter()
            .map(|(e, n)| {
                let shown = project
                    .resolve_entity_at(e, &point)
                    .map(|r| r.display_name)
                    .or_else(|| project.entity(e).map(|ent| ent.meta().name.clone()))
                    .unwrap_or_else(|| "?".to_owned());
                format!("{shown} (`{e}`) ×{n}")
            })
            .collect();
        writeln!(out, "Mentions: {}.", names.join(", ")).ok();
    }
    let anachronisms = project.document_anachronisms(&id);
    if !anachronisms.is_empty() {
        writeln!(out, "Timed name warnings:").ok();
        for a in &anachronisms {
            writeln!(out, "- `{}`: {}", a.entity, a.reason).ok();
        }
    }

    let effective_author = project.effective_author_for_document(&id, None);
    if !effective_author.is_empty()
        && meta.author.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_none()
    {
        writeln!(out, "Effective author: {effective_author} (inherited).").ok();
    }

    write!(out, "\n## Metadata\n\n{}\n", toml_block(meta)).ok();
    let prose = document.prose();
    if prose.trim().is_empty() {
        out.push_str("\n## Prose\n\n(empty)\n");
    } else if numbered {
        out.push_str("\n## Prose, paragraphs numbered\n\n");
        for (n, range) in paragraphs(prose).into_iter().enumerate() {
            writeln!(out, "[{}] {}\n", n + 1, prose.get(range).unwrap_or_default()).ok();
        }
    } else {
        writeln!(out, "\n## Prose\n\n{}", prose.trim_end()).ok();
    }
    Ok(out)
}
