//! Write tools and tasks. The rules themselves (read-only manuscript,
//! provenance, proposals, validation against the types) are enforced by
//! `longhand_core::agent`; this layer checks the arguments, explains the
//! outcome and keeps track of what to commit.

use std::collections::BTreeMap;
use std::path::PathBuf;

use longhand_core::agent::{AnnotationInput, EntityInput, WriteOutcome};
use longhand_core::annotation::Kind;
use longhand_core::entity::{EntityType, FieldDef};
use longhand_core::record_suggestion::RecordSuggestion;
use longhand_core::story::RecordRef;
use longhand_core::text::paragraphs;
use longhand_core::{Error, Slug};
use serde_json::Value;

use crate::read::{find_entity, find_scene, kind_name, paragraph_of, relative, type_ids};
use crate::server::{Server, plural};
use crate::story;
use crate::tools::{Args, ToolResult};

pub fn upsert_entity(server: &mut Server, args: &Args) -> ToolResult {
    let kind = args.required_slug("type")?;
    let id = args.slug("id")?;
    let name = args.str("name")?.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
    let fields: BTreeMap<String, Value> =
        args.object("fields")?.map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    let changes = match args.array("changes")? {
        Some(items) => {
            let mut out = Vec::with_capacity(items.len());
            for (ix, item) in items.iter().enumerate() {
                let change: longhand_core::entity::FieldChange = serde_json::from_value(item.clone()).map_err(|e| {
                    format!(
                        "changes[{}] isn't valid: {e}. Each change needs `field`, `from` ({{at, calendar?}} | {{event}} | {{scene}}), `value`, and optional `until` and `note`.",
                        ix + 1
                    )
                })?;
                out.push(change);
            }
            Some(out)
        }
        None => None,
    };
    let prose = args.str("prose")?.map(str::to_owned);
    let note = args.str("note")?.unwrap_or_default().trim().to_owned();

    if server.project.entity_type(&kind).is_none() {
        return Err(format!(
            "there's no entity type `{kind}`; the types are: {}. To add a type, use upsert_entity_type.",
            type_ids(&server.project)
        ));
    }
    match &id {
        Some(id) if server.project.entity(id).is_none() && name.is_none() => {
            find_entity(&server.project, id)?;
        }
        None if name.is_none() => {
            return Err("to create an entity, give its `name`; to change one, give its `id`".into());
        }
        _ => {}
    }

    let current = id.as_ref().and_then(|id| server.project.entity(id)).cloned();
    let sources = story::sources_arg(&server.project, args, current.as_ref().map(|e| &e.meta().source_hashes))?;
    let before = own_proposals(server);
    let input = EntityInput { kind: kind.clone(), id, name, fields, changes, prose, sources: sources.clone(), note };
    let outcome = server.project.agent_upsert_entity(&server.agent, input).map_err(refused)?;
    let sources_only = match (&outcome, &current) {
        (WriteOutcome::Updated { id, .. }, Some(old)) => {
            server.project.entity(id).is_some_and(|new| story::same_entity_but_hashes(old, new))
        }
        _ => false,
    };
    let record = RecordRef::Entity(outcome_id(&outcome).clone());
    let proposed = matches!(outcome, WriteOutcome::Proposed { .. });
    let mut text = report(server, outcome, &kind.to_string(), before, sources_only);
    text.push_str(&story::sources_note(&server.project, &record, &sources, proposed));
    Ok(text)
}

/// The id a write was about.
pub(crate) fn outcome_id(outcome: &WriteOutcome) -> &Slug {
    match outcome {
        WriteOutcome::Created { id, .. }
        | WriteOutcome::Updated { id, .. }
        | WriteOutcome::Proposed { id, .. }
        | WriteOutcome::Unchanged { id } => id,
    }
}

