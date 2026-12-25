# UI, MCP, and docs

Desktop app (`crates/longhand`), MCP server (`crates/longhand-mcp`), and
documentation updates.

## Schemas settings page (`crates/longhand/src/workspace/novel_settings/fields/`)

1. **`fields.rs`**:
   - Simplify `SchemaNode` to:
     ```rust
     #[derive(Debug, Clone, PartialEq, Eq)]
     pub(super) enum SchemaNode {
         Codex,
         CodexType(Slug),
     }
     ```
   - Default `Page::node` to `SchemaNode::Codex`.
   - Update `SchemaNode::from_target` (drop `"project"`, `"scene"`, `"level:*"`,
     `MissingLevel`).
   - Delete `level.rs` (`render_project_root`, `render_level_detail`,
     `render_missing_detail`) and remove manuscript-field paths in `fields.rs`,
     `editor.rs`, `list.rs`, and `field_dialog.rs`.
2. **`tree.rs`**:
   - Render **only** the Codex tree (no Manuscript root, no divider, no
     `Folder`/`Document` rows).
   - On the `Codex` root row: **remove** the `+` ("New Codex type…") button and
     remove drop handling on `CodexRoot` (subtypes can never be promoted to
     top-level).
   - For each top-level built-in type row:
     - Keep `+` ("Add subtype to <Name>") button.
     - **Do not** attach `.on_drag(...)` on built-in top-level types (they
       cannot be reparented).
     - Keep `.on_drag_move(...)` / `.on_drop(...)` so subtypes in the same
       top-level family can be dropped onto it.
   - For subtype rows: keep drag-and-drop and `+` ("Add subtype to <Name>").
3. **`dragging.rs`**:
   - Remove `TreeDrop::CodexRoot` (only `TreeDrop::CodexInto(Slug)` remains).
   - In `resolve_codex_drop`:
     - Return `None` if `builtins::is_builtin_top_level(dragged)`.
     - Return `None` if
       `p.entity_type_root(dragged) != p.entity_type_root(target)`.
   - In `reparent_codex_type`: preserve `hidden_fields` and `shown_fields` for
     keys still present in the new parent's inherited set; drop keys no longer
     inherited.
4. **`codex.rs`**:
   - `codex_delete_block_reason(p, id)`: return
     `Some("Built-in Codex types cannot be deleted".into())` if
     `builtins::is_builtin_top_level(id)`.
   - In `render_codex_root`:
     - Remove the **New type…** button from the header.
     - Update intro copy: *"Shape the types in your Codex. Select a type to
       show or hide built-in fields, add custom fields, or create subtypes."*
     - On each top-level row: omit the **Delete** button entirely; keep **Show
       when empty** checkbox and click-to-select.
   - In `render_codex_type`:
     - On built-in top-level types: omit the **Delete** button; add an **Add
       subtype…** button right beside **Type details…**; show a quiet caption
       (`Built-in type · codex/types/<id>.toml · <usage>`).
     - On subtypes: keep **Type details…**, **Add subtype…**, **Delete**, and
       **Show in binder when empty**.
5. **`list.rs`**:
   - Split the right-hand field view cleanly into two clear sections (or
     clearly badged rows):
     - **Built-in & inherited fields**:
       - Each row shows label, key + kind + origin/visibility caption:
         - Top-level built-in visible: `{key} · {kind} · Built-in`
         - Top-level built-in hidden: `{key} · {kind} · Hidden` (muted text)
         - Subtype visible (inherited visible):
           `{key} · {kind} · Inherited from {origin}`
         - Subtype hidden here: `{key} · {kind} · Hidden on {ty.name}` (muted
           text)
         - Subtype inherited hidden: `{key} · {kind} · Hidden on {origin}`
           (muted text)
         - Subtype re-shown overriding hidden ancestor:
           `{key} · {kind} · Shown (overrides {origin})`
       - Action button: **`Hide`** when `!entry.hidden`, **`Show`** when
         `entry.hidden` — calls `Project::set_entity_field_visible` via
         `Workspace`.
       - No Edit / Delete / drag-reorder on built-in or inherited rows.
     - **Custom fields** (header with **`Add field…`** button):
       - Own custom fields defined on this type: drag-to-reorder, Up/Down,
         **Edit**, **Delete…** as today.
