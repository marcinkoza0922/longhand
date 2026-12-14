//! The tools: their definitions (what the model reads to learn the rules)
//! and dispatch. Read tools live in `read.rs` and `search.rs`, write tools
//! and tasks in `write.rs`.

use std::panic::AssertUnwindSafe;

use longhand_core::Slug;
use serde_json::{Map, Value, json};

use crate::server::Server;
use crate::{log, read, search, story, write};

/// A tool's text for the model; `Err` is a tool error (`isError`), with a
/// message saying what to do instead.
pub type ToolResult = Result<String, String>;

struct Tool {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    read_only: bool,
    /// The `properties` of the input schema.
    properties: fn() -> Value,
    required: &'static [&'static str],
    run: fn(&mut Server, &Args) -> ToolResult,
}

/// The time format, for descriptions.
macro_rules! time_doc {
    () => {
        "A time is a date string, or an object. A date is \"1182\" (a year), \"1182-03\" (a month), \
        \"1182-03-14\" (a day) or \"1182-03-14T18:00\" (a time of day; seconds optional) and means that whole \
        unit; a string is short for {\"at\": <date>}. Or {\"from\": \"1182-03\", \"to\": \"1182-05\"}: from the \
        start of `from` to the end of `to`, for a fuzzy time (\"spring of 1182\"). Or {\"after\": {\"event\": \
        \"the-wedding\", \"offset\": \"2d\"}}, or `before`, with `scene` instead of `event` if need be: that \
        event's or scene's time moved by the offset, keeping its length (units w, d, h, m, s, as in \"1d 6h\"; \
        leave out `offset` for the same time). Dates are in the project's default calendar unless you add \
        \"calendar\": \"<id>\"; months and days count from 1 in it (get_timeline lists the calendars and their \
        months). Years may be 0 or negative. Add \"label\": \"the summer of 1157\" for words to show instead of \
        the dates."
    };
}

/// How the story upserts merge, for descriptions.
macro_rules! merge_doc {
    () => {
        "Values merge: a key given replaces that value, null removes it, keys left out stay as they are; a list \
        is replaced whole, so give the complete list."
    };
}

/// Provenance and sources for the story upserts, for descriptions.
macro_rules! provenance_doc {
    () => {
        "A new record, or one with provenance `agent`, is written with provenance `agent`. One the writer wrote \
        or reviewed (`human`, `confirmed`) is not changed: your change becomes a proposal the writer accepts or \
        rejects (writes in a row build on your open proposal for it); say why in `note`, citing the scene. \
        Pass the scenes you based the write on as `sources`. A write with only `id` and `sources` marks the \
        record up to date and is written directly, even to the writer's records."
    };
}

