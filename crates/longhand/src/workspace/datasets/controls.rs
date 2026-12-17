//! Keyboard-searchable choices for a query. Only fields from the active schema appear.

use gpui_kit::*;
use longhand_core::dataset::{Column, Condition, Op, Query, Source, Type};
use serde_json::Value;

use super::Browser;
use crate::picker::{Picker, PickerItem};

pub(super) fn choose<T: 'static>(
    title: &str, options: Vec<(String, T)>, window: &mut Window, cx: &mut Context<Browser>,
    then: impl FnOnce(&mut Browser, T, &mut Window, &mut Context<Browser>) + 'static,
) {
    let this = cx.entity().downgrade();
    let (items, values): (Vec<_>, Vec<_>) = options.into_iter().map(|(s, v)| (PickerItem::new(s), v)).unzip();
    Picker::open(title.to_owned(), items, move |ix, window, cx| {
        if let Some(value) = values.into_iter().nth(ix) {
            this.update(cx, |view, cx| then(view, value, window, cx)).ok(); // closed
        }
    }, window, cx);
}

fn toggle(keys: &mut Vec<String>, key: String) {
    if keys.contains(&key) {
        keys.retain(|k| k != &key);
    } else {
        keys.push(key);
    }
}

impl Browser {
    pub(super) fn source(&self, window: &mut Window, cx: &mut Context<Self>) {
        let choices = self.choices.sources.iter().map(|(label, s, id)| (label.clone(), (*s, id.clone()))).collect();
        choose("Dataset", choices, window, cx, |view, (source, id), _, cx| {
            let level = (source == Source::Sections).then(|| id.clone()).flatten();
            let entry_type = (source == Source::Codex).then_some(id).flatten();
            view.query = Query {
                level, entry_type, scope: view.query.scope, book: view.query.book.clone(), ..super::initial(source)
            };
            if let Some(d) = &mut view.custom { d.view.chart = None; }
            view.changed(cx);
        });
    }

    pub(super) fn scope(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut choices: Vec<_> = self.choices.scopes.iter().map(|(label, s, id)| (label.clone(), (*s, id.clone()))).collect();
        if let Some(active) = self.custom.as_ref().and_then(|d| d.current.as_ref()) {
            choices.insert(0,(format!("Follow current book · {active}"),(longhand_core::dataset::Scope::CurrentBook,None)));
        }
        choose("Which scenes", choices, window, cx, |view, (scope, book), _, cx| {
            view.query.scope = scope;
            view.query.book = book;
            view.changed(cx);
        });
    }

    pub(super) fn columns(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut options = vec![("Show all columns".into(), None)];
        for col in &self.choices.columns {
            let label = if self.query.columns.contains(&col.key) { format!("✓ {}", col.label) } else { col.label.clone() };
            options.push((label, Some(col.key.clone())));
        }
        choose("Choose columns in display order", options, window, cx, |view, key, _, cx| {
            if let Some(key) = key {
                toggle(&mut view.query.columns, key);
            } else {
                view.query.columns.clear();
            }
            view.changed(cx);
        });
    }

    pub(super) fn order(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut options = vec![("Manuscript order".into(), "manuscript".to_string())];
        for col in self.choices.columns.iter().filter(|c| !c.list) {
            options.push((format!("{} · ascending", col.label), col.key.clone()));
            options.push((format!("{} · descending", col.label), format!("-{}", col.key)));
        }
        choose("Order source rows", options, window, cx, |view, key, _, cx| {
            view.query.order = Some(key);
            view.changed(cx);
        });
    }

    pub(super) fn group(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut options = vec![("Remove grouping".into(), None)];
        for col in &self.choices.columns {
            if !col.list || self.query.expand.as_ref() == Some(&col.key) {
                let selected = self.query.group_by.contains(&col.key);
                let label = if selected { format!("✓ {}", col.label) } else { col.label.clone() };
                options.push((label, Some(col.key.clone())));
            }
        }
        choose("Group rows by", options, window, cx, |view, key, _, cx| {
            view.query.columns.clear();
            match key {
                Some(key) => {
                    toggle(&mut view.query.group_by, key);
                    if view.query.measure.is_none() || view.query.window.is_some()
                        || view.query.measure.as_ref().is_some_and(|m| m.starts_with("distance") || m.starts_with("cumulative")) {
                        view.query.measure = Some("count()".into());
                        view.query.window = None;
                    }
                }
                None => view.query.group_by.clear(),
            }
            view.changed(cx);
        });
    }

