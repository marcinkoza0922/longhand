//! Settings files as TOML: a dotted key's value in a table, and writing one
//! key into a file's text with `toml_edit`, which keeps the rest of the
//! file (comments, order, formatting) as it was.

/// The value at a dotted key (`prose.size`) in `table`.
pub fn get<'a>(table: &'a toml::Table, key: &str) -> Option<&'a toml::Value> {
    let (parents, last) = split(key);
    let mut table = table;
    for parent in parents {
        table = table.get(parent)?.as_table()?;
    }
    table.get(last)
}

/// Set the value at a dotted key in `table`, or remove it (`None`).
pub fn set(table: &mut toml::Table, key: &str, value: Option<toml::Value>) {
    let (parents, last) = split(key);
    let mut table = table;
    for parent in parents {
        let entry = table.entry(parent.to_owned()).or_insert_with(|| toml::Value::Table(toml::Table::new()));
        if !entry.is_table() {
            *entry = toml::Value::Table(toml::Table::new());
        }
        let Some(inner) = entry.as_table_mut() else { return };
        table = inner;
    }
    match value {
        Some(value) => {
            table.insert(last.to_owned(), value);
        }
        None => {
            table.remove(last);
        }
    }
}

/// `text`, a TOML file, with the dotted `key` set to `value`, or removed
/// (`None`). The rest of the file is kept as it was.
pub fn set_key(text: &str, key: &str, value: Option<&toml::Value>) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let (parents, last) = split(key);
    let mut table: &mut dyn toml_edit::TableLike = doc.as_table_mut();
    match value {
        Some(value) => {
            for parent in parents {
                let entry = table.entry(parent).or_insert(toml_edit::table());
                table = entry.as_table_like_mut().ok_or_else(|| format!("`{parent}` isn't a table"))?;
            }
            let mut item: toml_edit::Value =
                value.to_string().parse().map_err(|e: toml_edit::TomlError| format!("`{key}`: {e}"))?;
            // A comment after the old value stays after the new one; one
            // above the key stays with the key, which is kept.
            match table.get_mut(last) {
                Some(old) => {
                    if let Some(value) = old.as_value() {
                        *item.decor_mut() = value.decor().clone();
                    }
                    *old = toml_edit::Item::Value(item);
                }
                None => {
                    table.insert(last, toml_edit::Item::Value(item));
                }
            }
        }
        None => {
            for parent in parents {
                match table.get_mut(parent).and_then(toml_edit::Item::as_table_like_mut) {
                    Some(inner) => table = inner,
                    None => return Ok(doc.to_string()),
                }
            }
            table.remove(last);
        }
    }
    Ok(doc.to_string())
}

/// `prose.size` → (`[prose]`, `size`).
fn split(key: &str) -> (Vec<&str>, &str) {
    let mut parts: Vec<&str> = key.split('.').collect();
    let last = parts.pop().unwrap_or(key);
    (parts, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_a_key_keeps_the_rest() {
        let text = "# Mine\n[prose]\n# Bigger.\nsize = 17 # big\nfont = \"Literata\"\n\n[keymap]\npreset = \"vim\"\n";
        let out = set_key(text, "prose.size", Some(&toml::Value::Integer(19))).unwrap();
        assert_eq!(out, text.replace("17", "19"));
        let out = set_key("# The title.\ntitle = \"A\"\n", "title", Some(&"B".into())).unwrap();
        assert_eq!(out, "# The title.\ntitle = \"B\"\n");
        let out = set_key(text, "prose.font", None).unwrap();
        assert_eq!(out, "# Mine\n[prose]\n# Bigger.\nsize = 17 # big\n\n[keymap]\npreset = \"vim\"\n");
        let out = set_key("", "export.contact", Some(&toml::Value::Array(vec!["a".into(), "b \"c\"".into()]))).unwrap();
        assert_eq!(out, "[export]\ncontact = [\"a\", 'b \"c\"']\n");
        assert_eq!(set_key("", "theme.name", None).unwrap(), "", "removing what isn't there");
        assert!(set_key("prose = 1\n", "prose.size", Some(&toml::Value::Integer(1))).is_err());
    }

    #[test]
    fn dotted_keys_in_tables() {
        let mut table = toml::Table::new();
        set(&mut table, "prose.size", Some(toml::Value::Float(18.)));
        set(&mut table, "title", Some(toml::Value::from("Harbour")));
        assert_eq!(get(&table, "prose.size"), Some(&toml::Value::Float(18.)));
        assert_eq!(get(&table, "title").and_then(toml::Value::as_str), Some("Harbour"));
        set(&mut table, "prose.size", None);
        assert_eq!(get(&table, "prose.size"), None);
        assert_eq!(get(&table, "nothing.here"), None);
    }
}
