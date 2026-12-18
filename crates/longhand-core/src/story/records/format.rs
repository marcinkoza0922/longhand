//! TOML serialization and deserialization for events, facts and threads,
//! keeping `time`, `source_hashes` and fact changes inline in a stable key order.

use super::{RecordKind, StoryRecord};

/// The keys of a time, in [`super::super::time::TimeSpec`]'s order.
const TIME_KEYS: &[&str] = &["at", "from", "to", "after", "before", "calendar", "label"];

/// A record's file text, as Longhand writes it: `time` and `source_hashes`
/// as inline tables, as in `docs/design/file-formats/story-records.md`.
pub fn to_toml<R: StoryRecord>(record: &R) -> crate::Result<String> {
    use toml_edit::{DocumentMut, Item, Value};
    let what = R::KIND.key();
    let text = toml::to_string(record).map_err(|e| crate::Error::serialize(what, e))?;
    let mut doc: DocumentMut = text.parse().map_err(|e| crate::Error::serialize(what, e))?;
    let table = doc.as_table_mut();
    for key in ["time", "source_hashes"] {
        if let Some(item) = table.get_mut(key) {
            make_inline(item);
        }
        if let Some(mut key) = table.key_mut(key) {
            key.fmt();
        }
    }
    if let Some(Value::InlineTable(time)) = table.get_mut("time").and_then(Item::as_value_mut) {
        let place = |key: &str| TIME_KEYS.iter().position(|k| *k == key).unwrap_or(TIME_KEYS.len());
        time.sort_values_by(|a, _, b, _| place(a.get()).cmp(&place(b.get())));
        time.fmt();
    }
    if let Some(structure) = table.get_mut("structure").and_then(Item::as_table_mut)
        && let Some(object) = structure.get_mut("object")
    {
        make_inline(object);
        if let Some(mut key) = structure.key_mut("object") {
            key.fmt();
        }
    }
    if let Some(field) = table.get_mut("field").and_then(Item::as_table_mut)
        && let Some(cf) = field.get_mut("change_from")
    {
        make_inline(cf);
        if let Some(mut key) = field.key_mut("change_from") {
            key.fmt();
        }
    }
    if let Some(valid) = table.get_mut("valid").and_then(Item::as_table_mut) {
        for key in ["from", "until"] {
            if let Some(item) = valid.get_mut(key) {
                make_inline(item);
            }
            if let Some(mut key) = valid.key_mut(key) {
                key.fmt();
            }
        }
    }
    if let Some(states) = table.get_mut("state").and_then(Item::as_array_of_tables_mut) {
        for state in states.iter_mut() {
            let Some(item) = state.get_mut("changes") else { continue };
            make_inline(item);
            if let Some(mut key) = state.key_mut("changes") {
                key.fmt();
            }
            let Some(item) = state.get_mut("changes") else { continue };
            if let Some(changes) = item.as_array_mut() {
                let many = changes.len() > 1;
                for change in changes.iter_mut() {
                    if let Value::InlineTable(t) = change {
                        t.fmt();
                    }
                    change.decor_mut().set_prefix(if many { "\n  " } else { " " });
                    change.decor_mut().set_suffix("");
                }
                changes.set_trailing_comma(many);
                changes.set_trailing(if many { "\n" } else { " " });
            }
        }
    }
    let order = key_order(R::KIND);
    let place = |key: &str| order.iter().position(|k| *k == key).unwrap_or(order.len());
    table.sort_values_by(|a, _, b, _| place(a.get()).cmp(&place(b.get())));
    Ok(doc.to_string())
}

fn make_inline(item: &mut toml_edit::Item) {
    item.make_value();
    if let Some(toml_edit::Value::InlineTable(t)) = item.as_value_mut() {
        t.fmt();
    }
}

/// The keys of a kind's file in the order its struct has them (unknown
/// keys follow).
pub(super) fn key_order(kind: RecordKind) -> &'static [&'static str] {
    match kind {
        RecordKind::Event => &[
            "id",
            "title",
            "time",
            "summary",
            "participants",
            "location",
            "threads",
            "depicted_in",
            "leads_to",
            "provenance",
            "source_hashes",
        ],
        RecordKind::Fact => &[
            "id",
            "statement",
            "truth",
            "subjects",
            "structure",
            "field",
            "valid",
            "provenance",
            "source_hashes",
            "state",
        ],
        RecordKind::Thread => &["id", "title", "kind", "color", "summary", "events", "provenance", "source_hashes"],
    }
}

/// Parse a record file; the error says what's wrong. The id must match
/// the file name (checked by the caller).
pub fn from_toml<R: StoryRecord>(text: &str) -> Result<R, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}
