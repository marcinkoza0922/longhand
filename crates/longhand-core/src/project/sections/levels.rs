//! Serializing `[[manuscript.level]]` edits into `longhand.toml` and
//! converting leaf/parent items during schema changes.

use std::collections::{HashMap, HashSet};

use crate::levels::{Level, Levels};
use crate::manifest::{DRAFT_FORMAT, SERIES_FORMAT, SINGLE_FORMAT};
use crate::scene::SceneMeta;
use crate::structure::schema::Reshaped;
use crate::{Project, Result, Slug};

impl Project {
    /// Migrate custom field answers and scene files when levels convert
    /// between base (leaf text files) and parent (folder) levels.
    pub(super) fn prepare_leaf_conversions(
        &mut self,
        old_levels: &Levels,
        planned: &mut Reshaped,
    ) -> Result<Vec<SceneMeta>> {
        let became_parent: HashSet<Slug> = old_levels
            .iter()
            .filter(|l| old_levels.is_leaf(&l.id) && planned.levels.is_container(&l.id))
            .map(|l| l.id.clone())
            .collect();
        let became_leaf: HashSet<Slug> = planned
            .levels
            .iter()
            .filter(|l| planned.levels.is_leaf(&l.id) && old_levels.is_container(&l.id))
            .map(|l| l.id.clone())
            .collect();

        let mut scene_meta_updates = Vec::new();
        if !became_parent.is_empty() {
            let parent_keys: HashMap<Slug, Vec<String>> = became_parent
                .iter()
                .map(|pid| {
                    let keys = self
                        .manifest
                        .manuscript
                        .fields
                        .iter()
                        .filter(|f| f.on_level(pid))
                        .map(|f| f.key.clone())
                        .collect();
                    (pid.clone(), keys)
                })
                .collect();
            let parent_map: HashMap<Slug, (Slug, String)> = planned
                .structure
                .sections
                .iter()
                .filter(|s| became_parent.contains(&s.level))
                .map(|s| (s.id.clone(), (s.level.clone(), s.title.clone())))
                .collect();
            let mut moved_values: Vec<(Slug, String, serde_json::Value)> = Vec::new();
            for child in &planned.structure.sections {
                let Some(parent_id) = &child.parent else { continue };
                let Some((parent_level, parent_title)) = parent_map.get(parent_id) else { continue };
                if !planned.levels.is_leaf(&child.level) {
                    continue;
                }
                let [scene_id] = child.scenes.as_slice() else { continue };
                let Some(scene) = self.scenes.get(scene_id) else { continue };
                let mut meta = scene.meta().clone();
                let mut touched = false;
                if let Some(keys) = parent_keys.get(parent_level) {
                    for key in keys {
                        if let Some(val) = meta.custom.remove(key) {
                            moved_values.push((parent_id.clone(), key.clone(), val));
                            touched = true;
                        }
                    }
                }
                if meta.title == *parent_title && child.title != meta.title {
                    meta.title = child.title.clone();
                    touched = true;
                }
                if touched {
                    self.check_unchanged_on_disk(scene_id)?;
                    scene_meta_updates.push(meta);
                }
            }
            for (parent_id, key, val) in moved_values {
                if let Some(section) = planned.structure.section_mut(&parent_id) {
                    section.custom.entry(key).or_insert(val);
                }
            }
        }
        if !became_leaf.is_empty() {
            for section in &mut planned.structure.sections {
                if became_leaf.contains(&section.level) && section.scenes.is_empty() {
                    let custom = std::mem::take(&mut section.custom);
                    let title = section.title.clone();
                    let scene_id = self.create_unplaced_scene(&title, "", |meta| {
                        meta.custom = custom;
                    })?;
                    section.scenes.push(scene_id);
                }
            }
        }
        Ok(scene_meta_updates)
    }
}

/// `longhand.toml` with these levels, everything else in it kept as it is.
pub(super) fn with_levels(
    text: &str,
    levels: &Levels,
    replaced: Option<&(Slug, Slug)>,
    stale_books: &[Slug],
) -> std::result::Result<String, toml_edit::TomlError> {
    use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};
    let mut doc: DocumentMut = text.parse()?;
    let old = doc.get("manuscript").and_then(|m| m.get("level")).and_then(Item::as_array_of_tables).cloned();
    let old = old.unwrap_or_default();
    let table = |level: &Level| {
        let lookup = match replaced {
            Some((old_id, new_id)) if new_id == &level.id => old_id.as_str(),
            _ => level.id.as_str(),
        };
        let same = |t: &&Table| t.get("id").and_then(Item::as_str) == Some(lookup);
        let mut table = old.iter().find(same).cloned().unwrap_or_default();
        let set = |table: &mut Table, key: &str, mut now: toml_edit::Value| {
            // With the comment beside the old value.
            if let Some(old) = table.get(key).and_then(Item::as_value) {
                *now.decor_mut() = old.decor().clone();
            }
            table.insert(key, Item::Value(now));
        };
        set(&mut table, "id", level.id.as_str().into());
        set(&mut table, "name", level.name.as_str().into());
        if let Some(parent) = &level.parent {
            set(&mut table, "parent", parent.as_str().into());
        } else {
            table.remove("parent");
        }
        table.remove("required");
        if level.role.is_some() {
            set(&mut table, "role", "manuscript".into());
            table.remove("in_book");
        } else {
            table.remove("role");
            if level.in_book {
                if table.contains_key("in_book") {
                    set(&mut table, "in_book", true.into());
                }
            } else {
                set(&mut table, "in_book", false.into());
            }
        }
        table
    };
    let tables: ArrayOfTables = levels.iter().map(table).collect();
    let mut implicit = Table::new();
    implicit.set_implicit(true);
    let version = if let Some(current) = doc.get("format").and_then(Item::as_integer)
        && current >= i64::from(DRAFT_FORMAT)
    {
        current
    } else if levels.has_manuscripts() {
        i64::from(SERIES_FORMAT)
    } else {
        i64::from(SINGLE_FORMAT)
    };
    if let Some(old) = doc.get_mut("format").and_then(Item::as_value_mut)
        && old.as_integer() != Some(version)
    {
        let mut value = toml_edit::Value::from(version);
        *value.decor_mut() = old.decor().clone();
        *old = value;
    }
    let manuscript = doc.entry("manuscript").or_insert(Item::Table(implicit));
    if let Some(manuscript) = manuscript.as_table_like_mut() {
        if !levels.has_manuscripts() && old.iter().any(|level| level.contains_key("role")) {
            manuscript.remove("books");
        } else if !stale_books.is_empty()
            && let Some(books) = manuscript.get_mut("books").and_then(Item::as_table_like_mut)
        {
            for id in stale_books {
                books.remove(id.as_str());
            }
            if books.is_empty() {
                manuscript.remove("books");
            }
        }
        if levels.needs_tree_flag() {
            manuscript.insert("level_tree", Item::Value(true.into()));
        } else {
            manuscript.remove("level_tree");
        }
        manuscript.insert("level", Item::ArrayOfTables(tables));
    }
    Ok(doc.to_string())
}
