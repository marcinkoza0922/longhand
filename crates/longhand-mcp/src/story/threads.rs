//! get_threads: the plot threads, their member events in order, and what
//! leads to what.

use std::fmt::Write as _;

use longhand_core::Slug;
use longhand_core::story::{Event, RecordRef, Thread};

use crate::read::{one_line, provenance_key, reading_order};
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

use super::{Story, find_record, record_header, record_toml};

pub fn get_threads(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    let only = args.slug("id")?;
    if let Some(id) = &only {
        find_record::<Thread>(project, id)?;
    }
    let story = Story::new(project);
    let threads = project.records::<Thread>();
    let mut out = String::new();
    if only.is_none() {
        out.push_str("# Threads\n\n");
        let n = threads.len();
        let _ = writeln!(
            out,
            "{n} thread{}. A thread's members are the events its `events` lists, in that order, then the other \
             events that name it in their `threads`, in story order.",
            plural(n)
        );
        if threads.is_empty() {
            out.push_str("\nNo threads yet. Create them with upsert_thread.\n");
        }
    }
    for (id, thread) in threads.iter().filter(|(id, _)| only.as_ref().is_none_or(|o| o == *id)) {
        match &only {
            Some(_) => _ = writeln!(out, "# Thread `{id}`: {}\n", thread.title),
            None => _ = writeln!(out, "\n## {} (`{id}`)\n", thread.title),
        }
        let mut about = vec![
            format!("{} (`{}`)", thread.kind.label(), thread.kind.key()),
            format!("color `{}`", thread.color.as_deref().unwrap_or("none")),
            format!("provenance `{}`", provenance_key(thread.provenance)),
        ];
        if only.is_none()
            && let Some(stale) = story.stale_of(&RecordRef::Thread(id.clone()))
        {
            about.push(format!("**stale**: {stale}"));
        }
        let _ = writeln!(out, "{}.", about.join("; "));
        if !thread.summary.trim().is_empty() {
            let _ = writeln!(out, "{}", one_line(&thread.summary));
        }
        let members = &story.members[id];
        out.push('\n');
        if members.is_empty() {
            out.push_str("No events yet.\n");
        }
        for (n, event_id) in members.iter().enumerate() {
            let _ = write!(out, "{}. {}", n + 1, story.event_line(event_id));
            if let Some(event) = project.record::<Event>(event_id) {
                if !event.depicted_in.is_empty() {
                    let scenes: Vec<String> = event.depicted_in.iter().map(|s| format!("`{s}`")).collect();
                    let _ = write!(out, "; in scene{} {}", plural(scenes.len()), scenes.join(", "));
                }
                if !event.leads_to.is_empty() {
                    let next: Vec<String> = event.leads_to.iter().map(|s| format!("`{s}`")).collect();
                    let _ = write!(out, "; leads to {}", next.join(", "));
                }
            }
            out.push('\n');
        }
        let depicting: Vec<&Slug> =
            (members.iter()).filter_map(|m| project.record::<Event>(m)).flat_map(|e| e.depicted_in.iter()).collect();
        let own: Vec<String> = reading_order(project)
            .into_iter()
            .filter(|s| !depicting.contains(&s))
            .filter(|s| project.scene(s).is_some_and(|scene| scene.meta().threads.contains(id)))
            .map(|s| format!("`{s}`"))
            .collect();
        if !own.is_empty() {
            let _ = writeln!(out, "\nScenes also in this thread (by their own `threads`): {}.", own.join(", "));
        }
        if only.is_some() {
            out.push('\n');
            record_header(&mut out, &story, thread);
            let _ = write!(out, "\n{}", record_toml(thread));
        }
    }
    if only.is_some() {
        return Ok(out);
    }

    let events = project.records::<Event>();
    let mut links = Vec::new();
    for (id, event) in events {
        let from = story.threads_of_event(id);
        for next in &event.leads_to {
            let to = story.threads_of_event(next);
            if from != to && !(from.is_empty() && to.is_empty()) {
                let names = |threads: &[Slug]| match threads {
                    [] => "no thread".to_owned(),
                    _ => threads.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", "),
                };
                links.push(format!("- `{id}` ({}) leads to `{next}` ({})", names(&from), names(&to)));
            }
        }
    }
    if !links.is_empty() {
        let _ = writeln!(out, "\n## Links between threads\n\n{}", links.join("\n"));
    }
    let loose: Vec<String> = (events.keys())
        .filter(|id| story.threads_of_event(id).is_empty())
        .map(|id| format!("- {}", story.event_line(id)))
        .collect();
    if !loose.is_empty() {
        let _ = writeln!(out, "\n## Events in no thread\n\n{}", loose.join("\n"));
    }
    Ok(out)
}
