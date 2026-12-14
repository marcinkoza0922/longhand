//! The manuscript: list_structure (chapters and scenes in reading order)
//! and read_scene.

use std::fmt::Write as _;

use longhand_core::annotation::Kind;
use longhand_core::text::paragraphs;
use longhand_core::{Project, Slug};

use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

use super::{find_scene, one_line, toml_block};

pub fn list_structure(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let mut out = format!("# {}: chapters and scenes in reading order\n", project.title());
    if project.structure.chapters.is_empty() {
        out.push_str("\nNo chapters yet.\n");
    }
    for (ix, chapter) in project.structure.chapters.iter().enumerate() {
        let _ = writeln!(
            out,
            "\n## {}. {} (`{}`), {} words\n",
            ix + 1,
            chapter.title,
            chapter.id,
            project.chapter_word_count(&chapter.id)
        );
        if chapter.scenes.is_empty() {
            out.push_str("No scenes.\n");
        }
        for (n, id) in chapter.scenes.iter().enumerate() {
            scene_line(&mut out, project, &format!("{}.", n + 1), id);
        }
    }
    let unplaced = project.unplaced_scenes();
    if !unplaced.is_empty() {
        out.push_str("\n## Not placed in any chapter\n\n");
        for id in unplaced {
            scene_line(&mut out, project, "-", id);
        }
    }
    Ok(out)
}

fn scene_line(out: &mut String, project: &Project, bullet: &str, id: &Slug) {
    let Some(scene) = project.scene(id) else {
        let _ = writeln!(out, "{bullet} `{id}`: its file is missing");
        return;
    };
    let meta = scene.meta();
    let _ = write!(
        out,
        "{bullet} `{id}`: {} ({}, {} words",
        meta.title,
        meta.status.label().to_lowercase(),
        project.scene_word_count(id)
    );
    if let Some(pov) = &meta.pov {
        let _ = write!(out, ", POV `{pov}`");
    }
    out.push(')');
    if !meta.synopsis.trim().is_empty() {
        let _ = write!(out, ": {}", one_line(&meta.synopsis));
    }
    out.push('\n');
}

pub fn read_scene(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("scene")?;
    let numbered = args.bool("numbered")?;
    let project = &server.project;
    let scene = find_scene(project, &id)?;
    let meta = scene.meta();
    let mut out = format!("# Scene `{id}`: {}\n\n", meta.title);

    match project.structure.position(&id) {
        Some((c, s)) => {
            let chapter = &project.structure.chapters[c];
            let _ = write!(
                out,
                "Scene {} of {} in chapter {}, {} (`{}`)",
                s + 1,
                chapter.scenes.len(),
                c + 1,
                chapter.title,
                chapter.id
            );
        }
        None => out.push_str("Not placed in any chapter"),
    }
    let _ = write!(out, "; {} words", project.scene_word_count(&id));
    let annotations = project.annotations(&id);
    let open = annotations
        .iter()
        .filter(|(a, _)| a.status.is_open() && matches!(a.kind, Kind::Comment | Kind::Suggestion) && !a.is_reply())
        .count();
    if open > 0 {
        let _ = write!(out, "; {open} open comment{} or suggestion{} (list_annotations)", plural(open), plural(open));
    }
    out.push_str(".\n");

    let mentions = project.mentions().entities_in(&id);
    if !mentions.is_empty() {
        let names: Vec<String> = mentions
            .iter()
            .map(|(e, n)| format!("{} (`{e}`) ×{n}", project.entity(e).map_or("?", |e| e.meta().name.as_str())))
            .collect();
        let _ = writeln!(out, "Mentions: {}.", names.join(", "));
    }

    let _ = write!(out, "\n## Metadata\n\n{}\n", toml_block(meta));
    let prose = scene.prose();
    if prose.trim().is_empty() {
        out.push_str("\n## Prose\n\n(empty)\n");
    } else if numbered {
        out.push_str("\n## Prose, paragraphs numbered\n\n");
        for (n, range) in paragraphs(prose).into_iter().enumerate() {
            let _ = writeln!(out, "[{}] {}\n", n + 1, &prose[range]);
        }
    } else {
        let _ = writeln!(out, "\n## Prose\n\n{}", prose.trim_end());
    }
    Ok(out)
}
