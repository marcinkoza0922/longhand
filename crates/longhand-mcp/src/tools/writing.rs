//! The write tools' definitions: Codex upserts, annotations, proposals
//! (list_proposals, read-only, sits with them) and tasks.

use serde_json::json;

use super::Tool;
use crate::{read, story, write};

/// The Codex upserts, after the story read tools.
pub(super) const CODEX: &[Tool] = &[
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
                "type": { "type": "string", "description": "The entity type or subtype id, e.g. `character` or `character-main`." },
                "id": { "type": "string", "description": "The entity's id, to change an existing one. Omit to create: the id is made from the name." },
                "name": { "type": "string", "description": "The entity's name. Required when creating." },
                "fields": { "type": "object", "additionalProperties": true, "description": "Type fields to set, by key, e.g. {\"first_name\": \"Mara\", \"last_name\": \"Voss\", \"aliases\": [\"Mara\"], \"role\": \"protagonist\"}. null removes a field." },
                "changes": {
                    "type": "array",
                    "description": "Optional complete list of time-spanned field changes on this entity. Omit to keep existing changes; pass [] to clear.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "field": { "type": "string", "description": "Field key (any type field, `aliases`, or `name`)." },
                            "from": { "type": "object", "description": "When the value starts: {at, calendar?}, {event}, or {scene}." },
                            "until": { "type": "object", "description": "Optional exclusive end anchor: {at, calendar?}, {event}, or {scene}." },
                            "value": { "description": "Value during this span (or null to clear)." },
                            "note": { "type": "string", "description": "Optional explanation (e.g. \"Married Tobin Kader\")." },
                        },
                        "required": ["field", "from", "value"],
                    },
                },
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
        title: "Create a subtype or change an entity type",
        description: "Create a subtype under one of the 16 built-in Codex top-level types (character, location, \
            event, polity, institution, faction, item, vehicle, race, creature, plant, language, magic, \
            technology, culture, concept), or propose a change to an existing type; types are the writer's, \
            so changing one is always a proposal. Top-level types are fixed and cannot be created, renamed, \
            deleted, or reparented. On built-in top-level types, `fields` lists custom fields only (built-in \
            fields are preserved automatically; use `hidden_fields` to hide them). On subtypes, give the \
            complete list of own custom fields. Field kinds: text, longtext, number, enum (with `options`), \
            list, bool, ref, scene, section, date. Check that no existing type already fits.",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "The type id, a singular slug, e.g. `vehicle-ship`." },
                "name": { "type": "string", "description": "Display name, e.g. \"Ship\". Required when creating a subtype; locked on built-in top-level types." },
                "plural": { "type": "string", "description": "The folder under codex/ for its sheets, e.g. `vehicle-ships`. Locked on built-in top-level types." },
                "icon": { "type": "string", "description": "Optional icon name." },
                "parent": { "type": "string", "description": "Parent type id. Required when creating a new subtype; must stay within the same top-level family when updating. Locked to none on built-in top-level types." },
                "hidden_fields": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Keys of built-in or inherited fields to hide on this type. Omit to keep existing ones.",
                },
                "shown_fields": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Subtypes only: keys of ancestor-hidden fields to re-show on this subtype. Omit to keep existing ones.",
                },
                "show_when_empty": {
                    "type": "boolean",
                    "description": "Whether this Codex type is listed in the binder even when it has no entries. Omit to keep existing setting.",
                },
                "fields": {
                    "type": "array",
                    "description": "The type's custom fields, in order.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "key": { "type": "string", "description": "Field key, lowercase with underscores, e.g. `home_port`." },
                            "name": { "type": "string", "description": "Display label, derived from key if omitted." },
                            "kind": { "type": "string", "enum": ["text", "longtext", "number", "enum", "list", "ref", "date", "bool", "scene", "section"] },
                            "min": { "type": "number" },
                            "max": { "type": "number" },
                            "options": { "type": "array", "items": { "type": "string" }, "description": "For enum: the allowed values." },
                            "help": { "type": "string", "description": "What the field is for." },
                            "to": { "type": "string", "description": "Entity type for ref, level for section." },
                            "multiple": { "type": "boolean", "description": "For enum or references: a list of choices or ids." },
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
];

/// Annotations, proposals and tasks, last.
pub(super) const REVIEW: &[Tool] = &[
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
                "field": { "type": "string", "description": "For a link: optional Codex field key (such as first_name, last_name, aliases, or born)." },
                "field_value": { "type": "string", "description": "For a link to a list field such as aliases: the specific item spelling." },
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
        description: "Start a task: a batch of related changes (\"Codex pass over chapter 3\") that becomes one git \
            commit, authored by you, when you call end_task. The writer's outstanding changes are committed \
            first, so the task's commit holds only yours and can be undone as a whole. Call it before writing; \
            one task at a time.",
        read_only: false,
        properties: || {
            json!({ "title": { "type": "string", "description": "A short title in the imperative or past tense, e.g. \"Build the Codex for chapter 1\"." } })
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
