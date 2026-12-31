//! Keep the writer's Codex choices independent of the starter suggestions.

use std::collections::BTreeMap;

use longhand_core::Slug;
use longhand_core::entity::{EntityType, GenrePreset, WorldSetting, builtins, codex_preset_types};

pub(super) struct CodexTypes {
    preset: Vec<(Slug, EntityType)>,
    custom: Vec<(Slug, EntityType)>,
    // A suggestion can disappear for a genre and return when switching back.
    // Only explicit choices override new defaults (docs/spec/project.md#project-003).
    overrides: BTreeMap<Slug, bool>,
}

impl CodexTypes {
    pub(super) fn new(genre: GenrePreset, world: WorldSetting) -> Self {
        Self { preset: codex_preset_types(genre, world), custom: Vec::new(), overrides: BTreeMap::new() }
    }

    pub(super) fn change_preset(&mut self, genre: GenrePreset, world: WorldSetting) {
        self.preset = codex_preset_types(genre, world);
        self.preset.retain(|(id, _)| !self.custom.iter().any(|(custom_id, _)| custom_id == id));
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &(Slug, EntityType)> {
        self.preset.iter().chain(&self.custom)
    }

    pub(super) fn add(&mut self, id: Slug, ty: EntityType) {
        // A previously unchecked suggestion may have used the same ID.
        self.overrides.remove(&id);
        self.custom.push((id, ty));
    }

    pub(super) fn set_enabled(&mut self, id: Slug, enabled: bool) {
        self.overrides.insert(id, enabled);
    }

    /// For built-ins the checkbox controls visibility. For starter subtypes
    /// it controls creation, even if the parent starts hidden in the binder.
    pub(super) fn enabled(&self, id: &Slug, ty: &EntityType) -> bool {
        self.overrides.get(id).copied().unwrap_or_else(|| ty.parent.is_some() || ty.is_shown_when_empty(id))
    }

    pub(super) fn selected(&self) -> Vec<(Slug, EntityType)> {
        self.iter()
            .filter_map(|(id, ty)| {
                let enabled = self.enabled(id, ty);
                if builtins::is_builtin_top_level(id) {
                    let mut ty = ty.clone();
                    ty.show_when_empty = Some(enabled);
                    Some((id.clone(), ty))
                } else {
                    enabled.then(|| (id.clone(), ty.clone()))
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use longhand_core::entity::custom_entity_subtype;

    use super::*;

    #[test]
    fn a_suggestion_can_leave_and_return_without_overwriting_the_writers_choices() {
        let mut types = CodexTypes::new(GenrePreset::General, WorldSetting::SecondaryWorld);
        let lore = Slug::new("concept-lore").unwrap();
        types.set_enabled(lore.clone(), false);
        types.change_preset(GenrePreset::General, WorldSetting::RealWorld);
        assert!(!types.iter().any(|(id, _)| id == &lore));
        types.change_preset(GenrePreset::Fantasy, WorldSetting::SecondaryWorld);
        assert!(types.iter().any(|(id, _)| id == &lore));
        assert!(!types.selected().iter().any(|(id, _)| id == &lore));

        types.change_preset(GenrePreset::General, WorldSetting::RealWorld);
        let (id, custom) =
            custom_entity_subtype(Slug::new("concept").unwrap(), lore.clone(), "Lore", Slug::new("lores").unwrap());
        types.add(id, custom);
        types.change_preset(GenrePreset::Fantasy, WorldSetting::SecondaryWorld);
        assert_eq!(types.iter().filter(|(id, _)| id == &lore).count(), 1);
        let (_, ty) = types.selected().into_iter().find(|(id, _)| *id == lore).unwrap();
        assert_eq!(ty.plural.as_str(), "lores");
        assert!(ty.fields.is_empty());
    }
}
