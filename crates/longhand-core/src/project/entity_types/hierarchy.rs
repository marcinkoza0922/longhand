//! Codex type hierarchy: parent/subtype traversal, inherited field resolution,
//! automatic ID derivation and sibling uniqueness checks.

use std::collections::HashSet;

use crate::entity::{EntityFile, EntityType, FieldDef, FieldOrigin, ResolvedField, builtins};
use crate::{Error, Project, Result, Slug};

/// Derive the canonical ID for a Codex type from its optional parent and name.
pub(crate) fn derive_type_id(parent: Option<&Slug>, name: &str) -> Result<Slug> {
    let base = Slug::from_title(name)
        .ok_or_else(|| Error::Invalid("A type name needs at least one letter or digit.".into()))?;
    match parent {
        None => Ok(base),
        Some(parent_id) => {
            let combined = format!("{parent_id}-{base}");
            Slug::new(combined.clone()).or_else(|_| {
                Slug::from_title(&combined)
                    .ok_or_else(|| Error::Invalid("A type name needs at least one letter or digit.".into()))
            })
        }
    }
}

impl Project {
    /// Direct child types of `parent`. When `parent` is `None`, returns
    /// top-level types (and any orphaned types whose parent is missing).
    pub fn entity_type_children(&self, parent: Option<&Slug>) -> Vec<(&Slug, &EntityType)> {
        self.entity_types
            .iter()
            .filter(|(id, ty)| match parent {
                Some(p) => ty.parent.as_ref() == Some(p) && id != p,
                None => ty.parent.as_ref().is_none_or(|p| p == id || self.entity_type(p).is_none()),
            })
            .map(|(id, ty)| (id, ty))
            .collect()
    }

