//! Writing the writer's `keymap.toml` for the key binding editor
//! (`docs/design/ui/keymaps.md#the-key-binding-editor-milestone-12`), with
//! `toml_edit`, so the file's comments, order and formatting stay as they
//! were. A change goes into the `[[section]]` for its preset and context,
//! made at the end of the file if there is none.
//!
//! Keys are compared as keystrokes, not as text: `"G"` is `"shift-g"`, and
//! `"leader f"` is `"space f"` when the leader is Space.

use gpui_kit::{Keystroke, OperatingSystem};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

use crate::config::Preset;

/// What a change binds keys to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding<'a> {
    /// A command, by name.
    Command(&'a str),
    /// `false`: unbind what the preset binds there.
    Unbind,
}

/// Which of the writer's sections: those for one preset, or (`None`) those
/// for every preset.
pub type Scope = Option<Preset>;

/// `keys` as GPUI reads them, one keystroke per item (`ctrl-k`, `shift-g`),
/// with `leader` replaced. `None` if a keystroke can't be read.
pub fn normalize(keys: &str, leader: &str) -> Option<Vec<String>> {
    keys.split_whitespace()
        .map(|k| if k == "leader" { leader } else { k })
        .map(|k| Keystroke::parse_with_os(k, OperatingSystem::Linux).ok().map(|k| k.unparse(OperatingSystem::Linux)))
        .collect()
}

/// Whether two ways of writing keys are the same keys.
pub fn same_keys(a: &str, b: &str, leader: &str) -> bool {
    a == b || normalize(a, leader).is_some_and(|a| normalize(b, leader).is_some_and(|b| a == b))
}

/// Whether two contexts are the same: as GPUI parses them, or as written
/// if one doesn't parse.
pub fn same_context(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => match (super::predicate(Some(a)), super::predicate(Some(b))) {
            (Ok(a), Ok(b)) => a == b,
            _ => a.trim() == b.trim(),
        },
        (None, Some(_)) | (Some(_), None) => false,
    }
}

/// `text` with `keys` bound in the section for `scope` and `context`.
/// The same keys written another way in that section are replaced.
pub fn set(
    text: &str,
    scope: Scope,
    context: Option<&str>,
    keys: &str,
    binding: Binding<'_>,
    leader: &str,
) -> Result<String, String> {
    let mut doc = parse(text)?;
    let sections = sections(&mut doc)?;
    let found = sections.iter().position(|s| is_section(s, scope, context));
    let ix = match found {
        Some(ix) => ix,
        None => {
            sections.push(new_section(scope, context));
            sections.len() - 1
        }
    };
    let section = sections.get_mut(ix).ok_or("the section just made is missing")?;
    let bindings = bindings_mut(section)?;
    let same: Vec<String> = bindings.iter().map(|(k, _)| k.to_owned()).filter(|k| same_keys(k, keys, leader)).collect();
    let value = match binding {
        Binding::Command(name) => toml_edit::value(name),
        Binding::Unbind => toml_edit::value(false),
    };
    // Keep the key's place, and the comment after its old value.
    match same.first() {
        Some(old) if old == keys => {
            if let Some(item) = bindings.get_mut(old) {
                let decor = item.as_value().map(|v| v.decor().clone());
                *item = value;
                if let (Some(decor), Some(new)) = (decor, item.as_value_mut()) {
                    *new.decor_mut() = decor;
                }
            }
        }
        _ => {
            for old in &same {
                bindings.remove(old);
            }
            bindings.insert_formatted(&quoted(keys), value);
        }
    }
    Ok(doc.to_string())
}

/// `text` without `keys` in the sections for `scope` and `context`. A
/// section left with no bindings and no comments goes too.
pub fn remove(text: &str, scope: Scope, context: Option<&str>, keys: &str, leader: &str) -> Result<String, String> {
    let mut doc = parse(text)?;
    let sections = sections(&mut doc)?;
    for section in sections.iter_mut().filter(|s| is_section(s, scope, context)) {
        let bindings = bindings_mut(section)?;
        let same: Vec<String> = bindings.iter().map(|(k, _)| k.to_owned()).filter(|k| same_keys(k, keys, leader)).collect();
        for key in same {
            bindings.remove(&key);
        }
    }
    drop_empty(sections);
    Ok(finish(&doc, text))
}

/// `text` without any binding in the sections for `scopes`; sections left
/// empty, with no comments, go too.
pub fn remove_all(text: &str, scopes: &[Scope]) -> Result<String, String> {
    let mut doc = parse(text)?;
    let sections = sections(&mut doc)?;
    for section in sections.iter_mut().filter(|s| scopes.iter().any(|scope| preset_of(s) == Ok(*scope))) {
        bindings_mut(section)?.clear();
    }
    drop_empty(sections);
    Ok(finish(&doc, text))
}