const TOOLS: &[Tool] = &[
    Tool {
        name: "project_info",
        title: "Project overview",
        description: "Overview of the Longhand novel project: title, author, size of the manuscript and the story \
            bible, the word goals and recent writing (words today, streak, pace), the story records (events, facts, threads) and how many are stale, open annotations and \
            proposals, your agent name and current task, and files that couldn't be read. Start here. The rules \
            (see AGENTS.md in the project): manuscript prose is read-only; records with provenance `human` or \
            `confirmed` only get proposals; group writes in begin_task/end_task.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| read::project_info(s),
    },
    Tool {
        name: "list_structure",
        title: "List chapters and scenes",
        description: "The manuscript's chapters and scenes in reading order, with each scene's id, title, status, \
            word count, POV and synopsis, and scenes not placed in any chapter. Use scene ids with read_scene.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| read::list_structure(s),
    },
    Tool {
        name: "read_scene",
        title: "Read a scene",
        description: "A scene's metadata (TOML), where it sits in the manuscript, the entities it mentions, and its \
            prose (Markdown). With `numbered`, each paragraph (a run of non-blank lines) is prefixed `[n]`, \
            numbered from 1: use these numbers as `paragraph` in add_annotation. The prose is read-only: to \
            comment on it or propose different wording, use add_annotation.",
        read_only: true,
        properties: || {
            json!({
                "scene": { "type": "string", "description": "The scene's id, e.g. `dockside` (from list_structure)." },
                "numbered": { "type": "boolean", "description": "Prefix each paragraph with `[n]`. Default false." },
            })
        },
        required: &["scene"],
        run: read::read_scene,
    },
    Tool {
        name: "list_entity_types",
        title: "List entity types",
        description: "The story bible's entity types (character, location, …) as TOML: name, `plural` (the folder \
            under bible/ for its sheets) and the fields each type's sheets have, with their kinds (text, longtext, \
            number, enum with `options`, list, ref with `to` and `multiple`, date), plus how many sheets each has.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| read::list_entity_types(s),
    },
    Tool {
        name: "list_entities",
        title: "List entities",
        description: "Entities in the story bible, grouped by type: id, name, aliases, provenance, summary, and \
            whether it is stale (a scene it was based on changed since; see list_stale). Provenance `agent` means \
            unreviewed agent work you may overwrite; `human` and `confirmed` records only get proposals.",
        read_only: true,
        properties: || {
            json!({ "type": { "type": "string", "description": "Only entities of this type id, e.g. `character`." } })
        },
        required: &[],
        run: read::list_entities,
    },
    Tool {
        name: "read_entity",
        title: "Read an entity sheet",
        description: "An entity sheet: its frontmatter fields (TOML), its prose, its provenance and what you may do \
            with it, whether it is stale (and which scenes changed), open proposals for it, and the field \
            definitions of its type (the keys and values upsert_entity accepts).",
        read_only: true,
        properties: || json!({ "id": { "type": "string", "description": "The entity's id, e.g. `mara-voss`." } }),
        required: &["id"],
        run: read::read_entity,
    },
    Tool {
        name: "search",
        title: "Search the project",
        description: "Case-insensitive full-text search of scenes (title, synopsis, prose) and entity sheets (name, \
            aliases, fields, prose). Returns where each match is (scene or entity, paragraph number or field) \
            with a snippet. Matches the phrase first, then all its words in any order, then words spelled \
            approximately. Curly and straight quotes match each other; Markdown emphasis is ignored.",
        read_only: true,
        properties: || {
            json!({
                "query": { "type": "string", "description": "Words or a phrase to find." },
                "in": { "type": "string", "enum": ["all", "scenes", "entities"], "description": "Where to search. Default `all`." },
                "limit": { "type": "integer", "minimum": 1, "description": "Most results to return. Default 30." },
            })
        },
        required: &["query"],
        run: search::search,
    },
    Tool {
        name: "list_mentions",
        title: "List entity mentions",
        description: "Where entities are mentioned in the manuscript, by name or alias (and manual links). Give \
            `scene` for the entities a scene mentions, with counts, or `entity` for the scenes that mention it, \
            in reading order. Mentions rely on names and aliases, so add every name the text uses to `aliases`.",
        read_only: true,
        properties: || {
            json!({
                "scene": { "type": "string", "description": "A scene id." },
                "entity": { "type": "string", "description": "An entity id." },
            })
        },
        required: &[],
        run: read::list_mentions,
    },
    Tool {
        name: "list_annotations",
        title: "List annotations",
        description: "Annotations on a scene: comments (with their replies), suggestions, links and no-links, with \
            id, author (`human` is the writer, `harper` the grammar checker, `agent:<name>` an agent), status, \
            paragraph and quoted text. Orphans are annotations whose text was removed. Without `scene`, open \
            annotations across all scenes in reading order.",
        read_only: true,
        properties: || {
            json!({
                "scene": { "type": "string", "description": "A scene id. Omit for all scenes." },
                "include_closed": { "type": "boolean", "description": "Include resolved, applied and rejected ones. Default false." },
            })
        },
        required: &[],
        run: read::list_annotations,
    },
    Tool {
        name: "get_timeline",
        title: "Read the timeline",
        description: concat!(
            "The story's events and scenes in story order (when they happen), or in reading order with `order: \
            \"reading\"`. Each item has its date as displayed (in the default calendar) and as stored (the `time` \
            you would pass to upsert_event), id, title, participants (events) or POV (scenes), threads, the \
            scenes depicting it, provenance and whether it is stale. A scene without a time of its own takes \
            the span of the events it depicts. Then undated items, times that didn't resolve and why, and the \
            calendars with their months (`calendars: true` shows each in full, as TOML). `thread` and `who` \
            narrow the list; `id` shows one event in full, as TOML, with its open proposals. ",
            time_doc!()
        ),
        read_only: true,
        properties: || {
            json!({
                "order": { "type": "string", "enum": ["story", "reading"], "description": "Story order (default) or reading order." },
                "thread": { "type": "string", "description": "Only the events and scenes of this thread id." },
                "who": { "type": "string", "description": "Only events with this entity among their participants, and scenes with it as POV." },
                "id": { "type": "string", "description": "One event's id, to show it in full." },
                "calendars": { "type": "boolean", "description": "Show every calendar in full, as TOML. Default false." },
            })
        },
        required: &[],
        run: story::get_timeline,
    },
    Tool {
        name: "get_knowledge",
        title: "Read who knows what",
        description: "The knowledge tracker: facts (a statement, whether it is true, provenance, staleness) and, for \
            each character (an entity id, or `@reader` for the reader), how their relation to the fact changes \
            through the story: unaware, suspects, knows, believes_false (believes something else, given as \
            `belief`) or forgot, from the start, at a scene or at an event. Before their first change a \
            character is unaware. `at_scene` gives instead everyone's state as of that scene, in reading order. \
            `fact` narrows to one fact, shown in full as TOML; `who` to one character.",
        read_only: true,
        properties: || {
            json!({
                "fact": { "type": "string", "description": "One fact's id, to show it in full." },
                "who": { "type": "string", "description": "Only this character's states: an entity id, or \"@reader\"." },
                "at_scene": { "type": "string", "description": "A scene id: everyone's state as of that scene (reading order)." },
            })
        },
        required: &[],
        run: story::get_knowledge,
    },
    Tool {
        name: "get_threads",
        title: "Read the plot threads",
        description: "The plot threads (main plot, subplots, character arcs): title, kind, color, summary, \
            provenance, staleness, and their member events in order, each with its date and the scenes that \
            depict it; then the `leads_to` links that cross from one thread to another, and events in no thread. \
            An event is a member of a thread if the thread lists it in `events` or the event names the thread in \
            its own `threads`; listed ones come first, in their order, then the others in story order. `id` shows \
            one thread in full, as TOML, with its scenes and open proposals.",
        read_only: true,
        properties: || json!({ "id": { "type": "string", "description": "One thread's id, to show it in full." } }),
        required: &[],
        run: story::get_threads,
    },
    Tool {
        name: "list_stale",
        title: "List stale records",
        description: "Records (entities, events, facts, threads) that are stale: a scene they were based on (their \
            `sources`) has changed since, or was deleted. Grouped by scene, so you can re-read each scene once \
            (read_scene), check every record listed under it, and update each with that scene in `sources`: \
            with whatever the scene now says changed, or with only `id` and `sources` if the record is still \
            right, which marks it up to date (written directly, even on the writer's records).",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| story::list_stale(s),
    },
    Tool {
        name: "upsert_entity",
        title: "Create or update an entity",
        description: "Create an entity sheet, or change one. Fields are merged: a key given replaces that field, \
            null removes it, keys not given stay; `prose` replaces the sheet's prose only if given. Fields must \
            fit the type (see read_entity or list_entity_types): only the type's keys, `enum` values from its \
            options, `ref` values that are ids of existing entities (of the type in `to`; a list if `multiple`), \
            numbers for `number`, lists of strings for `list` (such as `aliases`), a string like \"1182-03-14\" \
            for `date`. A new entity, or one with provenance `agent`, is written with provenance `agent`. An \
            entity the writer wrote or reviewed (`human`, `confirmed`) is not changed: your change becomes a \
            proposal the writer reviews, replacing your earlier proposal for it; say why in `note`. Pass the \
            scenes you based the write on as `sources`; a write with only `id` and `sources` marks the entity up \
            to date and is written directly, even to the writer's. Never invent facts the manuscript doesn't \
            support.",
        read_only: false,
        properties: || {
            json!({
                "type": { "type": "string", "description": "The entity type id, e.g. `character`." },
                "id": { "type": "string", "description": "The entity's id, to change an existing one. Omit to create: the id is made from the name." },
                "name": { "type": "string", "description": "The entity's name. Required when creating." },
                "fields": { "type": "object", "additionalProperties": true, "description": "Type fields to set, by key, e.g. {\"aliases\": [\"Mara\", \"Miss Voss\"], \"role\": \"protagonist\"}. null removes a field." },
                "prose": { "type": "string", "description": "The sheet's free Markdown prose: description, history, notes. Replaces the current prose." },
                "sources": story::sources_schema(),
                "note": { "type": "string", "description": "Why you made the change, citing the scene. Shown to the writer with a proposal." },
            })
        },
        required: &["type"],
        run: write::upsert_entity,
    },
    Tool {
        name: "upsert_entity_type",
        title: "Create or change an entity type",
        description: "Create an entity type (a template for entity sheets), or propose a change to an existing one; \
            types are the writer's, so changing one is always a proposal. Give the complete list of fields: for an \
            existing type, start from list_entity_types, since fields left out are removed in the proposal. Field \
            kinds: text, longtext, number, enum (with `options`), list, ref (optional `to`: the type it points \
            to; `multiple` for a list of ids), date. Check that no existing type already fits.",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "The type id, a singular slug, e.g. `ship`." },
                "name": { "type": "string", "description": "Display name, e.g. \"Ship\". Required when creating." },
                "plural": { "type": "string", "description": "The folder under bible/ for its sheets, e.g. `ships`. Defaults to the existing one, or the id made plural." },
                "icon": { "type": "string", "description": "Optional icon name." },
                "fields": {
                    "type": "array",
                    "description": "The type's fields, in order.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "key": { "type": "string", "description": "Field key, lowercase with underscores, e.g. `home_port`." },
                            "kind": { "type": "string", "enum": ["text", "longtext", "number", "enum", "list", "ref", "date"] },
                            "options": { "type": "array", "items": { "type": "string" }, "description": "For enum: the allowed values." },
                            "help": { "type": "string", "description": "What the field is for." },
                            "to": { "type": "string", "description": "For ref: the entity type it must point to." },
                            "multiple": { "type": "boolean", "description": "For ref: a list of ids." },
                        },
                        "required": ["key", "kind"],
                        "additionalProperties": false,
                    },
                },
                "note": { "type": "string", "description": "Why; shown to the writer with a proposal." },
            })
        },
        required: &["id", "fields"],
        run: write::upsert_entity_type,
    },
    Tool {
        name: "upsert_event",
        title: "Create or update an event",
        description: concat!(
            "Create an event on the story's timeline, or change one. An event is something that happens in the \
            story, on the page or off it (a birth, a meeting, a battle years before the book opens). Omit `id` to \
            create (the id is made from the title; refused, naming its id, if an event with that title exists). \
            Keys: `title`; `time`; `summary`; `participants` (entity ids); `location` (an entity id); `threads` \
            (thread ids: the event joins those threads); `depicted_in` (ids of the scenes that show the event on \
            the page; a scene with no time of its own is dated by the events it depicts); `leads_to` (ids of \
            the events it causes, in any thread). ",
            merge_doc!(),
            " References must exist (get_timeline, list_entities, list_structure, get_threads list them). ",
            time_doc!(),
            " ",
            provenance_doc!()
        ),
        read_only: false,
        properties: story::event_properties,
        required: &[],
        run: story::upsert_event,
    },
    Tool {
        name: "upsert_fact",
        title: "Create or update a fact (who knows what)",
        description: concat!(
            "Create a fact for the knowledge tracker, or change one: a statement (a secret, a rumour, a lie) and \
            how each character's relation to it changes through the story. Omit `id` to create (the id is made \
            from the statement). `truth` is false for something untrue that characters may believe. `states` \
            maps a character's entity id (or \"@reader\", the reader, for dramatic irony) to that character's \
            complete list of changes in story order: it replaces their list, characters not given stay, null \
            removes one. A change is an object: `state` (unaware, suspects, knows, believes_false, forgot), \
            exactly one anchor (`from`: \"start\"; `at_scene`: a scene id, from that scene on; or `at_event`: \
            an event id), and optionally `belief` (what they believe instead, or suspect), `source` (who or what \
            they learned it from: an entity id, or words) and `note`. Before a character's first change they \
            are unaware. Example: {\"states\": {\"mara-voss\": [{\"state\": \"unaware\", \"from\": \"start\"}, \
            {\"state\": \"knows\", \"at_scene\": \"the-letter\", \"source\": \"her mother's letter\"}]}}. ",
            merge_doc!(),
            " ",
            provenance_doc!()
        ),
        read_only: false,
        properties: story::fact_properties,
        required: &[],
        run: story::upsert_fact,
    },
    Tool {
        name: "upsert_thread",
        title: "Create or update a plot thread",
        description: concat!(
            "Create a plot thread (the main plot, a subplot, a character arc), or change one. Omit `id` to create \
            (the id is made from the title). Keys: `title`; `kind` (main, subplot or arc; default subplot); \
            `color` (thread-1 … thread-8; a new thread gets the first one no thread has); `summary`; `events` \
            (event ids in the thread's order). An event also joins a thread by naming it in its own `threads` \
            (upsert_event), without a change here; `events` gives the order: listed ones first, then other \
            members in story order. ",
            merge_doc!(),
            " ",
            provenance_doc!()
        ),
        read_only: false,
        properties: story::thread_properties,
        required: &[],
        run: story::upsert_thread,
    },
    Tool {
        name: "add_annotation",
        title: "Annotate a scene",
        description: "Add an annotation to a scene's prose, the only way to act on the manuscript: a `comment` (a \
            margin note or question for the writer), a `suggestion` (replacement text the writer can apply or \
            reject), a `link` (this text refers to entity `target`) or a `no-link` (this text is not the entity \
            its name matches). `quote` is the exact text from the prose as read_scene shows it (Markdown \
            included), as short as makes it clear; if it occurs more than once, give `paragraph` (from \
            read_scene with `numbered`) and/or `occurrence` (1-based). To reply to a comment, give `reply_to` \
            with its id and a `body`, and no quote. Check list_annotations first so you don't repeat one.",
        read_only: false,
        properties: || {
            json!({
                "scene": { "type": "string", "description": "The scene id." },
                "kind": { "type": "string", "enum": ["comment", "suggestion", "link", "no-link"] },
                "quote": { "type": "string", "description": "Exact text from the scene's prose." },
                "paragraph": { "type": "integer", "minimum": 1, "description": "The paragraph the quote is in (1-based)." },
                "occurrence": { "type": "integer", "minimum": 1, "description": "Which occurrence of the quote (within `paragraph`, if given), 1-based." },
                "body": { "type": "string", "description": "The comment, or the reason for a suggestion." },
                "replacement": { "type": "string", "description": "For a suggestion: the text to put in place of the quote." },
                "target": { "type": "string", "description": "For a link: the entity id." },
                "reply_to": { "type": "string", "description": "For a reply: the id of the comment that starts the thread." },
            })
        },
        required: &["scene", "kind"],
        run: write::add_annotation,
    },
    Tool {
        name: "resolve_annotation",
        title: "Resolve your annotation",
        description: "Close one of your own annotations: a comment (and its thread) becomes resolved, a suggestion \
            is withdrawn. Annotations by the writer or anyone else can't be resolved by you.",
        read_only: false,
        properties: || {
            json!({
                "scene": { "type": "string", "description": "The scene id." },
                "id": { "type": "string", "description": "The annotation id (from list_annotations)." },
            })
        },
        required: &["scene", "id"],
        run: write::resolve_annotation,
    },
    Tool {
        name: "list_proposals",
        title: "List proposals",
        description: "Open proposals: changes agents proposed to records the writer wrote or reviewed, waiting for \
            the writer to accept or reject them. Yours by default; `all` for every agent's. Give `id` to see one \
            in full, with the proposed file.",
        read_only: true,
        properties: || {
            json!({
                "all": { "type": "boolean", "description": "Every agent's proposals, not just yours. Default false." },
                "id": { "type": "string", "description": "One proposal's id, to show it in full." },
            })
        },
        required: &[],
        run: read::list_proposals,
    },
    Tool {
        name: "begin_task",
        title: "Begin a task",
        description: "Start a task: a batch of related changes (\"Bible pass over chapter 3\") that becomes one git \
            commit, authored by you, when you call end_task. The writer's outstanding changes are committed \
            first, so the task's commit holds only yours and can be undone as a whole. Call it before writing; \
            one task at a time.",
        read_only: false,
        properties: || {
            json!({ "title": { "type": "string", "description": "A short title in the imperative or past tense, e.g. \"Build the bible for chapter 1\"." } })
        },
        required: &["title"],
        run: write::begin_task,
    },
    Tool {
        name: "end_task",
        title: "End the task",
        description: "Finish the current task: commit the files you wrote during it, with the task's title as the \
            commit message and a list of what changed. Writes made outside a task are committed after two \
            minutes without writes, and when the session ends.",
        read_only: false,
        properties: || json!({}),
        required: &[],
        run: |s, _| write::end_task(s),
    },
];