    /// Ancestors of `id`, from its direct parent up to the root (cycle-safe).
    pub fn entity_type_ancestors(&self, id: &Slug) -> Vec<Slug> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        seen.insert(id.clone());
        let mut current = id.clone();
        while let Some(parent) = self.entity_type(&current).and_then(|ty| ty.parent.as_ref()) {
            if !seen.insert(parent.clone()) || self.entity_type(parent).is_none() {
                break;
            }
            out.push(parent.clone());
            current = parent.clone();
        }
        out
    }

    /// All descendant subtype IDs of `id` in depth-first tree order (cycle-safe).
    pub fn entity_type_descendants(&self, id: &Slug) -> Vec<Slug> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        seen.insert(id.clone());
        self.collect_descendants(id, &mut seen, &mut out);
        out
    }

    fn collect_descendants(&self, parent: &Slug, seen: &mut HashSet<Slug>, out: &mut Vec<Slug>) {
        let children: Vec<Slug> = self.entity_type_children(Some(parent)).into_iter().map(|(id, _)| id.clone()).collect();
        for child in children {
            if seen.insert(child.clone()) {
                out.push(child.clone());
                self.collect_descendants(&child, seen, out);
            }
        }
    }

    /// Whether `kind` is `ancestor` or a subtype of `ancestor`.
    pub fn entity_type_is_or_subtype_of(&self, kind: &Slug, ancestor: &Slug) -> bool {
        kind == ancestor || self.entity_type_ancestors(kind).iter().any(|a| a == ancestor)
    }

    /// The outermost root type of `id` (or `id` itself if top-level).
    pub fn entity_type_root(&self, id: &Slug) -> Slug {
        self.entity_type_ancestors(id).pop().unwrap_or_else(|| id.clone())
    }

    /// The root type and all of its descendants in tree order.
    pub fn entity_type_family(&self, id: &Slug) -> Vec<Slug> {
        let root = self.entity_type_root(id);
        let mut family = vec![root.clone()];
        family.extend(self.entity_type_descendants(&root));
        family
    }

    /// All entity type IDs in depth-first tree order so every parent always
    /// appears immediately before its child subtypes. When `prefer` is given,
    /// its root family is listed first (and along its ancestor path, the
    /// preferred branch comes first among siblings), without ever placing a
    /// child ahead of its parent.
    pub fn entity_types_in_tree_order(&self, prefer: Option<&Slug>) -> Vec<Slug> {
        let preferred_chain: HashSet<Slug> = match prefer.filter(|id| self.entity_type(id).is_some()) {
            Some(id) => std::iter::once(id.clone()).chain(self.entity_type_ancestors(id)).collect(),
            None => HashSet::new(),
        };
        let mut out = Vec::with_capacity(self.entity_types.len());
        let mut seen = HashSet::with_capacity(self.entity_types.len());
        self.collect_tree_order(None, &preferred_chain, &mut seen, &mut out);
        out
    }

    fn collect_tree_order(
        &self,
        parent: Option<&Slug>,
        preferred_chain: &HashSet<Slug>,
        seen: &mut HashSet<Slug>,
        out: &mut Vec<Slug>,
    ) {
        let mut children: Vec<(Slug, String)> = self
            .entity_type_children(parent)
            .into_iter()
            .map(|(id, ty)| (id.clone(), ty.name.to_lowercase()))
            .collect();
        children.sort_by(|(id_a, name_a), (id_b, name_b)| {
            let pref_a = !preferred_chain.contains(id_a);
            let pref_b = !preferred_chain.contains(id_b);
            (pref_a, name_a, id_a).cmp(&(pref_b, name_b, id_b))
        });
        for (child, _) in children {
            if seen.insert(child.clone()) {
                out.push(child.clone());
                self.collect_tree_order(Some(&child), preferred_chain, seen, out);
            }
        }
    }

    /// Display path for a type, e.g. `"Character"` or `"Character › Main"`.
    pub fn entity_type_breadcrumb(&self, id: &Slug) -> String {
        let mut chain = self.entity_type_ancestors(id);
        chain.reverse();
        chain.push(id.clone());
        chain
            .iter()
            .map(|tid| self.entity_type(tid).map_or(tid.as_str(), |t| t.name.as_str()))
            .collect::<Vec<_>>()
            .join(" › ")
    }

    /// Effective icon for `id`: its own icon if set, otherwise inherited from
    /// its nearest ancestor with an icon.
    pub fn entity_type_effective_icon(&self, id: &Slug) -> Option<&str> {
        if let Some(icon) = self.entity_type(id).and_then(|ty| ty.icon.as_deref()) {
            return Some(icon);
        }
        for ancestor in self.entity_type_ancestors(id) {
            if let Some(icon) = self.entity_type(&ancestor).and_then(|ty| ty.icon.as_deref()) {
                return Some(icon);
            }
        }
        None
    }

    /// All fields of `id` in display order, including built-in and inherited
    /// fields with bidirectional `hidden_fields` / `shown_fields` visibility,
    /// followed by `id`'s own custom fields.
    pub fn entity_type_resolved_fields(&self, id: &Slug) -> Vec<ResolvedField> {
        if self.entity_type(id).is_none() {
            return Vec::new();
        }
        let mut chain = self.entity_type_ancestors(id);
        chain.reverse();
        chain.push(id.clone());

        let mut entries: Vec<ResolvedField> = Vec::new();
        for step_id in chain {
            let Some(ty) = self.entity_type(&step_id) else { continue };
            let is_current = step_id == *id;
            // Snapshot visibility before applying this step's overrides.
            if is_current {
                for entry in &mut entries {
                    entry.inherited_hidden = entry.hidden;
                }
            }
            if let Some(builtin) = builtins::builtin_type(&step_id) {
                for def in &builtin.fields {
                    if !entries.iter().any(|e| e.def.key == def.key) {
                        entries.push(ResolvedField {
                            def: def.clone(),
                            origin: FieldOrigin::BuiltIn {
                                root_id: step_id.clone(),
                                root_name: builtin.name.clone(),
                            },
                            hidden: false,
                            inherited_hidden: false,
                        });
                    }
                }
                for def in &ty.fields {
                    if !entries.iter().any(|e| e.def.key == def.key) {
                        let origin = if is_current {
                            FieldOrigin::Own
                        } else {
                            FieldOrigin::Inherited {
                                ancestor_id: step_id.clone(),
                                ancestor_name: ty.name.clone(),
                            }
                        };
                        entries.push(ResolvedField {
                            def: def.clone(),
                            origin,
                            hidden: false,
                            inherited_hidden: false,
                        });
                    }
                }
            } else {
                for def in &ty.fields {
                    if !entries.iter().any(|e| e.def.key == def.key) {
                        let origin = if is_current {
                            FieldOrigin::Own
                        } else {
                            FieldOrigin::Inherited {
                                ancestor_id: step_id.clone(),
                                ancestor_name: ty.name.clone(),
                            }
                        };
                        entries.push(ResolvedField {
                            def: def.clone(),
                            origin,
                            hidden: false,
                            inherited_hidden: false,
                        });
                    }
                }
            }
            for key in &ty.hidden_fields {
                if let Some(entry) = entries.iter_mut().find(|e| e.def.key == *key) {
                    entry.hidden = true;
                }
            }
            for key in &ty.shown_fields {
                if let Some(entry) = entries.iter_mut().find(|e| e.def.key == *key) {
                    entry.hidden = false;
                }
            }
        }
        entries
    }

    /// Active (non-hidden) effective fields of `id`: visible built-in and
    /// inherited fields followed by `id`'s own custom fields.
    pub fn entity_type_effective_fields(&self, id: &Slug) -> Vec<FieldDef> {
        self.entity_type_resolved_fields(id)
            .into_iter()
            .filter(|f| !f.hidden)
            .map(|f| f.def)
            .collect()
    }

    /// All field definitions inherited from `parent`'s chain (including hidden
    /// ones, since a subtype can re-show a parent-hidden field).
    pub(crate) fn inherited_fields_of_parent(&self, parent: Option<&Slug>) -> Vec<(FieldDef, Slug, String)> {
        let Some(parent_id) = parent else { return Vec::new() };
        let Some(parent_ty) = self.entity_type(parent_id) else { return Vec::new() };
        self.entity_type_resolved_fields(parent_id)
            .into_iter()
            .map(|f| {
                let (origin_id, origin_name) = match f.origin {
                    FieldOrigin::BuiltIn { root_id, root_name } => (root_id, root_name),
                    FieldOrigin::Inherited { ancestor_id, ancestor_name } => (ancestor_id, ancestor_name),
                    FieldOrigin::Own => (parent_id.clone(), parent_ty.name.clone()),
                };
                (f.def, origin_id, origin_name)
            })
            .collect()
    }

    /// A copy of `id`'s [`EntityType`] with its effective (inherited + own)
    /// fields and effective icon populated, ready for sheets, validation and
    /// search indexing.
    pub fn resolved_entity_type(&self, id: &Slug) -> Option<EntityType> {
        let mut ty = self.entity_type(id)?.clone();
        ty.fields = self.entity_type_effective_fields(id);
        ty.icon = self.entity_type_effective_icon(id).map(str::to_owned);
        Some(ty)
    }

    /// All entities whose type is `kind` or any descendant subtype of `kind`,
    /// sorted by name.
    pub fn entities_in_subtree(&self, kind: &Slug) -> Vec<&EntityFile> {
        let mut out: Vec<_> = self
            .entities
            .values()
            .filter(|e| self.entity_type_is_or_subtype_of(&e.meta().kind, kind))
            .collect();
        out.sort_by_key(|e| e.meta().name.to_lowercase());
        out
    }

    /// Verify that `name` does not clash with any sibling type sharing `parent`
    /// (excluding `exclude` when renaming) and return its derived base ID.
    pub fn check_sibling_type_name(
        &self,
        parent: Option<&Slug>,
        name: &str,
        exclude: Option<&Slug>,
    ) -> Result<Slug> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(Error::Invalid("A type needs a name.".into()));
        }
        let name_slug = Slug::from_title(trimmed)
            .ok_or_else(|| Error::Invalid("A type name needs at least one letter or digit.".into()))?;
        let lower = trimmed.to_lowercase();
        for (other_id, other) in &self.entity_types {
            if exclude.is_some_and(|ex| ex == other_id) {
                continue;
            }
            if other.parent.as_ref() != parent {
                continue;
            }
            if other.name.trim().to_lowercase() == lower
                || Slug::from_title(&other.name).as_ref() == Some(&name_slug)
            {
                return Err(Error::Invalid(format!("A type named “{}” already exists here.", other.name)));
            }
        }
        derive_type_id(parent, trimmed)
    }
}