pub fn upsert_entity_type(server: &mut Server, args: &Args) -> ToolResult {
    use longhand_core::entity::builtins;

    let id = args.required_slug("id")?;
    let existing = server.project.entity_type(&id).cloned();
    let builtin = builtins::builtin_type(&id);
    let parent = match args.str("parent")? {
        Some(raw) if raw.trim().is_empty() => None,
        Some(raw) => Some(Slug::new(raw.trim()).map_err(|e| format!("invalid `parent`: {e}"))?),
        None => existing.as_ref().and_then(|t| t.parent.clone()),
    };
    if existing.is_none() {
        let Some(parent_id) = &parent else {
            return Err(format!(
                "cannot create top-level type `{id}`; top-level Codex types are built in ({}). \
                 Provide `parent` to create a subtype under an existing type.",
                builtins::BUILTIN_IDS.join(", ")
            ));
        };
        if server.project.entity_type(parent_id).is_none() {
            return Err(format!(
                "parent type `{parent_id}` does not exist; existing types are: {}",
                type_ids(&server.project)
            ));
        }
    }
    let name = if let Some(b) = builtin {
        b.name.clone()
    } else {
        match (args.str("name")?.map(str::trim).filter(|n| !n.is_empty()), &existing) {
            (Some(name), _) => name.to_owned(),
            (None, Some(ty)) => ty.name.clone(),
            (None, None) => return Err(format!("to create the subtype `{id}`, give its `name`")),
        }
    };
    let plural = if let Some(b) = builtin {
        b.plural.clone()
    } else {
        match (args.slug("plural")?, &existing) {
            (Some(plural), _) => plural,
            (None, Some(ty)) => ty.plural.clone(),
            (None, None) => Slug::new(english_plural(id.as_str())).map_err(|e| format!("give a `plural`: {e}"))?,
        }
    };
    let parent = if builtin.is_some() { None } else { parent };
    let icon = match args.str("icon")? {
        Some(icon) => Some(icon.trim().to_owned()).filter(|i| !i.is_empty()),
        None => existing.as_ref().and_then(|t| t.icon.clone()),
    };
    let hidden_fields = match args.array("hidden_fields")? {
        Some(items) => items
            .iter()
            .map(|v| v.as_str().map(|s| s.trim().to_owned()).ok_or_else(|| "each entry in `hidden_fields` must be a string".to_owned()))
            .collect::<Result<Vec<_>, _>>()?,
        None => existing.as_ref().map(|t| t.hidden_fields.clone()).unwrap_or_default(),
    };
    let shown_fields = match args.array("shown_fields")? {
        Some(items) => items
            .iter()
            .map(|v| v.as_str().map(|s| s.trim().to_owned()).ok_or_else(|| "each entry in `shown_fields` must be a string".to_owned()))
            .collect::<Result<Vec<_>, _>>()?,
        None => existing.as_ref().map(|t| t.shown_fields.clone()).unwrap_or_default(),
    };
    let items = args.array("fields")?.ok_or("`fields` is required: the type's complete list of custom fields")?;
    let mut fields = Vec::new();
    for (ix, item) in items.iter().enumerate() {
        let mut field: FieldDef = serde_json::from_value(item.clone())
            .map_err(|e| format!("field {} isn't valid: {e}. A field has `key` and `kind`, and may have name, options, help, to, multiple, min and max.", ix + 1))?;
        if let Some(unknown) = field.extra.keys().next() {
            return Err(format!(
                "field `{}` has an unknown key `{unknown}`; a field may have key, kind, name, options, help, to, multiple, min and max",
                field.key
            ));
        }
        if let Some(b) = builtin
            && let Some(builtin_field) = b.fields.iter().find(|f| f.key == field.key)
        {
            if field.kind != builtin_field.kind {
                return Err(format!(
                    "built-in field `{}` on `{id}` has kind `{:?}`, not `{:?}`; built-in fields cannot be redefined (use `hidden_fields` to hide it)",
                    field.key, builtin_field.kind, field.kind
                ));
            }
            // Built-in fields are preserved automatically by merge_builtin_type.
            continue;
        }
        // Keys only the writer's tools know about survive the agent's rewrite.
        if let Some(old) = existing.as_ref().and_then(|t| t.fields.iter().find(|f| f.key == field.key)) {
            field.extra = old.extra.clone();
        }
        if let Some(metadata) = item.get("metadata").and_then(Value::as_bool) {
            field.metadata = metadata;
        }
        fields.push(field);
    }
    let note = args.str("note")?.unwrap_or_default().trim().to_owned();
    let no_auto_link = args
        .raw()
        .get("no_auto_link")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| existing.as_ref().is_some_and(|t| t.no_auto_link));
    let show_when_empty = match args.raw().get("show_when_empty") {
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::Null) => None,
        _ => existing.as_ref().and_then(|t| t.show_when_empty),
    };
    let ty = EntityType {
        id: Some(id.clone()),
        name,
        plural,
        icon,
        parent,
        hidden_fields,
        shown_fields,
        no_auto_link,
        show_when_empty,
        fields,
        extra: existing.as_ref().map(|t| t.extra.clone()).unwrap_or_default(),
    };

    let before = own_proposals(server);
    let outcome = server.project.agent_upsert_entity_type(&server.agent, &id, ty, &note).map_err(refused)?;
    Ok(report(server, outcome, "entity type", before, false))
}