/// Every tool's definition, for `tools/list`.
pub fn definitions() -> Vec<Value> {
    TOOLS
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "title": tool.title,
                "description": tool.description,
                "inputSchema": {
                    "type": "object",
                    "properties": (tool.properties)(),
                    "required": tool.required,
                    "additionalProperties": false,
                },
                "annotations": {
                    "title": tool.title,
                    "readOnlyHint": tool.read_only,
                    "destructiveHint": false,
                    "openWorldHint": false,
                },
            })
        })
        .collect()
}

pub fn exists(name: &str) -> bool {
    TOOLS.iter().any(|t| t.name == name)
}

/// Run a tool. Arguments are checked against its schema's keys first.
pub fn call(server: &mut Server, name: &str, arguments: &Map<String, Value>) -> ToolResult {
    let tool = TOOLS.iter().find(|t| t.name == name).ok_or_else(|| format!("unknown tool {name}"))?;
    let properties = (tool.properties)();
    let known = properties.as_object().expect("properties are an object");
    if let Some(unknown) = arguments.keys().find(|k| !known.contains_key(k.as_str())) {
        let allowed: Vec<&str> = known.keys().map(String::as_str).collect();
        return Err(if allowed.is_empty() {
            format!("{name} takes no arguments, but got `{unknown}`")
        } else {
            format!("{name} has no argument `{unknown}`; it takes: {}", allowed.join(", "))
        });
    }
    for key in tool.required {
        if arguments.get(*key).is_none_or(Value::is_null) {
            return Err(format!("{name} needs `{key}`"));
        }
    }
    let args = Args(arguments);
    // A bug in a tool must not take the session down with it.
    match std::panic::catch_unwind(AssertUnwindSafe(|| (tool.run)(server, &args))) {
        Ok(result) => result,
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("unknown panic");
            log(&format!("{name} failed: {message}"));
            Err(format!("internal error in {name}: {message}"))
        }
    }
}

