//! The story tools' input schemas: times, knowledge changes, sources, and
//! the properties of upsert_event, upsert_fact and upsert_thread.

use longhand_core::story::records::{KnowledgeState, THREAD_COLORS};
use serde_json::{Value, json};

pub fn sources_schema() -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "Ids of the scenes you based this write on. Each is stamped with a hash of the scene's prose \
            as it is now, so the record shows as stale once the scene changes; sources already on the record stay. \
            Naming a scene that has since been deleted drops it from the record.",
    })
}

fn note_schema() -> Value {
    json!({ "type": "string", "description": "Why you made the change, citing the scene. Shown to the writer with a proposal." })
}

fn id_schema(kind: &str, example: &str) -> Value {
    json!({
        "type": "string",
        "description": format!("The {kind}'s id, e.g. `{example}`, to change an existing one. Omit to create: the id is made from the {}.", if kind == "fact" { "statement" } else { "title" }),
    })
}

fn nullable_text(description: &str) -> Value {
    json!({ "type": ["string", "null"], "description": description })
}

fn id_list(description: &str) -> Value {
    json!({ "type": ["array", "null"], "items": { "type": "string" }, "description": description })
}

fn time_schema() -> Value {
    let relative = json!({
        "type": "object",
        "properties": {
            "event": { "type": "string", "description": "The id of the event it's relative to." },
            "scene": { "type": "string", "description": "The id of the scene it's relative to (instead of an event)." },
            "offset": { "type": "string", "description": "How far from it: amounts with units w, d, h, m, s, e.g. \"2d\" or \"1d 6h\". Leave out for the same time." },
        },
        "additionalProperties": false,
    });
    json!({
        "type": ["string", "object", "null"],
        "description": "When it happens: a date string such as \"1182-03-14\", or an object (see the description of the tool). null removes it.",
        "properties": {
            "at": { "type": "string", "description": "A date: \"1182\", \"1182-03\", \"1182-03-14\" or \"1182-03-14T18:00\"." },
            "from": { "type": "string", "description": "The start of a range: a date." },
            "to": { "type": "string", "description": "The end of a range: a date, whose whole unit is included." },
            "after": relative.clone(),
            "before": relative,
            "calendar": { "type": "string", "description": "The id of the calendar the dates are in, if not the default." },
            "label": { "type": "string", "description": "Words to show instead of the dates, e.g. \"the summer of 1157\"." },
        },
        "additionalProperties": false,
    })
}

fn change_schema() -> Value {
    let states: Vec<&str> = KnowledgeState::ALL.iter().map(|s| s.key()).collect();
    json!({
        "type": "object",
        "properties": {
            "state": { "type": "string", "enum": states },
            "from": { "type": "string", "enum": ["start"], "description": "From the start of the story." },
            "at_scene": { "type": "string", "description": "From this scene on: a scene id." },
            "at_event": { "type": "string", "description": "From this event on: an event id." },
            "at_date": { "type": "string", "description": "From this calendar date on: e.g. \"1182-03-14\"." },
            "calendar": { "type": "string", "description": "Calendar id for at_date, if not the default." },
            "belief": { "type": "string", "description": "What they believe instead (believes_false), or what they suspect." },
            "source": { "type": "string", "description": "Who or what they learned it from: an entity id, or words." },
            "note": { "type": "string" },
        },
        "required": ["state"],
        "additionalProperties": false,
    })
}

pub fn event_properties() -> Value {
    json!({
        "id": id_schema("event", "the-wedding"),
        "title": { "type": "string", "description": "A short title, e.g. \"Lira and Tobin marry\". Required when creating." },
        "time": time_schema(),
        "summary": nullable_text("What happens, in a few sentences."),
        "participants": id_list("Ids of the entities taking part."),
        "location": nullable_text("The id of the entity (a location) where it happens."),
        "threads": id_list("Ids of the threads the event belongs to."),
        "depicted_in": id_list("Ids of the scenes that show the event on the page."),
        "leads_to": id_list("Ids of the events this one causes."),
        "sources": sources_schema(),
        "note": note_schema(),
    })
}