/// Explain a write's outcome to the model and note it for the commit.
/// `sources_only`: an update that changed only the record's source hashes.
pub(crate) fn report(
    server: &mut Server,
    outcome: WriteOutcome,
    what: &str,
    before: Vec<(String, PathBuf)>,
    sources_only: bool,
) -> String {
    let mut paths = outcome.paths();
    // Proposing again may replace the agent's earlier proposal;
    // a write that takes its changes back withdraws it.
    let withdrawn: Vec<(String, PathBuf)> =
        before.into_iter().filter(|(id, _)| server.project.record_suggestion(id)
            .is_ok_and(|p| p.status == longhand_core::record_suggestion::Decision::Rejected)).collect();
    paths.extend(withdrawn.iter().map(|(_, path)| path.clone()));
    let shown = |path: &PathBuf| relative(&server.project, path);
    let (mut text, change) = match &outcome {
        WriteOutcome::Created { id, path } => (
            format!("Created {what} `{id}` ({}), with provenance `agent`.", shown(path)),
            Some(format!("Created {what} {id}")),
        ),
        WriteOutcome::Updated { id, path } if sources_only => (
            format!("Updated the sources of {what} `{id}` ({}); nothing else changed.", shown(path)),
            Some(format!("Updated the sources of {what} {id}")),
        ),
        WriteOutcome::Updated { id, path } => {
            (format!("Updated {what} `{id}` ({}).", shown(path)), Some(format!("Updated {what} {id}")))
        }
        WriteOutcome::Proposed { id, proposal, path } => (
            format!(
                "{what} `{id}` is the writer's (written or reviewed by them), so it wasn't changed: your change \
                 was saved as proposal `{proposal}` ({}) for the writer to accept or reject. Proposing again \
                 replaces it; list_proposals shows yours.",
                shown(path)
            ),
            Some(format!("Proposed a change to {what} {id} ({proposal})")),
        ),
        WriteOutcome::Unchanged { id } => (format!("No change: {what} `{id}` already says that."), None),
    };
    if !matches!(outcome, WriteOutcome::Proposed { .. }) {
        for (proposal, _) in &withdrawn {
            text.push_str(&format!(
                " Your open proposal `{proposal}` for it was withdrawn: it no longer changes anything the writer wrote."
            ));
        }
    }
    let change = change.or_else(|| {
        let (proposal, _) = withdrawn.first()?;
        Some(format!("Withdrew proposal {proposal} for {what} {}", outcome_id(&outcome)))
    });
    if let Some(change) = change {
        server.record_write(paths, change);
    }
    text
}

/// The agent's open proposals, by id with their files, before a write.
pub(crate) fn own_proposals(server: &Server) -> Vec<(String, PathBuf)> {
    let me = server.agent.author();
    server.project.proposals().0.into_iter().filter(|p| p.author == me).map(|p| (p.id.clone(), RecordSuggestion::file_path(&p.id))).collect()
}

