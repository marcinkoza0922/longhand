//! Diffing two snapshots of a Codex entry's metadata and formatting
//! best-effort prose replacements for changed fields.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::entity::{
    ALIASES_KEY, CHANGES_KEY, EntityMeta, FIRST_NAME_KEY, FieldKind, LAST_NAME_KEY, NAME_KEY, entity_first_name,
    entity_last_name, humanize,
};
use crate::search;
use crate::{Project, Slug};

/// One changed piece of data on a Codex entry between Edit start and Done.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDiff {
    /// Stable field key (`"name"`, `"first_name"`, `"last_name"`, `"aliases"`, `"born"`, …).
    pub field: String,
    /// Human-readable label shown in the review dialog (e.g. `"First name"`, `"Born"`).
    pub label: String,
    /// For `aliases`: the specific old alias spelling that was renamed or removed.
    pub old_alias: Option<String>,
    /// Display string of the previous value.
    pub old_display: String,
    /// Display string of the new value, or `None` if cleared / removed.
    pub new_display: Option<String>,
    /// Raw previous JSON value (for date-style matching).
    pub old_value: Option<Value>,
    /// Raw new JSON value (for structured formatting).
    pub new_value: Option<Value>,
    /// Schema field kind (`FieldKind::Text` for `name` or unknown fields).
    pub kind: FieldKind,
    /// Default replacement text when deterministic (`None` if cleared or
    /// ambiguous/idiomatic such as `bool` or a removed alias).
    pub default_replacement: Option<String>,
}

impl FieldDiff {
    /// Propose a prose replacement for `found` based on this field's new value,
    /// preserving casing and (for dates) whether the prose omitted the year.
    pub fn propose_replacement(&self, project: &Project, found: &str) -> Option<String> {
        if self.kind == FieldKind::Date {
            return propose_date_replacement(project, self.old_value.as_ref(), self.new_value.as_ref(), found);
        }
        let target = self.default_replacement.as_deref()?;
        if target.is_empty() {
            return None;
        }
        let proposed = match self.kind {
            FieldKind::Quantity | FieldKind::Number => target.to_owned(),
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Enum
            | FieldKind::List
            | FieldKind::Ref
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Bool
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => search::matching_case(found, target),
        };
        (proposed != found).then_some(proposed)
    }
}

/// Compare `old` and `new` snapshots of an entity and return every altered
/// field (name parts, full name, renamed/removed aliases, and arbitrary fields).
pub fn diff_entry(
    project: &Project,
    old: &EntityMeta,
    new: &EntityMeta,
    alias_renames: &BTreeMap<String, String>,
) -> Vec<FieldDiff> {
    let ty = project.resolved_entity_type(&new.kind);
    let field_info = |key: &str| -> (String, FieldKind) {
        if key == NAME_KEY {
            return ("Name".to_owned(), FieldKind::Text);
        }
        if key == ALIASES_KEY {
            return ("Alias".to_owned(), FieldKind::List);
        }
        if let Some(def) = ty.as_ref().and_then(|t| t.fields.iter().find(|f| f.key == key)) {
            (def.label(), def.kind)
        } else {
            (humanize(key), FieldKind::Text)
        }
    };

    let mut diffs = Vec::new();

    // 1. Structured name parts (`first_name`, `last_name`).
    for (key, old_part, new_part) in [
        (FIRST_NAME_KEY, entity_first_name(old), entity_first_name(new)),
        (LAST_NAME_KEY, entity_last_name(old), entity_last_name(new)),
    ] {
        if let Some(old_s) = old_part
            && new_part != Some(old_s)
        {
            let (label, kind) = field_info(key);
            let new_owned = new_part.map(str::to_owned);
            diffs.push(FieldDiff {
                field: key.to_owned(),
                label,
                old_alias: None,
                old_display: old_s.to_owned(),
                new_display: new_owned.clone(),
                old_value: Some(Value::String(old_s.to_owned())),
                new_value: new_owned.clone().map(Value::String),
                kind,
                default_replacement: new_owned,
            });
        }
    }

    // 2. Top-level display `name`.
    let old_name = old.name.trim();
    let new_name = new.name.trim();
    if !old_name.is_empty() && old_name != new_name {
        let new_owned = (!new_name.is_empty()).then(|| new_name.to_owned());
        diffs.push(FieldDiff {
            field: NAME_KEY.to_owned(),
            label: "Name".to_owned(),
            old_alias: None,
            old_display: old_name.to_owned(),
            new_display: new_owned.clone(),
            old_value: Some(Value::String(old_name.to_owned())),
            new_value: new_owned.clone().map(Value::String),
            kind: FieldKind::Text,
            default_replacement: new_owned,
        });
    }

    // 3. Aliases (renamed or removed; purely added or reordered aliases need no review).
    let mut seen_old_alias = BTreeSet::new();
    for raw in &old.aliases {
        let old_a = raw.trim();
        if old_a.is_empty() || !seen_old_alias.insert(old_a.to_owned()) {
            continue;
        }
        if new.aliases.iter().any(|n| n.trim() == old_a) {
            continue;
        }
        let mapped = alias_renames
            .get(old_a)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && *s != old_a && new.aliases.iter().any(|n| n.trim() == *s))
            .map(str::to_owned);
        diffs.push(FieldDiff {
            field: ALIASES_KEY.to_owned(),
            label: "Alias".to_owned(),
            old_alias: Some(old_a.to_owned()),
            old_display: old_a.to_owned(),
            new_display: mapped.clone(),
            old_value: Some(Value::String(old_a.to_owned())),
            new_value: mapped.clone().map(Value::String),
            kind: FieldKind::List,
            default_replacement: mapped,
        });
    }

    // 4. All other fields in `old.extra` (or newly changed values).
    let mut keys: BTreeSet<&str> = old.extra.keys().map(String::as_str).collect();
    keys.extend(new.extra.keys().map(String::as_str));
    for key in keys {
        if matches!(key, FIRST_NAME_KEY | LAST_NAME_KEY | ALIASES_KEY | NAME_KEY | CHANGES_KEY) {
            continue;
        }
        let old_val = old.extra.get(key).filter(|v| !is_empty_value(v));
        let new_val = new.extra.get(key).filter(|v| !is_empty_value(v));
        if old_val == new_val {
            continue;
        }
        let (label, kind) = field_info(key);
        let old_display = old_val.map(|v| format_field_value(project, kind, v)).unwrap_or_default();
        let new_display = new_val.map(|v| format_field_value(project, kind, v)).filter(|s| !s.is_empty());
        let default_replacement = match kind {
            FieldKind::Bool
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => None,
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Quantity
            | FieldKind::Enum
            | FieldKind::List
            | FieldKind::Ref
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread => new_display.clone(),
        };
        diffs.push(FieldDiff {
            field: key.to_owned(),
            label,
            old_alias: None,
            old_display,
            new_display,
            old_value: old_val.cloned(),
            new_value: new_val.cloned(),
            kind,
            default_replacement,
        });
    }

    diffs
}