pub fn fact_properties() -> Value {
    json!({
        "id": id_schema("fact", "admiral-is-maras-father"),
        "statement": { "type": "string", "description": "The fact, as a single atomic sentence, e.g. \"Admiral Hale is Mara's father.\" Optional when `structure` is provided (generated automatically)." },
        "truth": { "type": ["boolean", "null"], "description": "Whether the statement is true (default true)." },
        "group": nullable_text("Optional fact group id this fact belongs to. null removes it from its group."),
        "subjects": id_list("Codex entity ids this fact is about (shown in their Facts field)."),
        "structure": {
            "type": ["object", "null"],
            "description": "Optional structured Subject–Predicate–Target form so the fact projects by viewpoint onto Codex sections (Relationships, Likes & dislikes, Places & affiliations). null clears structure.",
            "properties": {
                "predicate": { "type": "string", "description": "Predicate slug, e.g. \"friends-with\", \"sibling-of\", \"parent-of\", \"enemies-with\", \"likes\", \"lives-in\", \"works-at\", \"member-of\", \"leads\", \"owns\", \"located-in\", \"borders\", \"part-of-polity\", \"ruled-by\", \"capital-of\", \"citizen-of\", \"operates-in\", \"vassal-of\", \"at-war-with\", \"carries\", \"stored-in\"." },
                "subject": { "type": "string", "description": "Subject Codex entity id." },
                "object_entity": { "type": "string", "description": "Target Codex entity id (use either object_entity or object_text)." },
                "object_text": { "type": "string", "description": "Free-text target value (e.g. \"Burgers\")." },
                "qualifier": { "type": "string", "description": "Optional role or nuance qualifier (e.g. \"father\", \"older sister\", \"secretly\")." },
                "quantity": { "type": "string", "description": "Optional quantity/amount (e.g. \"50 gp\" or \"3\" for inventories)." },
                "custom_statement": { "type": "boolean", "description": "Keep explicit statement instead of regenerating when entries are renamed." },
            },
        },
        "valid": {
            "type": ["object", "null"],
            "description": "Optional story-time validity span: {\"from\": anchor, \"until\": anchor} where anchor is \"start\", {\"scene\": \"<id>\"}, {\"event\": \"<id>\"}, or {\"date\": \"YYYY-MM-DD\"}. null clears the span.",
        },
        "states": {
            "type": "object",
            "description": "Character entity id (or \"@reader\") → that character's complete list of changes, in story order. null removes the character.",
            "additionalProperties": { "type": ["array", "null"], "items": change_schema() },
        },
        "sources": sources_schema(),
        "note": note_schema(),
    })
}

pub fn fact_group_properties() -> Value {
    json!({
        "id": { "type": "string", "description": "Fact group id to update. Omit to create from name." },
        "name": { "type": "string", "description": "Group name, e.g. \"True nature of the villain\". Required when creating." },
        "description": nullable_text("Short description of what this group of facts covers."),
        "subject": nullable_text("Optional primary Codex entity id this fact group belongs to in the Facts binder."),
    })
}

pub fn thread_properties() -> Value {
    json!({
        "id": id_schema("thread", "the-inheritance"),
        "title": { "type": "string", "description": "The thread's title, e.g. \"The Inheritance\". Required when creating." },
        "kind": { "type": "string", "enum": ["main", "subplot", "arc"], "description": "main (the main plot), subplot (default) or arc (a character arc)." },
        "color": { "type": "string", "enum": THREAD_COLORS, "description": "Its color in the views. By default the first one no thread has." },
        "summary": nullable_text("What the thread is about."),
        "events": id_list("Ids of the thread's events, in the thread's order."),
        "sources": sources_schema(),
        "note": note_schema(),
    })
}
