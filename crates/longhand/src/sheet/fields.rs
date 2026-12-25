//! Reading and writing an entity's fields as the sheet's controls show them.
//!
//! The sheet edits an [`EntityMeta`] directly: `aliases` lives in
//! [`EntityMeta::aliases`], every other field in [`EntityMeta::extra`]. An
//! empty value removes the field, so a cleared control leaves no `key: ""`
//! behind in the file.

use longhand_core::entity::{EntityMeta, EntityType, RESERVED_KEYS};
use serde_json::{Map, Number, Value};

pub const ALIASES: &str = "aliases";

pub use longhand_core::entity::humanize;

pub fn number(def: &longhand_core::entity::FieldDef, text: &str) -> Result<Option<Value>, String> {
    let value = parse_number(text)?;
    if let Some(n) = value.as_ref().and_then(Value::as_f64) {
        def.field("").check_number(n).map_err(|e| e.to_string())?;
    }
    Ok(value)
}

/// Format a stored `Quantity` (`{ value, unit }` or text) as `"24 leagues"`.
pub fn quantity_text(value: &Value) -> String {
    longhand_core::world::Quantity::from_json(value)
        .map_or_else(|_| scalar_text(value), |q| q.format_plain())
}

/// Parse a `Quantity` field's text (`"24 leagues"`, `"14 kn"`, `"50 gp"`).
/// Blank removes the field.
pub fn parse_quantity(text: &str) -> Result<Option<Value>, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    longhand_core::world::Quantity::parse_text(trimmed)
        .map(|q| Some(q.to_json()))
        .map_err(|e| e.to_string())
}

/// The value of a field, `None` if absent.
pub fn get(meta: &EntityMeta, key: &str) -> Option<Value> {
    if key == ALIASES {
        return (!meta.aliases.is_empty())
            .then(|| Value::Array(meta.aliases.iter().cloned().map(Value::String).collect()));
    }
    meta.extra.get(key).cloned()
}

/// Set a field; `None` or an empty value removes it.
pub fn set(meta: &mut EntityMeta, key: &str, value: Option<Value>) {
    let value = value.filter(|v| !is_empty(v));
    if key == ALIASES {
        meta.aliases = match value {
            Some(Value::Array(items)) => items.iter().map(scalar_text).filter(|s| !s.is_empty()).collect(),
            Some(other) => vec![scalar_text(&other)],
            None => Vec::new(),
        };
        return;
    }
    match value {
        Some(value) => {
            meta.extra.insert(key.to_owned(), value);
        }
        None => {
            meta.extra.remove(key);
        }
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

/// A value as one line of text: strings as they are, other scalars as
/// written in the file, lists and maps as compact JSON.
pub fn scalar_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other @ (Value::Array(_) | Value::Object(_)) => other.to_string(),
    }
}

/// A trimmed string, or `None` if blank.
pub fn text_value(text: &str) -> Option<Value> {
    let text = text.trim();
    (!text.is_empty()).then(|| Value::String(text.to_owned()))
}

/// A list as the writer edits it: `Mara, Miss Voss`.
pub fn list_text(value: &Value) -> String {
    match value {
        Value::Array(items) => items.iter().map(scalar_text).collect::<Vec<_>>().join(", "),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_)) => {
            scalar_text(other)
        }
    }
}

/// A list as individual item strings, trimmed, empties dropped.
pub fn list_items(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items.iter().map(scalar_text).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect(),
        Some(other) => {
            let s = scalar_text(other);
            let s = s.trim();
            if s.is_empty() { Vec::new() } else { vec![s.to_owned()] }
        }
        None => Vec::new(),
    }
}

/// Build a list value from item strings, trimmed, empties dropped.
pub fn list_value<'a>(items: impl IntoIterator<Item = &'a str>) -> Option<Value> {
    let items: Vec<Value> =
        items.into_iter().map(str::trim).filter(|s| !s.is_empty()).map(|s| Value::String(s.to_owned())).collect();
    (!items.is_empty()).then_some(Value::Array(items))
}

/// A number field's text: `Ok(None)` when blank, an error message when it
/// isn't a number.
pub fn parse_number(text: &str) -> Result<Option<Value>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Ok(n) = text.parse::<i64>() {
        return Ok(Some(Value::Number(n.into())));
    }
    text.parse::<f64>()
        .ok()
        .and_then(Number::from_f64)
        .map(|n| Some(Value::Number(n)))
        .ok_or_else(|| format!("“{text}” isn't a number; the field keeps its last valid value."))
}

/// The `at` part of a date: the string itself, or the `at` key of a map
/// (`{ at: "1158-11-02", calendar: calder }`).
pub fn date_text(value: &Value) -> String {
    match value {
        Value::Object(map) => map.get("at").map(scalar_text).unwrap_or_default(),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_)) => {
            scalar_text(other)
        }
    }
}

/// The other keys of a date stored as a map, kept when `at` is edited.
pub fn date_base(value: Option<&Value>) -> Option<Map<String, Value>> {
    match value {
        Some(Value::Object(map)) => Some(map.clone()),
        _ => None,
    }
}