6. **`type_editor.rs`**:
   - When `builtins::is_builtin_top_level(&self.id)`:
     - Show **Name** and **Plural** as read-only text (not editable inputs)
       with a quiet note: *"Built-in type names and folders are fixed."*
     - Keep **Icon** picker and **Show in binder even when empty** checkbox
       editable.
   - When subtype: unchanged (Name, Plural, Icon, Show when empty all
     editable).

## Entity sheet (`crates/longhand/src/sheet.rs` & `crates/longhand/src/sheet/`)

1. **`sheet/travel.rs` & `sheet/render.rs`**:
   - Gate `SheetTravel::build_inner` for `is_location` (or rendering the
     Distances & Travel card in `sheet/render.rs`) on whether the entity's
     resolved type contains an active `FieldKind::Travel` field
     (`ty.fields.iter().any(|f| f.kind == FieldKind::Travel)`).
   - Keep `FieldKind::Travel` skipped in the generic key-value attribute loop
     (just like `FieldKind::Facts` / `FieldKind::Knowledge`) since it renders
     as its dedicated Distances & Travel section.
2. **All other built-in fields** (`first_name`, `last_name`, `aliases`, `race`,
   `appearance`, `appearance_table`, `lexicon`, `relationships` / `Facts`,
   `knowledge`, `summary`):
   - Already driven by `resolved_entity_type(&kind).fields`!
   - Verify:
     - When `first_name` and `last_name` are hidden on `character` (or a
       subtype), `type_has_name_parts` returns `false` and the sheet header
       falls back to editing the single `Name` field cleanly.
     - When `relationships` or `knowledge` or `appearance` is hidden, its
       section disappears from the sheet without deleting underlying
       facts/knowledge/appearance data.
     - When `aliases` is hidden, it disappears from the form without deleting
       existing aliases.
     - Hidden built-in fields must **not** appear under `"Other fields"`
       (`sheet.others`)! **Check `sheet/fields.rs` / `sheet/schema.rs`**: when
       computing `others` (extra frontmatter keys not in `ty.fields`), exclude
       keys that belong to the type's **all** resolved fields (including
       `hidden: true` fields), so hiding a field with an existing value actually
       hides it instead of dumping it into "Other fields"!

## Inspector and planning cleanup (`crates/longhand/src/`)

1. **Add built-in `Location` and `Author` to Inspector**:
   - **Scene Inspector** (`inspector.rs`, `inspector/form.rs`,
     `inspector/editing.rs`, `workspace/inspector.rs`):
     - Extend `SceneInfo` with `inherited_author: String` and
       `locations: Vec<(Slug, String)>` (all Codex `location` + subtype
       entries).
     - Place **Location** (searchable `Select` with "None" + create-on-the-fly
       Location option + arrow button to open the linked Location, matching
       `render_pov`) and **Author** (`Input` with placeholder
       `format!("Inherited: {}", info.inherited_author)` or `"Author"` if
       blank; clearing writes `None`) inside the **More** section alongside
       `Time` and `Threads`.
     - Surface set `Location` name (and overridden `Author` if non-empty) in
       `more_summary` so writers see them at a glance when **More** is
       collapsed.
   - **Section/Folder Inspector** (`inspector/section_threads.rs`,
     `workspace/inspector.rs`):
     - Extend `SectionInfo` with `author: Option<String>` and
       `inherited_author: String`.
     - Add an **Author** text input with placeholder
       `format!("Inherited: {}", info.inherited_author)`; emits
       `InspectorEvent::SectionAuthorChanged { section, author }` → saves to
       `manuscript/structure.toml`.