/// The document as text. A removed first section leaves the blank line
/// that came before the next one at the top; it goes too.
fn finish(doc: &DocumentMut, text: &str) -> String {
    let out = doc.to_string();
    if text.starts_with('\n') { out } else { out.trim_start_matches('\n').to_owned() }
}

fn parse(text: &str) -> Result<DocumentMut, String> {
    text.parse().map_err(|e: toml_edit::TomlError| e.to_string())
}

/// The file's `[[section]]`s, made if there are none.
fn sections(doc: &mut DocumentMut) -> Result<&mut ArrayOfTables, String> {
    doc.entry("section")
        .or_insert(Item::ArrayOfTables(ArrayOfTables::new()))
        .as_array_of_tables_mut()
        .ok_or_else(|| "`section` isn't a list of [[section]] tables".to_owned())
}

/// A section's preset; `Err` if it names one that isn't.
fn preset_of(section: &Table) -> Result<Scope, ()> {
    match section.get("preset") {
        None => Ok(None),
        Some(item) => match item.as_str() {
            Some("standard") => Ok(Some(Preset::Standard)),
            Some("helix") => Ok(Some(Preset::Helix)),
            Some("vim") => Ok(Some(Preset::Vim)),
            Some(_) | None => Err(()),
        },
    }
}

fn is_section(section: &Table, scope: Scope, context: Option<&str>) -> bool {
    preset_of(section) == Ok(scope) && same_context(section.get("context").and_then(Item::as_str), context)
}

fn new_section(scope: Scope, context: Option<&str>) -> Table {
    let mut section = Table::new();
    if let Some(context) = context {
        section.insert("context", toml_edit::value(context));
    }
    if let Some(preset) = scope {
        section.insert("preset", toml_edit::value(preset.key()));
    }
    let mut bindings = Table::new();
    bindings.set_implicit(false);
    section.insert("bindings", Item::Table(bindings));
    section
}

/// A section's bindings, made if it has none.
fn bindings_mut(section: &mut Table) -> Result<&mut Table, String> {
    let item = section.entry("bindings").or_insert_with(|| {
        let mut bindings = Table::new();
        bindings.set_implicit(false);
        Item::Table(bindings)
    });
    item.as_table_mut().ok_or_else(|| "a section's `bindings` isn't a table".to_owned())
}

/// Remove sections with no bindings left and nothing the writer wrote
/// about them.
fn drop_empty(sections: &mut ArrayOfTables) {
    let mut ix = 0;
    while let Some(section) = sections.get(ix) {
        let empty = section.get("bindings").and_then(Item::as_table).is_none_or(Table::is_empty);
        if empty && !has_comment(section) {
            sections.remove(ix);
        } else {
            ix += 1;
        }
    }
}

fn has_comment(section: &Table) -> bool {
    let decor = |d: &toml_edit::Decor| {
        [d.prefix(), d.suffix()].into_iter().flatten().any(|raw| raw.as_str().is_some_and(|s| s.contains('#')))
    };
    let bindings_comment = section.get("bindings").and_then(Item::as_table).is_some_and(|t| decor(t.decor()));
    decor(section.decor()) || bindings_comment || section.iter().any(|(k, _)| section.key(k).is_some_and(|k| decor(k.leaf_decor())))
}

/// `"ctrl-n"`: keys are quoted, as the bundled files write them.
fn quoted(keys: &str) -> toml_edit::Key {
    let repr = toml_edit::Value::from(keys).to_string();
    toml_edit::Key::parse(repr.trim()).ok().and_then(|keys| keys.into_iter().next()).unwrap_or_else(|| toml_edit::Key::new(keys))
}