/// Format a Codex field value for human display and prose replacement.
pub fn format_field_value(project: &Project, kind: FieldKind, val: &Value) -> String {
    match kind {
        FieldKind::Date => format_date_value(project, val),
        FieldKind::Quantity => format_quantity_value(val),
        FieldKind::Bool => if val.as_bool() == Some(true) { "Yes".into() } else { "No".into() },
        FieldKind::Ref => format_ref_value(project, val, |id| project.entity(id).map(|e| e.meta().name.clone())),
        FieldKind::Scene => format_ref_value(project, val, |id| project.document(id).map(|s| s.meta().title.clone())),
        FieldKind::Section => format_ref_value(project, val, |id| {
            project.structure.section(id).map(|s| s.title.clone())
        }),
        FieldKind::Thread => format_ref_value(project, val, |id| {
            project.record::<crate::story::Thread>(id).map(|t| t.title.clone())
        }),
        FieldKind::List | FieldKind::Enum => match val {
            Value::Array(items) => items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_)) => {
                scalar_text(other)
            }
        },
        FieldKind::Text
        | FieldKind::Longtext
        | FieldKind::Number
        | FieldKind::Time
        | FieldKind::Facts
        | FieldKind::Knowledge
        | FieldKind::Appearance
        | FieldKind::AppearanceTable
        | FieldKind::Lexicon
        | FieldKind::Travel => scalar_text(val),
    }
}

fn scalar_text(val: &Value) -> String {
    match val {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => if *b { "Yes".into() } else { "No".into() },
        Value::Null => String::new(),
        Value::Array(items) => items.iter().map(scalar_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
        Value::Object(map) => {
            if let Some(at) = map.get("at").and_then(Value::as_str) {
                at.trim().to_owned()
            } else {
                val.to_string()
            }
        }
    }
}

fn format_quantity_value(val: &Value) -> String {
    if let Value::Object(map) = val
        && let Some(amount) = map.get("value").and_then(Value::as_f64)
        && let Some(unit) = map.get("unit").and_then(Value::as_str)
    {
        let num = if amount.fract().abs() < 1e-9 {
            format!("{amount:.0}")
        } else {
            amount.to_string()
        };
        return format!("{num} {unit}");
    }
    scalar_text(val)
}

fn format_ref_value(project: &Project, val: &Value, resolve: impl Fn(&Slug) -> Option<String>) -> String {
    let _ = project;
    let one = |s: &str| {
        Slug::new(s)
            .ok()
            .and_then(|slug| resolve(&slug))
            .unwrap_or_else(|| s.to_owned())
    };
    match val {
        Value::String(s) => one(s.trim()),
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(one)
            .collect::<Vec<_>>()
            .join(", "),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_)) => scalar_text(other),
    }
}

