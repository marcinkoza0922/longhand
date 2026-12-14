//! Field rows: an entity's frontmatter and a story record's keys as
//! `(key, value)` pairs, the rows that changed between two versions, and
//! values as a row shows them.

use super::{FieldChange, IGNORED_KEYS};

/// Frontmatter as `(key, value)` in the file's order; `None` if it doesn't
/// parse. No frontmatter is no fields.
pub(super) fn fields_of(yaml: Option<&str>) -> Option<Vec<(String, serde_json::Value)>> {
    let Some(yaml) = yaml else { return Some(Vec::new()) };
    if yaml.trim().is_empty() {
        return Some(Vec::new());
    }
    let map: serde_json::Map<String, serde_json::Value> = serde_saphyr::from_str(yaml).ok()?;
    let mut order = top_level_keys(yaml);
    order.retain(|k| map.contains_key(k));
    // Keys the scan missed (unusual quoting), sorted, at the end.
    for key in map.keys() {
        if !order.contains(key) {
            order.push(key.clone());
        }
    }
    Some(order.into_iter().filter_map(|k| Some((k.clone(), map.get(&k)?.clone()))).collect())
}

/// The top-level keys of a YAML mapping, in the order the text has them.
fn top_level_keys(yaml: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for line in yaml.lines() {
        if line.starts_with([' ', '\t', '-', '#']) || line.trim().is_empty() {
            continue;
        }
        let Some((key, _)) = line.split_once(':') else { continue };
        let key = key.trim().trim_matches(['"', '\'']).to_owned();
        if !key.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// The long text of a story record, diffed by line rather than as a row.
const RECORD_LONG_TEXT: &str = "summary";

/// Keys of a story record left out of its diff.
const RECORD_IGNORED_KEYS: &[&str] = &["provenance", "source_hashes"];

/// A record file's rows in the file's order (each `[[state]]` a row keyed
/// by its `who`), and its long text with a final line break; `None` if it
/// doesn't parse.
pub(super) fn record_fields(text: &str) -> Option<(Vec<(String, serde_json::Value)>, String)> {
    let doc: toml_edit::DocumentMut = text.parse().ok()?;
    let table: toml::Table = toml::from_str(text).ok()?;
    let mut rows = Vec::new();
    let mut long_text = String::new();
    for (key, _) in doc.iter() {
        let Some(value) = table.get(key) else { continue };
        match (key, value) {
            (k, _) if RECORD_IGNORED_KEYS.contains(&k) => {}
            (RECORD_LONG_TEXT, toml::Value::String(s)) => {
                long_text = s.clone();
                if !long_text.is_empty() && !long_text.ends_with('\n') {
                    long_text.push('\n');
                }
            }
            ("state", toml::Value::Array(states)) if states.iter().all(|s| s.get("who").is_some_and(|w| w.is_str())) => {
                for state in states {
                    let who = state["who"].as_str().expect("checked").to_owned();
                    let changes = state.get("changes").and_then(toml::Value::as_array).map(Vec::as_slice);
                    rows.push((who, serde_json::Value::String(changes_text(changes.unwrap_or_default()))));
                }
            }
            (key, value) => rows.push((key.to_owned(), serde_json::to_value(value).ok()?)),
        }
    }
    Some((rows, long_text))
}

/// A character's changes on one line: "unaware from the start; suspects at
/// scene the-audience (belief: …)".
fn changes_text(changes: &[toml::Value]) -> String {
    let text = |v: &toml::Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let one = |change: &toml::Value| {
        let Some(change) = change.as_table() else { return text(change) };
        let mut out = change.get("state").map(text).unwrap_or_else(|| "?".into()).replace('_', " ");
        let mut notes = Vec::new();
        for (key, value) in change {
            match key.as_str() {
                "state" => {}
                "from" if value.as_str() == Some("start") => out.push_str(" from the start"),
                "at_scene" => out.push_str(&format!(" at scene {}", text(value))),
                "at_event" => out.push_str(&format!(" at event {}", text(value))),
                other => notes.push(format!("{other}: {}", text(value))),
            }
        }
        if !notes.is_empty() {
            out.push_str(&format!(" ({})", notes.join(", ")));
        }
        out
    };
    changes.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// The fields that differ: in the new file's order, then removed ones in
/// the old file's.
pub(super) fn field_changes(old: &[(String, serde_json::Value)], new: &[(String, serde_json::Value)]) -> Vec<FieldChange> {
    let value = |fields: &[(String, serde_json::Value)], key: &str| {
        fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).filter(|v| !v.is_null())
    };
    let keys = new.iter().chain(old).map(|(k, _)| k.as_str());
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for key in keys {
        if seen.contains(&key) || IGNORED_KEYS.contains(&key) {
            continue;
        }
        seen.push(key);
        let (before, after) = (value(old, key), value(new, key));
        if before != after {
            out.push(FieldChange {
                key: key.to_owned(),
                old: before.as_ref().map(value_text),
                new: after.as_ref().map(value_text),
            });
        }
    }
    out
}

/// A field's value on one line, close to how a writer would type it.
pub fn value_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Array(items) => items.iter().map(nested_text).collect::<Vec<_>>().join(", "),
        serde_json::Value::Object(_) => nested_text(value),
    }
}

/// A value inside a list or map: lists in brackets, maps in braces.
fn nested_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Array(items) => {
            format!("[{}]", items.iter().map(nested_text).collect::<Vec<_>>().join(", "))
        }
        serde_json::Value::Object(map) => {
            let entries: Vec<String> = map.iter().map(|(k, v)| format!("{k}: {}", nested_text(v))).collect();
            format!("{{{}}}", entries.join(", "))
        }
        other @ (serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_)) => value_text(other),
    }
}