/// Recorded keys as a keymap file writes them: `shift-g` is `G`, and the
/// leader key at the start of a sequence is `leader`.
pub fn written(strokes: &[String], leader: &str) -> String {
    let leader = normalize(leader, leader).and_then(|l| l.into_iter().next());
    strokes
        .iter()
        .enumerate()
        .map(|(ix, stroke)| {
            if ix == 0 && strokes.len() > 1 && leader.as_deref() == Some(stroke.as_str()) {
                return "leader".to_owned();
            }
            match stroke.strip_prefix("shift-") {
                Some(letter) if letter.len() == 1 && letter.chars().all(|c| c.is_ascii_lowercase()) => letter.to_uppercase(),
                Some(_) | None => stroke.clone(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{Binding, remove, remove_all, same_context, same_keys, set, written};
    use crate::config::Preset;

    #[test]
    fn keys_compare_as_keystrokes() {
        assert!(same_keys("G", "shift-g", "space"));
        assert!(same_keys("leader f", "space f", "space"));
        assert!(!same_keys("leader f", "space f", ","));
        assert!(same_keys("ctrl-shift-p", "shift-ctrl-p", "space"));
        assert!(!same_keys("ctrl-k p", "ctrl-k", "space"));
        assert!(same_context(Some("SceneEditor  &&  mode == normal  >  Input"), Some("SceneEditor && mode == normal > Input")));
        assert!(!same_context(Some("Workspace"), None));
    }

    #[test]
    fn recorded_keys_are_written_as_the_presets_write_them() {
        let s = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(written(&s(&["shift-g"]), "space"), "G");
        assert_eq!(written(&s(&["space", "w"]), "space"), "leader w");
        assert_eq!(written(&s(&["space"]), "space"), "space", "the leader alone is itself");
        assert_eq!(written(&s(&["ctrl-k", "shift-p"]), "space"), "ctrl-k P");
        assert_eq!(written(&s(&["ctrl-shift-p"]), "space"), "ctrl-shift-p");
    }

    #[test]
    fn a_change_goes_in_its_section_keeping_the_rest() {
        let text = "# My keys.\n\n[[section]]\ncontext = \"Workspace\"\npreset = \"helix\"\n\n[section.bindings]\n# Save.\n\"g w\" = \"workspace::Save\" # habit\n";
        let out = set(text, Some(Preset::Helix), Some("Workspace"), "g w", Binding::Command("workspace::Checkpoint"), " ").unwrap();
        assert_eq!(out, text.replace("workspace::Save", "workspace::Checkpoint"));
        let out = set(text, Some(Preset::Helix), Some("Workspace"), "ctrl-q", Binding::Unbind, " ").unwrap();
        assert!(out.ends_with("# habit\n\"ctrl-q\" = false\n"), "{out}");
        // Another preset, another section, at the end.
        let out = set(text, Some(Preset::Vim), Some("Workspace"), "g w", Binding::Command("workspace::Save"), " ").unwrap();
        assert!(out.starts_with(text), "{out}");
        assert!(
            out.ends_with("[[section]]\ncontext = \"Workspace\"\npreset = \"vim\"\n\n[section.bindings]\n\"g w\" = \"workspace::Save\"\n"),
            "{out}"
        );
        let out = set("", None, None, "f9", Binding::Command("workspace::Save"), " ").unwrap();
        assert_eq!(out, "[[section]]\n\n[section.bindings]\n\"f9\" = \"workspace::Save\"\n");
    }

    #[test]
    fn the_same_keys_written_another_way_are_replaced() {
        let text = "[[section]]\npreset = \"vim\"\n[section.bindings]\n\"space f\" = \"picker::Scenes\"\n";
        let out = set(text, Some(Preset::Vim), None, "leader f", Binding::Command("picker::Entities"), "space").unwrap();
        assert_eq!(out, "[[section]]\npreset = \"vim\"\n[section.bindings]\n\"leader f\" = \"picker::Entities\"\n");
    }

    #[test]
    fn removing_the_last_binding_removes_the_section_unless_commented() {
        let text = "[[section]]\ncontext = \"Workspace\"\n[section.bindings]\n\"f9\" = \"workspace::Save\"\n";
        assert_eq!(remove(text, None, Some("Workspace"), "f9", " ").unwrap(), "");
        assert_eq!(remove(text, Some(Preset::Vim), Some("Workspace"), "f9", " ").unwrap(), text, "not that preset's");
        let commented = format!("# Mine.\n{text}");
        assert_eq!(remove(&commented, None, Some("Workspace"), "f9", " ").unwrap(), "# Mine.\n[[section]]\ncontext = \"Workspace\"\n[section.bindings]\n");
        let both = "[[section]]\npreset = \"vim\"\n[section.bindings]\n\"a\" = false\n\n[[section]]\n[section.bindings]\n\"b\" = false\n\n[[section]]\npreset = \"helix\"\n[section.bindings]\n\"c\" = false\n";
        let out = remove_all(both, &[Some(Preset::Vim), None]).unwrap();
        assert_eq!(out, "[[section]]\npreset = \"helix\"\n[section.bindings]\n\"c\" = false\n");
    }

    #[test]
    fn a_broken_file_isnt_written() {
        assert!(set("[[section]\n", None, None, "f9", Binding::Unbind, " ").is_err());
        assert!(set("section = 3\n", None, None, "f9", Binding::Unbind, " ").is_err());
    }
}
