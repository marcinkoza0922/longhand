# Manuscript metadata and field visibility

Core (`crates/longhand-core`) design for built-in `location` and `author`,
removing custom manuscript fields, `FieldKind::Travel`, bidirectional field
visibility, overlay load/save/refresh invariants, and genre presets.

## Built-in `location` and `author` on manuscript items

### `SceneMeta` (`crates/longhand-core/src/scene.rs`)

Add two optional fields to `SceneMeta`:
```rust
/// Optional Codex location (or subtype) where this scene takes place.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub location: Option<Slug>,
/// Optional author override for this scene; inherits from enclosing folder,
/// manuscript byline, or project author when omitted.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub author: Option<String>,
```
- Initialize both to `None` in `SceneMeta::new`.
- Verify `crates/longhand-core/src/scene/html.rs` serializes/deserializes them
  cleanly in scene frontmatter (it uses serde on `SceneMeta`, so verify
  round-trip tests including whitespace trimming/clearing to `None`).
- **Remove** `pub custom: crate::fields::Values` from `SceneMeta`.

### `Section` (`crates/longhand-core/src/structure.rs`)

Add one optional field to `Section`:
```rust
/// Optional author override for this folder and its descendants.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub author: Option<String>,
```
- **Remove** `pub custom: crate::fields::Values` from `Section`.

### Remove custom manuscript fields from Core

- Remove `fields: Vec<Field>` (`[[manuscript.field]]`) from
  `ManuscriptManifest` (`crates/longhand-core/src/manifest.rs`).
- Remove `crates/longhand-core/src/project/fields.rs` and custom-manuscript-field
  paths in `project/planning.rs`, `project/sections.rs`,
  `project/split_merge.rs`, `project/entity_types.rs`,
  `project/entity_types/delete.rs`, `search/corpus.rs`,
  `dataset/catalogue.rs`, and `dataset/evaluate.rs`.
- Remove `FieldKind::MANUSCRIPT` from `crates/longhand-core/src/fields.rs`
  (simplify `fields.rs` to serve Codex field definitions only, or move
  Codex-only helpers cleanly).

### Author inheritance helpers (`crates/longhand-core/src/project.rs` or `project/sections.rs`)

Add explicit inheritance helpers on `Project`:
- `pub fn inherited_author_for_section(&self, section_id: &Slug) -> String`:
  1. Walk `self.structure.ancestors(section_id)` from **nearest parent up to
     root**: return the first non-empty trimmed `ancestor.author`.
  2. If in a multi-manuscript project and the section belongs to a book with a
     non-empty effective `byline` (`BookSettings` / `manuscript_settings`),
     return that `byline`.
  3. Fall back to `self.manifest.export.byline` if non-empty, else
     `self.manifest.author` (empty string if none set).
- `pub fn effective_author_for_section(&self, section_id: &Slug) -> String`:
  - Returns `section.author` if non-empty, else
    `self.inherited_author_for_section(section_id)`.
- `pub fn inherited_author_for_scene(&self, scene_id: &Slug) -> String`:
  - If `self.structure.section_of(scene_id)` is `Some(sec)`:
    - If `sec` is the scene's own document wrapper (`sec.scenes == [scene_id]`
      and `sec.is_file(self.levels())`), check `sec.author` (if non-empty) then
      `self.inherited_author_for_section(&sec.id)`.
    - Otherwise call `self.effective_author_for_section(&sec.id)`.
  - If unplaced, fall back to `export.byline` → `manifest.author`.
- `pub fn effective_author_for_scene(&self, scene_id: &Slug, pending: Option<&SceneMeta>) -> String`:
  - Check `pending` (or saved `scene.meta()`)'s `author` first; if
    empty/`None`, call `self.inherited_author_for_scene(scene_id)`.

### Reference tracking and travel audit

- `crates/longhand-core/src/world/audit.rs` (around line 121):
  - Read scene location directly from `scene.meta().location` (no `custom`
    fallback).
- `crates/longhand-core/src/entity.rs` (`Reference` enum):
  - Add `SceneLocation(Slug)` alongside `ScenePov(Slug)` (search for all
    `Reference::ScenePov` matches and update exhaustively:
    `project/entities.rs` `entity_uses`, `workspace/inspector.rs`
    `"Location of <Scene>"`, deletion impact checks, rename cascades).
- When renaming/deleting a Location entity, update or report
  `SceneMeta::location` references the same way `SceneMeta::pov` is handled.

### Split and merge (`crates/longhand-core/src/project/split_merge.rs`)

- On split: copy `location` and `author` to the second scene so both halves
  keep the scene's setting/author.