fn parse_date_parts(val: &Value) -> Option<(String, Option<Slug>)> {
    match val {
        Value::String(at) => {
            let at = at.trim();
            (!at.is_empty()).then(|| (at.to_owned(), None))
        }
        Value::Object(map) => {
            let at = map.get("at").and_then(Value::as_str)?.trim();
            if at.is_empty() {
                return None;
            }
            let cal = map
                .get("calendar")
                .and_then(Value::as_str)
                .and_then(|s| Slug::new(s.trim()).ok());
            Some((at.to_owned(), cal))
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => None,
    }
}

fn format_date_value(project: &Project, val: &Value) -> String {
    let Some((at, cal)) = parse_date_parts(val) else {
        return scalar_text(val);
    };
    match project.calendars().span(&at, cal.as_ref()) {
        Ok(span) => project.calendars().format(&span, cal.as_ref()),
        Err(_) => at,
    }
}

/// Format a changed date to match the style of `found` in prose:
/// if `found` looks like a year-less date (`"April 10"` or `"10 April"`),
/// format the new date without the year in the same month-first/day-first order.
fn propose_date_replacement(
    project: &Project,
    old_val: Option<&Value>,
    new_val: Option<&Value>,
    found: &str,
) -> Option<String> {
    let (new_at, new_cal) = parse_date_parts(new_val?)?;
    let calendars = project.calendars();
    let span = match calendars.span(&new_at, new_cal.as_ref()) {
        Ok(span) => span,
        Err(_) => return (new_at != found).then_some(new_at),
    };
    let has_year = old_val
        .and_then(parse_date_parts)
        .and_then(|(old_at, old_cal)| {
            calendars.span(&old_at, old_cal.as_ref()).ok().map(|s| calendars.date_at(s.start, old_cal.as_ref()).year)
        })
        .is_some_and(|year| found.contains(&year.abs().to_string()));
    let has_digits = found.chars().any(|c| c.is_ascii_digit());
    let formatted = if !has_year && has_digits {
        let month_first = found.trim_start().chars().next().is_some_and(char::is_alphabetic);
        calendars.format_month_day(span.start, new_cal.as_ref(), month_first)
    } else {
        calendars.format(&span, new_cal.as_ref())
    };
    (formatted != found).then_some(formatted)
}

fn is_empty_value(val: &Value) -> bool {
    match val {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Surrounding emphasis already falls outside the link. For a draft run
/// *inside* a name, carry its delimiters to the same word in the new name,
/// even when the first name or surname changes length.
pub(super) fn keep_runs(
    prose: &str,
    range: &std::ops::Range<usize>,
    markers: &[std::ops::Range<usize>],
    mut with: String,
) -> String {
    let first = markers.partition_point(|m| m.start < range.start);
    let mut at = range.start;
    let mut visible = String::new();
    let mut inserts = Vec::new();
    for marker in markers.iter().skip(first).take_while(|m| m.end <= range.end) {
        visible.push_str(prose.get(at..marker.start).expect("markers in source order"));
        inserts.push((visible.len(), prose.get(marker.clone()).expect("valid draft marker")));
        at = marker.end;
    }
    if inserts.is_empty() {
        return with;
    }
    visible.push_str(prose.get(at..range.end).expect("remaining name"));
    for (offset, _) in &mut inserts {
        *offset = word_position(&visible, *offset, &with);
    }
    for (offset, marker) in inserts.into_iter().rev() {
        with.insert_str(offset, marker);
    }
    with
}

fn word_position(old: &str, offset: usize, new: &str) -> usize {
    if offset == old.len() {
        return new.len();
    }
    let (before, after) = old.split_at(offset);
    let word = before.matches(char::is_whitespace).count();
    let start = std::iter::once(0)
        .chain(new.match_indices(char::is_whitespace).map(|(i, s)| i + s.len()))
        .nth(word)
        .unwrap_or(new.len());
    let tail = new.get(start..).expect("start of word");
    let len = tail.find(char::is_whitespace).unwrap_or(tail.len());
    if after.starts_with(char::is_whitespace) {
        return start + len;
    }
    let within = before.rsplit(char::is_whitespace).next().unwrap_or_default().chars().count();
    start + tail.char_indices().nth(within).map_or(len, |(i, _)| i.min(len))
}
