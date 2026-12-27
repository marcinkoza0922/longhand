//! The read tools' definitions: the project overview, the manuscript, the
//! Codex, search, mentions and annotations.

use serde_json::json;

use super::Tool;
use crate::{read, search};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "project_info",
        title: "Project overview",
        description: "Overview of the Longhand novel project: title, author, size of the manuscript and the \
            Codex, the word goals and recent writing (words today, streak, pace), the story records (events, facts, threads) and how many are stale, effective stages, open comments, suggestions and issues, your agent name and current task, and files that couldn't be read. Start here. The rules \
            (see AGENTS.md in the project): manuscript prose is read-only; records with provenance `human` or \
            `confirmed` only get suggestions; group writes in begin_task/end_task.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| read::project_info(s),
    },
    Tool {
        name: "list_structure",
        title: "List the manuscript's structure",
        description: "The manuscript in reading order, with the project default and each book's effective stage: its parts and chapters (or whatever the writer calls the \
            novel's levels), one inside the other, with folder synopses and their scenes, with each scene's id, title, status, \
            word count, POV and synopsis, and scenes not placed anywhere. Pass the document ID as scene to read_document.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| read::list_structure(s),
    },
    Tool {
        name: "read_document",
        title: "Read a document",
        description: "A document’s metadata (TOML), where it sits in the manuscript, the entities it mentions, and its \
            prose (Markdown). With `numbered`, each paragraph (a run of non-blank lines) is prefixed `[n]`, \
            numbered from 1: use these numbers as `paragraph` in add_annotation. The prose is read-only: to \
            comment on it or propose different wording, use add_annotation.",
        read_only: true,
        properties: || {
            json!({
                "scene": { "type": "string", "description": "The document ID, e.g. `dockside` (from list_structure)." },
                "numbered": { "type": "boolean", "description": "Prefix each paragraph with `[n]`. Default false." },
            })
        },
        required: &["scene"],
        run: read::read_document,
    },
    Tool {
        name: "list_types",
        title: "List Codex types",
        description: "The Codex's Codex types (character, location, …) as TOML: name, `plural` (the folder \
            under codex/ for its sheets) and the fields each type's sheets have, with their kinds (text, longtext, \
            number, enum with `options`, list, ref with `to` and `multiple`, date), plus how many sheets each has.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| read::list_types(s),
    },
    Tool {
        name: "list_entries",
        title: "List Codex entries",
        description: "Entities in the Codex, grouped by type: id, name, aliases, provenance, summary, and \
            whether it is stale (a scene it was based on changed since; see list_stale). Passing a parent \
            type includes its subtypes. Provenance `agent` means unreviewed agent work you may overwrite; \
            `human` and `confirmed` records only get suggestions.",
        read_only: true,
        properties: || {
            json!({
                "type": { "type": "string", "description": "Only entities of this type id (or its subtypes), e.g. `character` or `character-main`." },
                "at_scene": { "type": "string", "description": "Optional scene id: show each entity's resolved display name as of this scene." },
                "at_event": { "type": "string", "description": "Optional event id: show each entity's resolved display name as of this event." },
                "at_date": { "type": "string", "description": "Optional date (e.g. \"1182-09-01\"): show each entity's resolved display name at this date." },
                "calendar": { "type": "string", "description": "Optional calendar id for `at_date`." },
            })
        },
        required: &[],
        run: read::list_entries,
    },
    Tool {
        name: "read_entry",
        title: "Read a Codex entry",
        description: "A Codex entry: its frontmatter fields (TOML), time-spanned `changes`, its prose, its provenance \
            and what you may do with it, whether it is stale (and which scenes changed), open suggestions for it, and \
            the field definitions of its type (the keys and values upsert_entry accepts). Optionally pass `at_scene`, \
            `at_event`, or `at_date` to see the entity's resolved values at that point in the story.",
        read_only: true,
        properties: || {
            json!({
                "id": { "type": "string", "description": "The entity's id, e.g. `mara-voss`." },
                "at_scene": { "type": "string", "description": "Optional scene id to evaluate time-spanned fields at." },
                "at_event": { "type": "string", "description": "Optional event id to evaluate time-spanned fields at." },
                "at_date": { "type": "string", "description": "Optional date (e.g. \"1182-09-01\") to evaluate time-spanned fields at." },
                "calendar": { "type": "string", "description": "Optional calendar id for `at_date`." },
            })
        },
        required: &["id"],
        run: read::read_entry,
    },
    Tool {
        name: "search",
        title: "Search the project",
        description: "Case-insensitive full-text search of scenes (title, synopsis, prose) and Codex entries (name, \
            aliases, fields, prose). Returns where each match is (scene or entity, paragraph number or field) \
            with a snippet. Matches the phrase first, then all its words in any order, then words spelled \
            approximately. Curly and straight quotes match each other; Markdown emphasis is ignored. With any of \
            `match_case`, `whole_word`, `regex` or `scope` it searches exactly as Find in Project does in the app \
            (every exact match, Markdown markers included, with its byte offset), over `scope` (default \
            `everything` includes scenes, the Codex and notes).",
        read_only: true,
        properties: || {
            json!({
                "query": { "type": "string", "description": "Words or a phrase to find." },
                "in": { "type": "string", "enum": ["all", "scenes", "entities"], "description": "Where to search. Default `all`." },
                "limit": { "type": "integer", "minimum": 1, "description": "Most results to return. Default 30." },
                "match_case": { "type": "boolean", "description": "Exact search: match case exactly." },
                "whole_word": { "type": "boolean", "description": "Exact search: skip matches inside a longer word." },
                "regex": { "type": "boolean", "description": "Exact search: `query` is a regular expression (Rust `regex` syntax)." },
                "scope": {
                    "type": "string",
                    "enum": ["manuscript", "codex", "everything", "planning"],
                    "description": "Search scene prose, the Codex, both plus notes (everything), or planning field labels and displayed answers (planning)."
                },
            })
        },
        required: &["query"],
        run: search::search,
    },
    Tool {
        name: "list_mentions",
        title: "List entry mentions",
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
        description: "Annotations on scenes and entries: comments (with their replies), suggestions, links and no-links, with \
            id, author (`human` is the writer, `harper` the grammar checker, `agent:<name>` an agent), status, \
            paragraph and quoted text. Orphans are annotations whose text was removed. Without a selector, open \
            annotations across all scenes and entries.",
        read_only: true,
        properties: || {
            json!({
                "scene": { "type": "string", "description": "A scene id." },
                "entry":{"type":"string"},
                "include_closed": { "type": "boolean", "description": "Include resolved, accepted and rejected ones. Default false." },
            })
        },
        required: &[],
        run: read::list_annotations,
    },
];
