//! get_knowledge: who knows what, and when, as the knowledge matrix holds it.

use std::fmt::Write as _;

use longhand_core::proposal::Target;
use longhand_core::story::knowledge::{Order, Step};
use longhand_core::story::records::{Anchor, Change, KnowledgeState, READER};
use longhand_core::story::{Fact, RecordRef};
use longhand_core::{Project, Slug};

use super::{Story, find_record, record_header, record_toml};
use crate::read::{find_entity, find_scene, one_line, provenance_key};
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

pub fn get_knowledge(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    let only_fact = args.slug("fact")?;
    let who = args.str("who")?.map(|w| w.trim().to_owned()).filter(|w| !w.is_empty());
    let at_scene = args.slug("at_scene")?;
    if let Some(fact) = &only_fact {
        find_record::<Fact>(project, fact)?;
    }
    if let Some(who) = who.as_deref().filter(|w| *w != READER) {
        let id = Slug::new(who).map_err(|e| format!("`who`: {e}"))?;
        find_entity(project, &id)?;
    }
    let story = Story::new(project);
    let knowledge = project.knowledge(Order::Reading, &story.timeline);
    let step = match &at_scene {
        Some(scene) => {
            let title = find_scene(project, scene)?.meta().title.clone();
            let step = knowledge.step_of(&Step::Scene(scene.clone())).ok_or_else(|| {
                format!("scene `{scene}` isn't placed in any {}, so it has no place in reading order", project.levels().chapter_level().lower())
            })?;
            Some((scene, title, step))
        }
        None => None,
    };

    let facts: Vec<&Fact> = (project.records::<Fact>().values())
        .filter(|f| only_fact.as_ref().is_none_or(|id| &f.id == id))
        .filter(|f| only_fact.is_some() || who.as_ref().is_none_or(|w| f.states.iter().any(|s| &s.who == w)))
        .collect();

    let mut out = match &step {
        Some((scene, title, step)) => format!(
            "# Knowledge as of scene `{scene}` ({title}), scene {step} of {} in reading order\n\n",
            knowledge.steps.len() - 1
        ),
        None => "# Knowledge: who knows what, when\n\n".to_owned(),
    };
    let total = project.records::<Fact>().len();
    // Writing to a `String` can't fail, here and throughout this file.
    writeln!(
        out,
        "{} of {total} fact{}{}. States: {}. A character is unaware before their first change.",
        facts.len(),
        plural(total),
        who.as_ref().map(|w| format!(", only `{w}`")).unwrap_or_default(),
        KnowledgeState::ALL.map(KnowledgeState::key).join(", ")
    ).ok();
    if facts.is_empty() {
        out.push_str(if total == 0 { "\nNo facts yet. Create them with upsert_fact.\n" } else { "\nNone.\n" });
    }
    if !project.fact_groups().is_empty() && only_fact.is_none() {
        out.push_str("\n### Fact groups\n\n");
        for group in project.fact_groups().values() {
            let count = project.facts_in_group(Some(&group.id)).len();
            write!(out, "- `{}` ({}, {} fact{})", group.id, group.name, count, plural(count)).ok();
            if !group.description.is_empty() {
                write!(out, ": {}", one_line(&group.description)).ok();
            }
            out.push('\n');
        }
    }
    for fact in facts {
        writeln!(out, "\n## `{}`: {}\n", fact.id, fact.statement.trim()).ok();
        let mut about = vec![if fact.truth { "True".to_owned() } else { "**Not true** (`truth = false`)".to_owned() }];
        if let Some(gid) = &fact.group {
            let label = project.fact_group(gid).map_or_else(|| gid.to_string(), |g| format!("{} (`{gid}`)", g.name));
            about.push(format!("group {label}"));
        }
        if let Some(structure) = &fact.structure {
            let obj = match &structure.object {
                longhand_core::story::FactObject::Entity(id) => format!("`{id}`"),
                longhand_core::story::FactObject::Text(text) => format!("\"{text}\""),
            };
            let qual = structure.qualifier.as_deref().map_or_else(String::new, |q| format!(" ({q})"));
            about.push(format!("structured: `{}` {} {obj}{qual}", structure.subject, structure.predicate));
        }
        if let Some(span) = longhand_core::story::format_span_label(project, fact.valid.as_ref()) {
            about.push(format!("valid {span}"));
        }
        if !fact.subjects.is_empty() {
            let subs: Vec<String> = fact.subjects.iter().map(|s| format!("`{s}`")).collect();
            about.push(format!("about {}", subs.join(", ")));
        }
        about.push(format!("provenance `{}`", provenance_key(fact.provenance)));
        if let Some(stale) = story.stale_of(&RecordRef::Fact(fact.id.clone())) {
            about.push(format!("**stale**: {stale}"));
        }
        if only_fact.is_none() {
            let proposals = project.proposals().0.into_iter().filter(|p| p.target == Target::Fact(fact.id.clone()));
            for p in proposals {
                about.push(format!("open proposal `{}` by {}", p.id, p.author));
            }
        }
        writeln!(out, "{}.", about.join("; ")).ok();
        let mut listed = 0;
        for states in &fact.states {
            if who.as_ref().is_some_and(|w| &states.who != w) {
                continue;
            }
            listed += 1;
            let name = who_name(project, &states.who);
            match &step {
                Some((_, _, step)) => {
                    let cell = knowledge.cell(fact, &states.who, *step);
                    let now = match cell.change.and_then(|i| states.changes.get(i)) {
                        Some(change) => {
                            let since = match change.anchor() {
                                Some(Anchor::Start) => "from the start".to_owned(),
                                Some(Anchor::Scene(s)) => format!("since scene `{s}`"),
                                Some(Anchor::Event(e)) => format!("since event `{e}`"),
                                Some(Anchor::Date { at, calendar }) => match calendar {
                                    Some(cal) => format!("since date `{at}` ({cal})"),
                                    None => format!("since date `{at}`"),
                                },
                                None => String::new(),
                            };
                            format!("**{}**, {since}{}", change.state.key(), change_notes(change))
                        }
                        None => "**unaware** (no change yet)".to_owned(),
                    };
                    write!(out, "- `{}`{name}: {now}", states.who).ok();
                    if cell.unplaced > 0 {
                        write!(
                            out,
                            "; {} change{} can't be placed in reading order",
                            cell.unplaced,
                            plural(cell.unplaced)
                        ).ok();
                    }
                    out.push('\n');
                }
                None => {
                    let changes: Vec<String> = (states.changes.iter().enumerate())
                        .map(|(i, change)| {
                            let mut text = change_text(change);
                            if knowledge.change_step(&fact.id, &states.who, i).is_none() {
                                text.push_str(" [can't be placed in reading order]");
                            }
                            text
                        })
                        .collect();
                    let changes = if changes.is_empty() { "no changes".to_owned() } else { changes.join("; ") };
                    writeln!(out, "- `{}`{name}: {changes}", states.who).ok();
                }
            }
        }
        if listed == 0 {
            out.push_str("No character's states recorded.\n");
        }
        if only_fact.is_some() {
            out.push('\n');
            record_header(&mut out, &story, fact);
            write!(out, "\n{}", record_toml(fact)).ok();
        }
    }
    Ok(out)
}