- On merge: if the first scene lacks `location` or `author`, adopt the second
  scene's value. Remove all custom-field conflict detection/retargeting code.

## New `FieldKind::Travel` (`crates/longhand-core/src/fields.rs`)

Add `Travel` to `FieldKind`:
- Variant: `FieldKind::Travel` (`#[serde(rename = "travel")]`, key `"travel"`,
  label `"Distances & travel"`).
- Add to `FieldKind::ALL` (now 19 variants).
- `is_codex_only(self)` returns `true` for `Self::Travel`.
- `supports_multiple(self)` returns `false`.
- **Important**: Search for `FieldKind::Lexicon` across the entire workspace
  to locate every exhaustive `match` on `FieldKind` (core validation/display,
  sheet controls/render/schema, MCP tools, search corpus, datasets, field
  dialog).
- In the custom field dialog
  (`crates/longhand/src/workspace/novel_settings/fields/field_dialog.rs` or
  `editor.rs`): do **not** offer `FieldKind::Travel` (or `Appearance`,
  `AppearanceTable`, `Lexicon`, `Knowledge`) as creatable custom field kinds if
  those are built-in-only — keep `Travel` built-in only on `location`.

## Bidirectional field visibility (`hidden_fields` & `shown_fields`)

### `EntityType` struct (`crates/longhand-core/src/entity.rs`)

Replace `disabled_fields` cleanly with (no serde alias needed):
```rust
/// Keys of built-in or inherited fields hidden on this type.
#[serde(default, skip_serializing_if = "Vec::is_empty")]
pub hidden_fields: Vec<String>,
/// Keys of ancestor-hidden fields explicitly re-shown on this subtype.
#[serde(default, skip_serializing_if = "Vec::is_empty")]
pub shown_fields: Vec<String>,
```

### `ResolvedField` struct (`crates/longhand-core/src/entity.rs`)