pub fn add_annotation(server: &mut Server, args: &Args) -> ToolResult {
    let scene = args.required_slug("scene")?;
    let kind = match args.required_str("kind")?.trim() {
        "comment" => Kind::Comment,
        "suggestion" => Kind::Suggestion,
        "link" => Kind::Link,
        "no-link" | "nolink" | "no_link" => Kind::NoLink,
        other => return Err(format!("`kind` must be comment, suggestion, link or no-link, not `{other}`")),
    };
    let quote = args.str("quote")?.unwrap_or_default().to_owned();
    let body = args.str("body")?.unwrap_or_default().trim().to_owned();
    let replacement = args.str("replacement")?.map(str::to_owned);
    let target = args.slug("target")?;
    let field = args.str("field")?.map(|f| f.trim().to_owned()).filter(|f| !f.is_empty());
    let field_value = args.str("field_value")?.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let reply_to = args.str("reply_to")?.map(|r| r.trim().to_owned()).filter(|r| !r.is_empty());
    let paragraph = args.positive("paragraph")?;
    let occurrence = args.positive("occurrence")?;
    find_scene(&server.project, &scene)?;

    if reply_to.is_some() {
        if kind != Kind::Comment {
            return Err("a reply (`reply_to`) is a comment: use kind `comment`".into());
        }
        if !quote.is_empty() {
            return Err("a reply shares its thread's place: give `reply_to` and `body`, without `quote`".into());
        }
    } else if quote.is_empty() {
        return Err("`quote` is required: the exact text from the scene's prose that the annotation is about".into());
    }
    match kind {
        Kind::Comment if body.is_empty() => return Err("a comment needs a `body`".into()),
        Kind::Suggestion if replacement.is_none() => {
            return Err("a suggestion needs a `replacement`: the text to put in place of the quote".into());
        }
        Kind::Link if target.is_none() => return Err("a link needs a `target`: the id of the entity".into()),
        Kind::Comment | Kind::Suggestion | Kind::Link | Kind::NoLink | Kind::Revision
        | Kind::NextTime | Kind::Cut | Kind::SceneVersion | Kind::ReaderHighlight
        | Kind::Todo | Kind::Provisional | Kind::Other(_) => {}
    }
    if let Some(target) = &target {
        find_entity(&server.project, target)?;
    }

    let label = kind_name(&kind).to_owned();
    let input = AnnotationInput {
        scene: scene.clone(),
        kind,
        quote,
        paragraph,
        occurrence,
        body,
        replacement,
        target,
        field,
        field_value,
        reply_to: reply_to.clone(),
    };
    let (id, path) = server.project.agent_add_annotation(&server.agent, input).map_err(refused)?;

    let mut text = match &reply_to {
        Some(parent) => format!("Replied to `{parent}` on scene `{scene}` with comment `{id}`"),
        None => format!("Added {label} `{id}` on scene `{scene}`"),
    };
    if let Some(prose) = server.project.scene(&scene).map(|s| s.prose().to_owned())
        && let Some(range) = server.project.annotations(&scene).range(&id)
    {
        text.push_str(&format!(", paragraph {}", paragraph_of(&paragraphs(&prose), &range)));
    }
    text.push('.');
    server.record_write([path], format!("Added a {label} on scene {scene}"));
    Ok(text)
}

pub fn resolve_annotation(server: &mut Server, args: &Args) -> ToolResult {
    let scene = args.required_slug("scene")?;
    let id = args.required_str("id")?.trim().to_owned();
    find_scene(&server.project, &scene)?;
    let annotations = server.project.annotations(&scene);
    let annotation = annotations
        .get(&id)
        .ok_or_else(|| format!("there's no annotation `{id}` on scene `{scene}`; list_annotations shows them"))?;
    let kind = annotation.kind.clone();
    let path = server.project.agent_resolve_annotation(&server.agent, &scene, &id).map_err(refused)?;
    let (text, change) = match kind {
        Kind::Suggestion => (format!("Withdrew suggestion `{id}` on scene `{scene}`."), format!("Withdrew a suggestion on scene {scene}")),
        other @ (Kind::Comment | Kind::Link | Kind::NoLink | Kind::Revision
        | Kind::NextTime | Kind::Cut | Kind::SceneVersion | Kind::ReaderHighlight
        | Kind::Todo | Kind::Provisional | Kind::Other(_)) => {
            let label = kind_name(&other).to_owned();
            (format!("Resolved {label} `{id}` on scene `{scene}`."), format!("Resolved a {label} on scene {scene}"))
        }
    };
    server.record_write([path], change);
    Ok(text)
}

