//! Validate the entire request before collecting records or projecting a page.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::{Column, Condition, Description, Input, MAX_COLUMNS, MAX_PAGE, MAX_ROWS, Op, Page, Query,
    Record, Row, Scope, Source, Table, Type};
use crate::num::LossyFrom;
use crate::{Project, fields::Field};

#[derive(Clone, Copy, Debug)]
enum Measure<'a> {
    Count(Option<&'a str>),
    Sum(&'a str),
    Min(&'a str),
    Max(&'a str),
    Mean(&'a str),
    Cumulative(&'a str),
    Moving(&'a str, usize),
    Distance(&'a str),
}

impl Measure<'_> {
    fn running(self) -> bool {
        matches!(self, Self::Cumulative(_) | Self::Moving(..) | Self::Distance(_))
    }
}

pub(super) struct Plan<'a> {
    pub schema: Description,
    measure: Option<Measure<'a>>,
    columns: Vec<Column>,
    filters: Vec<(&'a Condition, Option<i64>)>,
}

/// Use the same calendar and date syntax as the outline for planning fields.
fn date_bound(project: &Project, q: &Query, filter: &Condition) -> Result<Option<i64>, String> {
    let Some(field) = planning_field(project, q, &filter.field) else { return Ok(None) };
    let tick = if let Some(text) = filter.value.as_str() {
        field.parse(project, text).and_then(|v| Field::date_tick(project, &v))
    } else {
        Field::date_tick(project, &filter.value)
    };
    tick.map(Some).map_err(|e| format!("Invalid date for “{}”. {e}", field.name))
}

fn planning_field<'p>(project: &'p Project, q: &Query, key: &str) -> Option<&'p Field> {
    let key = key.strip_prefix("custom.")?;
    project.manifest.manuscript.fields.iter().find(|field| {
        field.key == key && ((q.source == Source::Scenes && field.on_text_files(project.levels()))
            || q.level.as_ref().is_some_and(|id| field.on_level(id)))
    })
}

impl Description {
    fn column(&self, key: &str) -> Result<&Column, String> {
        self.columns.iter().find(|c| c.key == key).ok_or_else(|| {
            let keys = self.columns.iter().map(|c| c.key.as_str()).collect::<Vec<_>>().join(", ");
            format!("Unknown field “{key}”. Choose from {keys}.")
        })
    }

    fn scalar(&self, key: &str) -> Result<&Column, String> {
        let col = self.column(key)?;
        if col.list {
            return Err(format!("“{key}” is a list. Expand it explicitly to work with each item."));
        }
        Ok(col)
    }

    fn parse<'a>(&self, q: &'a Query, text: &'a str) -> Result<Measure<'a>, String> {
        let invalid = || format!("Unknown measure “{text}”. Try {}.", self.measures.join(", "));
        let (op, key) = text.strip_suffix(')').and_then(|s| s.split_once('(')).ok_or_else(invalid)?;
        if op == "count" {
            if key.is_empty() {
                return Ok(Measure::Count(None));
            }
            self.column(key)?;
            return Ok(Measure::Count(Some(key)));
        }
        if op == "distance" {
            if q.source != Source::Scenes || q.scope == Scope::Unplaced || !matches!(key, "words" | "scenes")
                || q.order.as_deref() != Some("manuscript")
            {
                return Err("Distance needs placed scenes in manuscript order and units of words or scenes.".into());
            }
            return Ok(Measure::Distance(key));
        }
        if self.scalar(key)?.kind != Type::Number {
            return Err(format!("“{key}” is not numeric. Try count({key})."));
        }
        Ok(match op {
            "sum" => Measure::Sum(key),
            "min" => Measure::Min(key),
            "max" => Measure::Max(key),
            "mean" => Measure::Mean(key),
            "cumulative_sum" => Measure::Cumulative(key),
            "moving_average" => Measure::Moving(key, q.window.filter(|n| (1..=1000).contains(n))
                .ok_or("Choose a moving average window of 1 to 1,000 rows.")?),
            _ => return Err(invalid()),
        })
    }
}

impl<'a> Plan<'a> {
    pub fn validate(project: &Project, q: &'a Query, page: &Page, mut schema: Description) -> Result<Self, String> {
        if !(1..=MAX_PAGE).contains(&page.limit) || !(1..=MAX_PAGE).contains(&page.source_limit) {
            return Err(format!("Choose 1 to {MAX_PAGE} results and source links per page."));
        }
        if q.filter.len() > 32 || q.group_by.len() > 8 || q.columns.len() > MAX_COLUMNS {
            return Err(format!("Use up to 32 filters, 8 grouping keys and {MAX_COLUMNS} columns."));
        }
        if let Some(key) = &q.expand {
            let col = schema.column(key)?;
            if !col.list {
                return Err(format!("Only lists can expand. “{key}” is a single value."));
            }
            let kind = col.kind;
            if let Some(col) = schema.columns.iter_mut().find(|c| &c.key == key) {
                col.list = false;
                col.filters = Column::new(key, kind, false, col.optional).filters;
            }
        }
        let mut filters = Vec::new();
        for filter in &q.filter {
            let col = schema.column(&filter.field)?;
            if !col.filters.contains(&filter.op) {
                return Err(format!("Invalid filter for “{}”. Choose from {:?}.", col.key, col.filters));
            }
            let valid = match filter.op {
                Op::Missing | Op::Present => filter.value.is_null(),
                Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Contains => match col.kind {
                    Type::Number => filter.value.is_number(),
                    Type::Boolean => filter.value.is_boolean(),
                    Type::Text | Type::Reference => filter.value.is_string(),
                    Type::Date => filter.value.is_string() || filter.value.is_object(),
                },
            };
            if !valid {
                return Err(format!("Invalid filter value for “{}” ({:?}). Use missing to test for no answer.", col.key, col.kind));
            }
            let date = if col.kind == Type::Date && !filter.value.is_null() {
                date_bound(project, q, filter)?
            } else { None };
            filters.push((filter, date));
        }
        if let Some(key) = q.order.as_deref().filter(|s| *s != "manuscript") {
            schema.scalar(key.strip_prefix('-').unwrap_or(key))?;
        }
        let measure = q.measure.as_deref().map(|s| schema.parse(q, s)).transpose()?;
        if q.window.is_some() && !matches!(measure, Some(Measure::Moving(..))) {
            return Err("Only moving_average takes a window.".into());
        }
        let grouped = measure.is_some_and(|m| !m.running());
        if !q.group_by.is_empty() && !grouped {
            return Err("Grouping needs an aggregate such as count() or sum(words).".into());
        }
        if measure.is_some_and(Measure::running) && q.order.is_none() {
            return Err("Running calculations need an explicit order, such as manuscript.".into());
        }
        let mut columns = Vec::new();
        let mut seen = BTreeSet::new();
        for key in &q.group_by {
            if !seen.insert(key) {
                return Err(format!("Duplicate grouping key “{key}”."));
            }
            schema.scalar(key)?;
        }
        let keys = if grouped && q.columns.is_empty() { &q.group_by } else { &q.columns };
        if keys.is_empty() && !grouped {
            columns.extend(schema.columns.iter().take(MAX_COLUMNS).cloned());
        }
        seen.clear();
        for key in keys {
            if !seen.insert(key) {
                return Err(format!("Duplicate column “{key}”."));
            }
            if grouped && !q.group_by.contains(key) {
                return Err(format!("Include “{key}” in group_by to display it with an aggregate."));
            }
            columns.push(schema.column(key)?.clone());
        }
        if let Some(m) = measure {
            let mut result = Column::new("value", Type::Number, false, !matches!(m, Measure::Count(_)));
            result.label = q.measure.clone().unwrap_or_default();
            result.unit = match m {
                Measure::Count(_) => Some("count".into()),
                Measure::Distance(unit) => Some(unit.into()),
                Measure::Mean(key) | Measure::Sum(key) | Measure::Max(key) | Measure::Min(key)
                | Measure::Cumulative(key) | Measure::Moving(key, _) => schema.column(key)?.unit.clone(),
            };
            columns.push(result);
        }
        Ok(Self { schema, columns, measure, filters })
    }

    pub fn run(self, project: &Project, mut input: Input, q: &Query, page: &Page, revision: String)
        -> Result<Table, String>
    {
        if q.columns.is_empty() && self.schema.columns.len() > MAX_COLUMNS && self.columns.len() >= MAX_COLUMNS {
            input.warnings.push(format!("Showing the first {MAX_COLUMNS} columns. Select columns to see others."));
        }
        let mut records = Vec::new();
        for record in input.rows {
            if let Some(key) = &q.expand {
                if let Some(items) = record.get(key).as_array() {
                    if records.len().saturating_add(items.len()) > MAX_ROWS {
                        return Err(format!("Expansion exceeds {MAX_ROWS} rows. Reduce the scope."));
                    }
                    let mut base = record.clone();
                    if let Some(map) = base.values.as_object_mut() {
                        map.remove(key);
                        for item in items {
                            let mut row = base.clone();
                            if let Some(map) = row.values.as_object_mut() {
                                map.insert(key.clone(), item.clone());
                            }
                            records.push(row);
                        }
                    }
                }
            } else {
                records.push(record);
            }
        }
        records.retain(|row| self.filters.iter().all(|(f, date)| {
            let cell = row.get(&f.field);
            if let Some(bound) = date {
                return Field::date_tick(project, cell).is_ok_and(|at| satisfies(at.cmp(bound), f.op));
            }
            if f.field == "entry_type"
                && let Some(actual) = cell.as_str().and_then(|s| crate::Slug::new(s).ok())
            {
                let fits = |v: &Value| {
                    v.as_str()
                        .and_then(|s| crate::Slug::new(s).ok())
                        .is_some_and(|want| project.entity_type_is_or_subtype_of(&actual, &want))
                };
                match f.op {
                    Op::Eq => return fits(&f.value),
                    Op::Ne => return !fits(&f.value),
                    Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Contains | Op::Missing | Op::Present => {}
                }
            }
            matches(cell, f)
        }));
        if let Some(order) = q.order.as_deref().filter(|s| *s != "manuscript") {
            let key = order.strip_prefix('-').unwrap_or(order);
            let desc = key != order;
            if let Some(field) = planning_field(project, q, key) {
                records.sort_by_cached_key(|row| {
                    let order = field.order(project, row.get(key));
                    let missing = order.is_none();
                    if desc { (missing, None, std::cmp::Reverse(order)) }
                    else { (missing, order, std::cmp::Reverse(None)) }
                });
            } else {
                records.sort_by(|a, b| {
                    let (a, b) = (a.get(key), b.get(key));
                    a.is_null().cmp(&b.is_null()).then_with(|| if desc { compare(b, a) } else { compare(a, b) })
                });
            }
        }
        let (total_rows, rows) = match self.measure {
            Some(m) if !m.running() => self.groups(&records, q, page, m)?,
            running => (records.len(), self.individual(&records, page, running)?),
        };
        Ok(Table {
            revision, source: q.source, scope: q.scope, book: q.book.clone(), columns: self.columns,
            matched: records.len(), total_rows, rows, warnings: input.warnings,
        })
    }

    fn groups(&self, records: &[Record], q: &Query, page: &Page, m: Measure)
        -> Result<(usize, Vec<Row>), String>
    {
        let mut indices = BTreeMap::new();
        let mut groups: Vec<Vec<&Record>> = Vec::new();
        for record in records {
            let key = q.group_by.iter().map(|k| record.get(k).to_string()).collect::<Vec<_>>();
            let index = indices.entry(key).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups.get_mut(*index).expect("one index per group").push(record);
        }
        if records.is_empty() && q.group_by.is_empty() {
            groups.push(Vec::new());
        }
        let total = groups.len();
        let mut rows = Vec::new();
        for group in groups.into_iter().skip(page.offset).take(page.limit) {
            let value = aggregate(&group, m)?;
            rows.push(self.row(group.first().copied(), value, group.into_iter(), page));
        }
        Ok((total, rows))
    }

    fn individual(&self, records: &[Record], page: &Page, running: Option<Measure>) -> Result<Vec<Row>, String> {
        let mut out = Vec::new();
        let mut total = 0.;
        let mut present = 0usize;
        let mut start = 0;
        for (ix, record) in records.iter().enumerate().take(page.offset.saturating_add(page.limit)) {
            let mut from = ix;
            let value = match running {
                Some(Measure::Moving(key, _) | Measure::Cumulative(key)) => {
                    if let Some(n) = record.get(key).as_f64() {
                        total += n;
                        present += 1;
                    }
                    let average = if let Some(Measure::Moving(_, size)) = running {
                        if ix >= size {
                            if let Some(n) = records.get(start).and_then(|r| r.get(key).as_f64()) {
                                total -= n;
                                present -= 1;
                            }
                            start += 1;
                        }
                        true
                    } else { false };
                    from = start;
                    if present == 0 || record.get(key).is_null() { Value::Null }
                    else { finite(if average { total / f64::lossy_from(present) } else { total })? }
                }
                Some(Measure::Distance(unit)) => {
                    let prev = ix.checked_sub(1).and_then(|i| records.get(i));
                    if let Some(prev) = prev.filter(|p| p.get("book") == record.get("book")) {
                        from = ix - 1;
                        let (a, b, subtract) = if unit == "words" { ("end_words", "start_words", 0) }
                            else { ("position", "position", 1) };
                        let gap = prev.get(a).as_u64().zip(record.get(b).as_u64())
                            .map(|(a, b)| b.saturating_sub(a).saturating_sub(subtract));
                        json!(gap)
                    } else { Value::Null }
                }
                None => Value::Null,
                Some(Measure::Count(_) | Measure::Max(_) | Measure::Min(_) | Measure::Sum(_) | Measure::Mean(_)) =>
                    return Err("An aggregate needs grouped rows.".into()),
            };
            if ix >= page.offset {
                let sources = records.get(from..=ix).expect("window in visited records").iter();
                out.push(self.row(Some(record), value, sources, page));
            }
        }
        Ok(out)
    }

    fn row<'r>(&self, record: Option<&Record>, value: Value,
        sources: impl ExactSizeIterator<Item = &'r Record>, page: &Page) -> Row {
        let values = self.columns.iter().map(|c| {
            let cell = if c.key == "value" { &value } else { record.map_or(&Value::Null, |r| r.get(&c.key)) };
            (c.key.clone(), cell.clone())
        }).collect();
        let source_count = sources.len();
        let sources = sources.skip(page.source_offset).take(page.source_limit).map(|r| r.link.clone()).collect();
        Row { values, source_count, sources }
    }
}

fn aggregate(records: &[&Record], m: Measure) -> Result<Value, String> {
    let field = match m {
        Measure::Count(key) => return Ok(json!(records.iter().filter(|r| key.is_none_or(|k| !r.get(k).is_null())).count())),
        Measure::Sum(k) | Measure::Min(k) | Measure::Max(k) | Measure::Mean(k) => k,
        Measure::Cumulative(_) | Measure::Distance(_) | Measure::Moving(..) => return Err("Expected an aggregate.".into()),
    };
    let mut count = 0;
    let mut value = None::<f64>;
    for n in records.iter().filter_map(|r| r.get(field).as_f64()) {
        count += 1;
        value = Some(match (m, value) {
            (_, None) => n,
            (Measure::Min(_), Some(prev)) => n.min(prev),
            (Measure::Max(_), Some(prev)) => n.max(prev),
            (_, Some(prev)) => n + prev,
        });
    }
    let Some(value) = value else { return Ok(Value::Null) };
    finite(if matches!(m, Measure::Mean(_)) { value / f64::from(count) } else { value })
}

fn finite(n: f64) -> Result<Value, String> {
    if n.is_finite() { Ok(json!(n)) } else { Err("The calculation exceeds the numeric range.".into()) }
}

fn compare(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::String(a), Value::String(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        (Value::Number(a), Value::Number(b)) => a.as_f64().partial_cmp(&b.as_f64()).unwrap_or(Ordering::Equal),
        _ => a.to_string().cmp(&b.to_string()),
    }
}

fn matches(cell: &Value, filter: &Condition) -> bool {
    let value = &filter.value;
    match filter.op {
        Op::Missing => cell.is_null(),
        Op::Present => !cell.is_null(),
        _ if cell.is_null() => false,
        Op::Contains => match cell {
            Value::Array(values) => values.contains(value),
            Value::String(s) => value.as_str().is_some_and(|v| s.to_lowercase().contains(&v.to_lowercase())),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => false,
        },
        Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => satisfies(compare(cell, value), filter.op),
    }
}

fn satisfies(order: Ordering, op: Op) -> bool {
    match op {
        Op::Eq => order.is_eq(),
        Op::Ne => !order.is_eq(),
        Op::Lt => order.is_lt(),
        Op::Le => order.is_le(),
        Op::Gt => order.is_gt(),
        Op::Ge => order.is_ge(),
        Op::Present | Op::Missing | Op::Contains => false,
    }
}