/// A tool's arguments, with typed access that explains mistakes.
pub struct Args<'a>(&'a Map<String, Value>);

impl Args<'_> {
    /// Every argument as given, `null`s included (a `null` removes a value
    /// in the upserts).
    pub fn raw(&self) -> &Map<String, Value> {
        self.0
    }

    fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key).filter(|v| !v.is_null())
    }

    pub fn str(&self, key: &str) -> Result<Option<&str>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(other) => Err(format!("`{key}` must be a string, not {other}")),
        }
    }

    pub fn required_str(&self, key: &str) -> Result<&str, String> {
        self.str(key)?.ok_or_else(|| format!("`{key}` is required"))
    }

    pub fn slug(&self, key: &str) -> Result<Option<Slug>, String> {
        self.str(key)?.map(|s| Slug::new(s.trim()).map_err(|e| format!("`{key}`: {e}"))).transpose()
    }

    pub fn required_slug(&self, key: &str) -> Result<Slug, String> {
        self.slug(key)?.ok_or_else(|| format!("`{key}` is required"))
    }

    pub fn bool(&self, key: &str) -> Result<bool, String> {
        match self.get(key) {
            None => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(other) => Err(format!("`{key}` must be true or false, not {other}")),
        }
    }

    pub fn positive(&self, key: &str) -> Result<Option<usize>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => match v.as_u64() {
                Some(n) if n >= 1 => Ok(Some(n as usize)),
                _ => Err(format!("`{key}` must be a whole number from 1 up, not {v}")),
            },
        }
    }

    pub fn object(&self, key: &str) -> Result<Option<&Map<String, Value>>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Object(map)) => Ok(Some(map)),
            Some(other) => Err(format!("`{key}` must be an object, not {other}")),
        }
    }

    pub fn array(&self, key: &str) -> Result<Option<&Vec<Value>>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Array(items)) => Ok(Some(items)),
            Some(other) => Err(format!("`{key}` must be an array, not {other}")),
        }
    }
}