pub fn begin_task(server: &mut Server, args: &Args) -> ToolResult {
    let title = one_line_title(args.required_str("title")?);
    if title.is_empty() {
        return Err("`title` is empty".into());
    }
    if let Some(current) = &server.agent.task {
        return Err(format!("task \"{current}\" is still in progress; call end_task first, then begin the next one"));
    }
    let mut notes = Vec::new();
    // Writes made before, outside a task, get their own commit.
    match server.commit_work(None) {
        Ok(outcome) => {
            if outcome.commit.is_some() {
                notes.push("Your earlier writes outside a task were committed on their own.".to_owned());
            }
            match server.commit_writer(&format!("Before agent task: {title}")) {
                Ok(outcome) if outcome.commit.is_some() => {
                    notes.push("The writer's outstanding changes were committed first.".to_owned());
                }
                Ok(_) => {}
                Err(e) => notes.push(format!("The writer's changes couldn't be committed first: {e}.")),
            }
        }
        // The writer's commit takes everything outstanding, so it would take
        // the agent's writes too, as the writer's.
        Err(e) => notes.push(format!(
            "Your earlier writes couldn't be committed ({e}); they'll go with this task. \
             The writer's changes weren't committed first."
        )),
    }
    server.agent.task = Some(title.clone());
    let mut text = format!("Started task \"{title}\". Everything you write until end_task is committed together, as you.");
    for note in notes {
        text.push(' ');
        text.push_str(&note);
    }
    Ok(text)
}

pub fn end_task(server: &mut Server) -> ToolResult {
    let Some(title) = server.agent.task.clone() else {
        return Err("no task in progress; begin_task starts one".into());
    };
    let changes = server.work.changes.clone();
    let outcome = server
        .commit_work(Some(&title))
        .map_err(|e| format!("couldn't commit the task: {e}. The task is still in progress; try end_task again."))?;
    server.agent.task = None;
    let mut text = match &outcome.commit {
        Some(commit) => {
            let n = changes.len();
            let mut text = format!(
                "Ended task \"{title}\": committed {n} change{} as {}:\n",
                plural(n),
                commit.get(..10).unwrap_or(commit)
            );
            for change in &changes {
                text.push_str(&format!("- {change}\n"));
            }
            text
        }
        None => format!("Ended task \"{title}\". You changed nothing, so there was nothing to commit.\n"),
    };
    if !outcome.held_back.is_empty() {
        let files: Vec<&str> = outcome.held_back.iter().map(|h| h.path.as_str()).collect();
        text.push_str(&format!("Not committed (over the project's size limits): {}.\n", files.join(", ")));
    }
    Ok(text)
}

/// A refused write: what core said, and that nothing was written.
pub(crate) fn refused(error: Error) -> String {
    match error {
        Error::Invalid(message) => format!("{message}. Nothing was written."),
        Error::ChangedOnDisk(path) => format!(
            "{} changed on disk while you were working; read it again and retry. Nothing was written.",
            path.display()
        ),
        other @ (Error::Io { .. }
        | Error::Parse { .. }
        | Error::Serialize { .. }
        | Error::InvalidSlug(_)
        | Error::NotAProject(_)
        | Error::AlreadyExists(_)
        | Error::Vcs(_)
        | Error::Image { .. }) => format!("{other}. Nothing was written."),
    }
}

fn one_line_title(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A naive English plural, for a new type's folder: `city` → `cities`,
/// `class` → `classes`, `ship` → `ships`.
fn english_plural(word: &str) -> String {
    let consonant_y = word
        .strip_suffix('y')
        .filter(|stem| stem.chars().next_back().is_some_and(|c| c.is_ascii_alphabetic() && !"aeiou".contains(c)));
    if let Some(stem) = consonant_y {
        format!("{stem}ies")
    } else if ["s", "x", "ch", "sh"].iter().any(|end| word.ends_with(end)) {
        format!("{word}es")
    } else {
        format!("{word}s")
    }
}