Update `ResolvedField` so UI and core have exact metadata:
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldOrigin {
    /// Built-in field defined by a hardcoded top-level type (cannot be deleted).
    BuiltIn { root_id: Slug, root_name: String },
    /// Custom field defined directly on this type (can be edited, reordered, deleted).
    Own,
    /// Custom field inherited from an ancestor type.
    Inherited { ancestor_id: Slug, ancestor_name: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedField {
    pub def: FieldDef,
    pub origin: FieldOrigin,
    /// Effective visibility on this type.
    pub hidden: bool,
    /// Whether visibility differs from what the parent chain supplied
    /// (for UI badges like "Hidden on Character" vs "Shown · overrides Character").
    pub inherited_hidden: bool,
}
```

### Resolution algorithm (`crates/longhand-core/src/project/entity_types/hierarchy.rs`)

Implement `entity_type_resolved_fields(&self, id: &Slug) -> Vec<ResolvedField>`:
1. Build ancestor chain from outermost root down to `id`:
   `chain = [root, ..., parent, id]`.
2. Maintain an ordered `Vec<Entry>` where
   `Entry { def: FieldDef, origin: FieldOrigin, hidden: bool, inherited_hidden: bool }`.
3. For each `step_id` in `chain`:
   - Let `ty = self.entity_type(&step_id)`.
   - Determine if `step_id` is a built-in top-level type
     (`builtins::builtin_type(&step_id)`).
   - Snapshot `inherited_hidden = entry.hidden` for all existing entries before
     applying `step_id`'s visibility overrides (only meaningful on the final
     step `step_id == id`).
   - Add fields defined at `step_id`:
     - If `step_id` is a built-in top-level type:
       - First, all built-in fields from `builtins::builtin_type(&step_id).fields`
         with `origin = FieldOrigin::BuiltIn { root_id, root_name }`,
         `hidden = false`, `inherited_hidden = false`.
       - Then, any custom (non-built-in) fields in `ty.fields`:
         - If `step_id == id`, `origin = FieldOrigin::Own`; else
           `origin = FieldOrigin::Inherited { ancestor_id: step_id, ancestor_name: ty.name }`.
     - Else (subtype):
       - Add each `def` in `ty.fields` (skip if key already present):
         `origin = Own` if `step_id == id`, else `Inherited`.
   - Apply `ty.hidden_fields`: for every key in `ty.hidden_fields`, set
     `entry.hidden = true`.
   - Apply `ty.shown_fields`: for every key in `ty.shown_fields`, set
     `entry.hidden = false`.
4. `entity_type_effective_fields(id)` returns all `ResolvedField`s where
   `!f.hidden`, mapped to `f.def`.

### Toggle state machine (Show / Hide)

Add a clean method on `Project` (or helper in `entity_types.rs`) so UI and MCP
share identical logic:
`pub fn set_entity_field_visible(&mut self, id: &Slug, key: &str, visible: bool) -> Result<()>`
- Check `inherited_hidden` for `key` on `id` (for a top-level type,
  `inherited_hidden = false` since built-in fields default to visible; for a
  subtype, check its parent's effective visibility for `key`).
- Remove `key` from both `ty.hidden_fields` and `ty.shown_fields`.
- If `visible` is `false` and `!inherited_hidden`: push `key` to
  `ty.hidden_fields`.
- If `visible` is `true` and `inherited_hidden`: push `key` to
  `ty.shown_fields`.
- (If `visible == !inherited_hidden`, leaving both lists without `key` cleanly
  restores inheritance!)
- Validate & save via `save_entity_type`.

## Built-in overlay loading, refreshing, saving and invariants

### `merge_builtin_type(id: &Slug, on_disk: Option<EntityType>) -> EntityType`

In `crates/longhand-core/src/entity/builtins.rs`:
Given a built-in top-level `id` and optional parsed `EntityType` from
`codex/types/<id>.toml`:
1. Start from `base = builtin_definition(id)`.
2. If `on_disk` is `None`: return `base`.
3. If `on_disk` is `Some(disk)`:
   - Keep **immutable** fields from `base`: `id = Some(id.clone())`,
     `name = base.name`, `plural = base.plural`, `parent = None`,
     `no_auto_link = base.no_auto_link`.
   - Keep **customizable** metadata from `disk`:
     `icon = disk.icon.or(base.icon)`,
     `show_when_empty = disk.show_when_empty`,
     `hidden_fields = disk.hidden_fields`, `shown_fields = Vec::new()`
     (top-level types have no ancestors to override), `extra = disk.extra`.
   - Merge `fields`: start with `base.fields` (authoritative built-in field
     definitions in canonical order), then append every field in `disk.fields`
     whose `key` is **not** in `base.fields` (preserving custom fields and
     their order).

### Where `merge_builtin_type` must be called

1. **`Project::load_codex`** (`crates/longhand-core/src/project/entities/load.rs`):
   - Read all `*.toml` files in `codex/types/` into a map.
   - For every built-in top-level ID in `builtins::BUILTIN_IDS`: pop from the
     map and push `(id, merge_builtin_type(&id, disk))`.
   - For every remaining `(id, ty)` in the map:
     - If `ty.parent.is_some()`: push `(id, ty)` as a subtype.
     - If `ty.parent.is_none()`: report a `Problem` (top-level Codex types are
       built-in; unknown top-level `.toml` skipped).
   - Sort `self.entity_types`.
2. **`Project::refresh_entity_types`** (`crates/longhand-core/src/project/refresh/codex.rs`):
   - **Never evict** a built-in top-level type if its `.toml` file is deleted on
     disk — instead reset it to `merge_builtin_type(id, None)` and mark
     `changes.entity_types` if it changed!
   - When a built-in `.toml` file changes on disk, merge via
     `merge_builtin_type(&id, Some(parsed))` before comparing with `same_toml`.
   - Reject unknown non-builtin files with `parent.is_none()` as a `Problem`.
3. **`Project::save_entity_type`** (`crates/longhand-core/src/project/entity_types.rs`):
   - If `builtins::is_builtin_top_level(id)`:
     - On-disk conflict check: read `codex/types/<id>.toml` **if it exists**
       (missing file is `None`, not an error), compute
       `saved = merge_builtin_type(id, on_disk)`, and compare `saved != current`.
     - Reject any attempt to set `parent.is_some()`, change `name`, or change
       `plural`.
     - Normalize `ty` via `merge_builtin_type(id, Some(ty))` for in-memory
       state, and write a clean TOML file containing `name`, `plural`, `icon`,
       `show_when_empty`, `hidden_fields`, `extra`, and **only custom
       (non-built-in) `[[field]]`s** so built-in definitions never drift in
       project files (and `merge_builtin_type` re-injects built-in fields
       identically on every load and conflict check).
     - Ensure `codex/<plural>/` directory exists on save if not already created.
4. **`Project::create_entity_subtype`** (`crates/longhand-core/src/project/entity_types.rs`):
   - Require `parent: &Slug` (return
     `Error::Invalid("top-level Codex types are built in; create a subtype under an existing type")`
     if somehow omitted).
   - Remove `create_entity_type` (all callers create subtypes under a parent).
5. **`Project::validate_entity_type`** (`crates/longhand-core/src/project/entity_types.rs`):
   - For built-in top-level types:
     - `parent` must be `None`, `name` and `plural` must match the built-in
       definition.
     - Reject any custom field whose `key` collides with a built-in field key
       of that type (or `RESERVED_KEYS`).
     - Reject `shown_fields` being non-empty on a top-level type.
   - For subtypes:
     - `parent` must be `Some(p)` where `p` exists (and no cycle).
     - Reparenting check: if `id` already exists with a parent, verify
       `entity_type_root(&new_parent) == entity_type_root(id)` (subtypes cannot
       cross top-level families, e.g. Character → Location).
     - Reject any `own` field whose `key` collides with any built-in or
       inherited field key from its ancestor chain (including hidden ones,
       because hidden fields can be re-shown).
     - Allow `hidden_fields` and `shown_fields` to reference any built-in or
       inherited key from the ancestor chain; ensure no key appears in both
       `hidden_fields` and `shown_fields`.
     - Keep the single-`FieldKind::Knowledge` invariant checked against **all**
       resolved fields (even hidden ones, so re-showing a hidden Knowledge
       field can never create a second one).
6. **`Project::delete_entity_type_with`** (`crates/longhand-core/src/project/entity_types/delete.rs`):
   - Immediately return
     `Err(Error::Invalid(format!("{} is a built-in Codex type and cannot be deleted.", old_ty.name)))`
     if `builtins::is_builtin_top_level(id)`.
   - Keep full deletion support (empty or reassign/move-to-notes/delete
     entries) for **subtypes**.
7. **`Project::create_with_levels_and_specials`** (`crates/longhand-core/src/project.rs`):
   - Always materialize the 16 built-in top-level types + 3 default character
     subtypes (`character-main`, `character-supporting`, `character-minor`),
     applying any preset overrides (`show_when_empty`, extra starter subtypes)
     cleanly.

## Presets (`crates/longhand-core/src/entity/presets.rs`)

Refactor `codex_preset_types(genre: GenrePreset, world: WorldSetting) -> Vec<(Slug, EntityType)>`:
- Always start with all 16 built-in top-level types + the 3 default character
  subtypes (`character-{main,supporting,minor}`).
- **Never delete** any built-in top-level type (remove the old
  `GenrePreset::Nonfiction` `types.retain(...)` and `person` hack — Nonfiction
  uses `character`, `location`, `event`, `institution`, `concept`, etc.).
- Apply per-genre/world customization purely via `show_when_empty = Some(true)`
  on relevant built-ins and optional **starter subtypes**:
  - **General + RealWorld**: defaults (`character`, `location`, `event` visible
    when empty).
  - **General + SecondaryWorld**: set `show_when_empty = Some(true)` on
    `polity`, `culture`, `race`, `language`; add subtype `concept-lore` (`Lore`,
    parent `concept`, fields: `era` text).
  - **Fantasy**: set `show_when_empty = Some(true)` on `magic`, `race`,
    `creature`, `plant`, `polity`, `culture` (if SecondaryWorld); add subtype
    `concept-lore` (`Lore`, parent `concept`) if SecondaryWorld.
  - **Sci-Fi**: set `show_when_empty = Some(true)` on `technology`, `vehicle`,
    `race`, `creature`, `polity`; add subtype `vehicle-starship` (`Starship`,
    parent `vehicle`).
  - **Mystery**: set `show_when_empty = Some(true)` on `item`, `faction`; add
    subtypes `item-clue` (`Clue`, parent `item`, fields: `status` enum
    `["Unexamined", "Investigating", "Verified", "Red herring"]`, `found_at`
    ref `location`, `linked_to` ref `character`) and `concept-lead` (`Lead`,
    parent `concept`, fields: `status` enum `["Open", "Dead end", "Solved"]`).
  - **Historical**: set `show_when_empty = Some(true)` on `polity`,
    `institution`, `culture`; add subtype `concept-period-note` (`Period Note`,
    parent `concept`, fields: `year` text, `source` text) and if SecondaryWorld
    `concept-alternate-history` (`Alternate History`, parent `concept`, fields:
    `divergence` text, `consequences` longtext).
  - **Nonfiction**: set `show_when_empty = Some(true)` on `institution`,
    `concept`; add subtype `concept-source` (`Source`, parent `concept`,
    fields: `author` text, `year` text, `citation` text).
- Update `GenrePreset::description` and `WorldSetting::description` to match.
- Replace `custom_entity_type` with
  `custom_entity_subtype(parent: Slug, id: Slug, name: &str, plural: Slug) -> (Slug, EntityType)`.
