//! The story tools' definitions (`docs/design/agents/milestone-6.md`):
//! reading the timeline, knowledge, threads and stale records, and the
//! upserts of events, facts and threads, with the text they share on times,
//! merging and provenance.

use serde_json::json;

use super::Tool;
use crate::story;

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

/// The story read tools, after the read tools.
pub(super) const READ: &[Tool] = &[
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
];

/// The story upserts, after the Codex writes.
pub(super) const WRITE: &[Tool] = &[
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
        name: "upsert_fact_group",
        title: "Create or update a fact group",
        description: "Create or update a fact group (`codex/facts/groups/<id>.toml`) to organize related atomic facts. \
            Assign facts to a group via `upsert_fact` (`group: \"<id>\"`).",
        read_only: false,
        properties: story::fact_group_properties,
        required: &[],
        run: story::upsert_fact_group,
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
];