/// A date with `at` set to `text`: a plain string, or the map in `base`
/// with its other keys kept. Blank removes the field.
pub fn date_value(base: Option<&Map<String, Value>>, text: &str) -> Option<Value> {
    let at = text_value(text)?;
    Some(match base {
        Some(base) => {
            let mut map = base.clone();
            map.insert("at".into(), at);
            Value::Object(map)
        }
        None => at,
    })
}

/// The ids a `ref` field holds: one string, or a list of them.
pub fn ref_ids(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.trim().to_owned()],
        Some(Value::Array(items)) => {
            items.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
        }
        _ => Vec::new(),
    }
}

/// Fields the type doesn't define (all of them without a type), as
/// `(key, text)`, in file order.
#[cfg(test)]
pub fn other_fields(meta: &EntityMeta, ty: Option<&EntityType>) -> Vec<(String, String)> {
    other_fields_excluding(meta, ty, &[])
}

/// Like [`other_fields`], also skipping keys in `hidden_keys` (hidden built-in
/// or inherited fields whose stored values must stay hidden).
pub fn other_fields_excluding(
    meta: &EntityMeta,
    ty: Option<&EntityType>,
    hidden_keys: &[String],
) -> Vec<(String, String)> {
    let known = |key: &str| {
        ty.is_some_and(|ty| ty.fields.iter().any(|f| f.key == key))
            || hidden_keys.iter().any(|k| k == key)
    };
    let mut out = Vec::new();
    if !meta.aliases.is_empty() && !known(ALIASES) {
        out.push((ALIASES.to_owned(), meta.aliases.join(", ")));
    }
    for (key, value) in &meta.extra {
        if known(key) || RESERVED_KEYS.contains(&key.as_str()) {
            continue;
        }
        let text = match value {
            Value::Array(_) => list_text(value),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => scalar_text(value),
        };
        out.push((key.clone(), text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use longhand_core::Slug;
    use serde_json::json;

    fn meta() -> EntityMeta {
        EntityMeta::new(Slug::new("mara").unwrap(), Slug::new("character").unwrap(), "Mara")
    }

    #[test]
    fn humanizes_keys() {
        assert_eq!(humanize("first_appearance"), "First appearance");
        assert_eq!(humanize("born"), "Born");
        assert_eq!(humanize(""), "");
    }

    #[test]
    fn empty_values_remove_fields() {
        let mut m = meta();
        set(&mut m, "role", Some(json!("minor")));
        assert_eq!(get(&m, "role"), Some(json!("minor")));
        set(&mut m, "role", Some(json!("  ")));
        assert!(!m.extra.contains_key("role"));
        set(&mut m, "tags", Some(json!([])));
        assert!(!m.extra.contains_key("tags"));
    }

    #[test]
    fn aliases_live_in_their_own_field() {
        let mut m = meta();
        set(&mut m, ALIASES, list_value([" Mara ", "", "Miss Voss"]));
        assert_eq!(m.aliases, ["Mara", "Miss Voss"]);
        assert!(!m.extra.contains_key("aliases"));
        assert_eq!(get(&m, ALIASES), Some(json!(["Mara", "Miss Voss"])));
        assert_eq!(list_items(get(&m, ALIASES).as_ref()), ["Mara", "Miss Voss"]);
        set(&mut m, ALIASES, list_value([" ", ""]));
        assert!(m.aliases.is_empty());
        assert_eq!(get(&m, ALIASES), None);
    }

    #[test]
    fn numbers_parse_or_explain() {
        assert_eq!(parse_number(" 42 "), Ok(Some(json!(42))));
        assert_eq!(parse_number("-1.5"), Ok(Some(json!(-1.5))));
        assert_eq!(parse_number(""), Ok(None));
        assert!(parse_number("about 30").is_err());
        assert!(parse_number("NaN").is_err());
    }

    #[test]
    fn dates_keep_their_calendar() {
        let stored = json!({ "at": "1158-11-02", "calendar": "calder" });
        assert_eq!(date_text(&stored), "1158-11-02");
        let base = date_base(Some(&stored));
        assert_eq!(date_value(base.as_ref(), "1159"), Some(json!({ "at": "1159", "calendar": "calder" })));
        assert_eq!(date_value(None, "1159"), Some(json!("1159")));
        assert_eq!(date_value(base.as_ref(), " "), None);
    }

    #[test]
    fn ref_ids_accept_one_or_many() {
        assert_eq!(ref_ids(Some(&json!("mara"))), ["mara"]);
        assert_eq!(ref_ids(Some(&json!(["a", "", 3, "b"]))), ["a", "b"]);
        assert!(ref_ids(None).is_empty());
    }

    #[test]
    fn other_fields_skip_typed_and_reserved_keys() {
        let ty: EntityType = toml::from_str("name = \"C\"\nplural = \"cs\"\n[[field]]\nkey = \"role\"\nkind = \"text\"\n").unwrap();
        let mut m = meta();
        m.aliases = vec!["M".into()];
        m.extra.insert("role".into(), json!("x"));
        m.extra.insert("height".into(), json!(170));
        m.extra.insert("tags".into(), json!(["a", "b"]));
        assert_eq!(
            other_fields(&m, Some(&ty)),
            [("aliases".into(), "M".into()), ("height".into(), "170".into()), ("tags".into(), "a, b".into())]
        );
        assert_eq!(other_fields(&m, None).len(), 4);
    }
}
