//! Small changes to settings files. Keep the writer's spelling, comments
//! and unknown keys, including on individual templates.

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

/// Update one dotted key in a settings file, removing it if the value is absent.
pub fn set_key(text: &str, key: &str, value: Option<&toml::Value>) -> Result<String, String> {
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| e.to_string())?;
    let mut table: &mut dyn TableLike = doc.as_table_mut();
    let mut parts = key.split('.').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            set(table, part, value)?;
            break;
        }
        if value.is_none() && !table.contains_key(part) {
            return Ok(text.to_owned());
        }
        let entry = table.entry(part).or_insert(toml_edit::table());
        table = entry
            .as_table_like_mut()
            .ok_or_else(|| format!("`{part}` isn't a table"))?;
    }
    Ok(doc.to_string())
}

fn set(table: &mut dyn TableLike, key: &str, value: Option<&toml::Value>) -> Result<(), String> {
    let Some(value) = value else {
        table.remove(key);
        return Ok(());
    };
    let mut new: Value = value
        .to_string()
        .parse()
        .map_err(|e: toml_edit::TomlError| format!("`{key}`: {e}"))?;
    if let Some(old) = table.get_mut(key) {
        // Appending a word or a large file keeps comments within the list.
        if let (Some(array), Some(items)) = (old.as_array_mut(), new.as_array())
            && array.len() < items.len()
            && array
                .iter()
                .zip(items.iter())
                .all(|(a, b)| a.is_str() && a.as_str() == b.as_str())
        {
            array.extend(items.iter().skip(array.len()).cloned());
            return Ok(());
        }
        if let Some(value) = old.as_value() {
            *new.decor_mut() = value.decor().clone();
        }
        *old = Item::Value(new);
    } else {
        table.insert(key, Item::Value(new));
    }
    Ok(())
}

/// Apply just the differences between two typed settings tables. A field
/// with the default value might be absent on disk or spelled out by hand.
pub(crate) fn section(
    text: &str,
    name: &str,
    before: &toml::Table,
    after: &toml::Table,
) -> Result<String, String> {
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| e.to_string())?;
    let mut parent: &mut dyn TableLike = doc.as_table_mut();
    let mut leaf = name;
    while let Some((part, rest)) = leaf.split_once('.') {
        let mut table = Table::new();
        table.set_implicit(true);
        parent = parent
            .entry(part)
            .or_insert(Item::Table(table))
            .as_table_like_mut()
            .ok_or_else(|| format!("`{part}` isn't a table"))?;
        leaf = rest;
    }
    let item = parent.entry(leaf).or_insert(toml_edit::table());
    let inline = item.is_inline_table();
    let table = item
        .as_table_like_mut()
        .ok_or_else(|| format!("`{name}` isn't a table"))?;
    for key in before.keys().filter(|key| !after.contains_key(*key)) {
        table.remove(key);
    }
    for (key, value) in after {
        if before.get(key) == Some(value) {
            continue;
        }
        if ((name == "manuscript" && key == "field")
            || (name == "color_palette" && key == "colors")
            || (name == "templates" && matches!(key.as_str(), "chapters" | "scenes")))
            && !inline
            && !table.get(key).is_some_and(Item::is_array)
        {
            let entries = named_tables(table.get(key), before.get(key), value)?;
            table.insert(key, Item::ArrayOfTables(entries));
        } else {
            set(table, key, Some(value))?;
        }
    }
    if table.is_empty() && !item.to_string().contains('#') {
        parent.remove(leaf);
    }
    Ok(doc.to_string())
}

fn named_tables(
    old: Option<&Item>,
    before: Option<&toml::Value>,
    value: &toml::Value,
) -> Result<ArrayOfTables, String> {
    let previous = old.and_then(Item::as_array_of_tables);
    let earlier = before.and_then(toml::Value::as_array);
    let mut entries = ArrayOfTables::new();
    for entry in value.as_array().ok_or("expected a list of tables")? {
        let fields = entry.as_table().ok_or("expected a named table")?;
        let keys = if fields.contains_key("target")
            && fields.contains_key("key")
            && !fields.contains_key("id")
        {
            &["target", "key"][..]
        } else {
            &["id"][..]
        };
        let mut table = previous
            .and_then(|old| {
                old.iter().find(|t| {
                    keys.iter().all(|k| {
                        t.get(k).and_then(Item::as_str)
                            == fields.get(*k).and_then(toml::Value::as_str)
                    })
                })
            })
            .cloned()
            .unwrap_or_else(Table::new);
        // Keep each definition's comments but take its position from the
        // new order. Otherwise the serializer restores the old default.
        table.set_position(
            previous
                .and_then(|tables| tables.get(entries.len()))
                .and_then(Table::position),
        );
        let original = earlier
            .into_iter()
            .flatten()
            .filter_map(toml::Value::as_table)
            .find(|p| keys.iter().all(|k| p.get(*k) == fields.get(*k)));
        if let Some(original) = original {
            for key in original.keys().filter(|key| !fields.contains_key(*key)) {
                table.remove(key);
            }
        }
        for (key, field) in fields {
            if !table.contains_key(key) || original.and_then(|p| p.get(key)) != Some(field) {
                set(&mut table, key, Some(field))?;
            }
        }
        entries.push(table);
    }
    Ok(entries)
}