2. **Retire custom manuscript fields across the app**:
   - Remove `crates/longhand/src/workspace/fields.rs` (custom field
     editing/filtering in workspace) and
     `crates/longhand/src/inspector/fields.rs` (custom field rows in
     Inspector), plus `InspectorEvent::EditField` / `SetBoolField`.
   - Remove `EditSchema` ("Edit folder/document fields…") from Scene and
     Section context menus in
     `crates/longhand/src/workspace/binder_panel/menu.rs`.
   - Remove custom manuscript field columns/chips/filters from:
     - `crates/longhand/src/manuscript/model/` (`custom.rs` / scene filter
       custom conditions)
     - `crates/longhand/src/manuscript/outline/columns.rs` (replace/supplement
       with built-in **Location** and **Author** optional outline columns!)
     - `crates/longhand/src/workspace/split_merge.rs` (drop custom-field
       conflict dialog)
     - `crates/longhand/src/dataset/` & `crates/longhand-core/src/dataset/`
       (remove custom manuscript field attributes; expose built-in scene
       `location` and `author` attributes instead!)
   - Check `crates/longhand/src/workspace/binder_panel/menu.rs`,
     `commands/tables.rs`, `menus/table.rs`, `workspace/palette.rs`,
     `workspace/codex.rs`:
     - Remove top-level **New Codex Type…** (replace with **New Subtype…** that
       picks a parent type first).
     - Omit **Delete…** on built-in top-level `BinderRef::EntityType(id)` rows
       in the binder context menu and `can_delete`.

## New project wizard (`crates/longhand/src/app/new_project/codex_step.rs`)

- Update Step 3 (**Codex**):
  - List the 16 built-in top-level types (with checkboxes toggling
    `show_when_empty` — initial binder visibility, **not** deleting the type!)
    plus any preset-suggested subtypes nested underneath (whose checkboxes
    toggle whether that starter subtype is created).
  - Update helper copy: *"All 16 Codex categories are always available. Choose
    which ones start visible in the binder and optionally add starter
    subtypes:"*
  - Update the bottom add bar: include a parent-type dropdown (`Select` over
    the 16 built-ins, defaulting to `Concept`) + subtype name input + **Add
    subtype** button.

## MCP server (`crates/longhand-mcp`)

1. **`upsert_entity_type`** (`crates/longhand-mcp/src/tools/writing.rs`,
   `crates/longhand-mcp/src/write.rs`, `crates/longhand-core/src/agent.rs`):
   - When creating a new type (`existing.is_none()`): require non-empty
     `parent` pointing to an existing type; reject attempts to create a
     top-level type with a clear message listing the 16 built-in top-level IDs.
   - Accept `hidden_fields` (array of strings) and `shown_fields` (array of
     strings, subtypes only); remove `disabled_fields`.
   - When updating a built-in top-level type:
     - Keep `name`, `plural`, `parent = None` locked to the built-in
       definition.
     - `fields` represents **custom fields** (any built-in field keys passed
       in `fields` that match the built-in definition are ignored/preserved
       automatically; attempting to redefine a built-in key with a different
       kind returns a clear error).
     - Never delete built-in fields; direct the agent to use `hidden_fields` to
       hide them.
2. **`read_scene` & `list_structure`** (`crates/longhand-mcp/src/read/`):
   - Include `location` and `author` (plus `effective_author` when inherited)
     in scene/section read output.
   - Remove `manuscript.fields` schema listing and retire manuscript
     custom-field proposal tools (`propose_field_value`,
     `propose_field_definition` in `crates/longhand-mcp/src/tools/views.rs` if
     solely for manuscript custom fields — keep Codex tools intact).
3. **`crates/longhand-core/src/defaults/agents.md`**:
   - Document the 16 hardcoded top-level Codex types, bidirectional
     `hidden_fields`/`shown_fields`, subtype-only creation, and built-in scene
     `location` & `author`.

## Docs and user manual updates

Update in the same change (respecting `AGENTS.md` word limits and link
checks):
- `docs/design/sections/codex.md` — document the 16 hardcoded top-level types
  (`Race`, `Creature`, `Plant`, `Magic`, `Technology`, `Culture`, etc.),
  bidirectional Show/Hide visibility, and subtype-only creation/deletion.
- `docs/design/sections/manuscript-levels.md` — remove references to
  Folder/Document custom planning fields; note built-in `location` and `author`.
- `docs/design/ui/novel-settings.md` — Schemas page is Codex-only; document
  built-in Show/Hide vs custom fields.
- `docs/design/improvements/manuscript-fields.md` — mark custom manuscript
  fields as retired/superseded by built-in `location` and `author`.
- `crates/longhand/manual/`:
  - `codex.md` (16 built-in categories, hiding/showing fields, creating
    subtypes)
  - `settings.md` & `configuration.md` (Schemas page)
  - `structure.md` & `files.md` (`location` and `author` on scenes/folders,
    `codex/types/*.toml` overlay format)