/// " (Mara Voss)", " (the reader)", or nothing for an unknown id.
fn who_name(project: &Project, who: &str) -> String {
    if who == READER {
        return " (the reader)".into();
    }
    Slug::new(who).ok().and_then(|id| project.entity(&id)).map_or(String::new(), |e| format!(" ({})", e.meta().name))
}

/// "knows at scene `the-letter` (source: her mother's letter)".
fn change_text(change: &Change) -> String {
    let anchor = match change.anchor() {
        Some(Anchor::Start) => " from the start".to_owned(),
        Some(Anchor::Scene(scene)) => format!(" at scene `{scene}`"),
        Some(Anchor::Event(event)) => format!(" at event `{event}`"),
        Some(Anchor::Date { at, calendar }) => match calendar {
            Some(cal) => format!(" at date `{at}` ({cal})"),
            None => format!(" at date `{at}`"),
        },
        None => " (needs exactly one of from = \"start\", at_scene, at_event and at_date)".to_owned(),
    };
    format!("{}{anchor}{}", change.state.key(), change_notes(change))
}

/// " (belief: …; source: …; note: …)", if any.
fn change_notes(change: &Change) -> String {
    let notes: Vec<String> = [("belief", &change.belief), ("source", &change.source), ("note", &change.note)]
        .into_iter()
        .filter_map(|(key, value)| Some(format!("{key}: {}", one_line(value.as_deref()?))))
        .collect();
    if notes.is_empty() { String::new() } else { format!(" ({})", notes.join("; ")) }
}