    pub(super) fn measure(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut options = vec![("Show individual rows".into(), None), ("Count rows".into(), Some(("count()".to_owned(), false)))];
        for col in &self.choices.columns {
            options.push((format!("Count present · {}", col.label), Some((format!("count({})", col.key), false))));
            if col.kind == Type::Number && !col.list {
                for (name, op, running) in [
                    ("Sum", "sum", false), ("Mean", "mean", false), ("Minimum", "min", false),
                    ("Maximum", "max", false), ("Cumulative sum", "cumulative_sum", true),
                    ("Moving average", "moving_average", true),
                ] {
                    options.push((format!("{name} · {}", col.label), Some((format!("{op}({})", col.key), running))));
                }
            }
        }
        if self.query.source == Source::Scenes {
            for unit in ["words", "scenes"] {
                options.push((format!("Gap between matches · {unit}"), Some((format!("distance({unit})"), true))));
            }
        }
        choose("Calculate", options, window, cx, |view, choice, window, cx| {
            let running = choice.as_ref().is_some_and(|(_, r)| *r);
            let measure = choice.map(|(key, _)| key);
            let moving = measure.as_ref().is_some_and(|key| key.starts_with("moving_average"));
            if moving {
                let this = cx.entity().downgrade();
                view.workspace.update(cx, |ws, cx| {
                    ws.prompt("Moving average", "Window in rows, from 1 to 1,000", "5".into(), "Calculate", move |_, s, _, cx| {
                        let n = s.trim().parse::<usize>().ok().filter(|n| (1..=1000).contains(n)).ok_or("Use 1 to 1,000 rows.")?;
                        this.update(cx, |view, cx| view.calculate(measure.clone(), true, Some(n), cx)).ok(); // closed
                        Ok(())
                    }, window, cx);
                }).ok(); // closed
            } else {
                view.calculate(measure, running, None, cx);
            }
        });
    }

    fn calculate(&mut self, measure: Option<String>, running: bool, window: Option<usize>, cx: &mut Context<Self>) {
        if running || measure.is_none() {
            self.query.group_by.clear();
        } else {
            self.query.columns.clear();
        }
        if running && (self.query.order.is_none() || measure.as_ref().is_some_and(|m| m.starts_with("distance"))) {
            self.query.order = Some("manuscript".into());
        }
        self.query.measure = measure;
        self.query.window = window;
        self.changed(cx);
    }

    pub(super) fn expand(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut options = vec![("Keep lists together".into(), None)];
        options.extend(self.choices.columns.iter().filter(|c| c.list).map(|c|
            (format!("One row per item · {}", c.label), Some(c.key.clone()))));
        choose("Expand a list", options, window, cx, |view, key, _, cx| {
            view.query.expand = key;
            view.query.group_by.clear();
            view.changed(cx);
        });
    }

    pub(super) fn filter(&self, window: &mut Window, cx: &mut Context<Self>) {
        let options = self.choices.columns.iter().map(|c| (c.label.clone(), c.clone())).collect();
        choose("Filter by field", options, window, cx, |view, col, window, cx| {
            let ops = if view.query.expand.as_ref() == Some(&col.key) {
                vec![Op::Eq, Op::Ne]
            } else { col.filters.clone() };
            let options = ops.into_iter().map(|op| (op_label(op).into(), op)).collect();
            choose(&col.label.clone(), options, window, cx, move |view, op, window, cx| {
                view.filter_value(col, op, window, cx);
            });
        });
    }

    fn filter_value(&mut self, col: Column, op: Op, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(op, Op::Missing | Op::Present) {
            return self.add_filter(col.key, op, Value::Null, cx);
        }
        let choices = if col.kind == Type::Boolean {
            vec![("Yes".into(), Value::Bool(true)), ("No".into(), Value::Bool(false))]
        } else {
            col.choices.into_iter().map(|s| (s.clone(), Value::String(s))).collect()
        };
        if !choices.is_empty() {
            return choose(&col.label, choices, window, cx, move |view, value, _, cx| {
                view.add_filter(col.key, op, value, cx);
            });
        }
        let this = cx.entity().downgrade();
        self.workspace.update(cx, |ws, cx| {
            let label = format!("{} {}", col.label, op_label(op));
            let help = match col.kind {
                Type::Reference => "Enter the ID as shown in the table.",
                Type::Number => "Enter a number.",
                Type::Text | Type::Date | Type::Boolean => "Enter the value shown in the table.",
            };
            ws.prompt(label, help, String::new(), "Add filter", move |_, text, _, cx| {
                let value = match col.kind {
                    Type::Number => Value::Number(text.trim().parse().map_err(|_| "Enter a valid number.")?),
                    Type::Date => serde_json::from_str(&text).unwrap_or(Value::String(text)),
                    Type::Text | Type::Reference | Type::Boolean => Value::String(text),
                };
                this.update(cx, |view, cx| view.add_filter(col.key.clone(), op, value, cx)).ok(); // closed
                Ok(())
            }, window, cx);
        }).ok(); // closed
    }

    fn add_filter(&mut self, field: String, op: Op, value: Value, cx: &mut Context<Self>) {
        self.query.filter.push(Condition { field, op, value });
        self.changed(cx);
    }
}

pub(super) fn op_label(op: Op) -> &'static str {
    match op {
        Op::Eq => "equals", Op::Ne => "differs from", Op::Lt => "less than", Op::Gt => "greater than",
        Op::Le => "at most", Op::Ge => "at least", Op::Missing => "is missing", Op::Present => "is present",
        Op::Contains => "contains",
    }
}
