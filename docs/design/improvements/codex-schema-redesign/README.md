# Codex schema redesign and manuscript field simplification

Implementation specification for removing custom manuscript fields, adding
built-in scene/folder `location` and `author` fields, hardcoding the 16
top-level Codex entity types (including `Race`, `Creature`, `Plant`, `Magic`,
`Technology`, and `Culture`), and supporting bidirectional Show/Hide visibility
for built-in and inherited fields.

## Parts

- [Manuscript metadata and field visibility](manuscript-and-visibility.md): built-in `location` and `author`, removing `[[manuscript.field]]` and `custom`, `FieldKind::Travel`, `hidden_fields`/`shown_fields` resolution, overlay load/save/refresh invariants, and genre presets.
- [Built-in Codex types](builtin-types.md): the 16 fixed top-level types, updated and new default TOML definitions, and binder visibility rules for default subtypes.
- [UI, MCP, and docs](ui-mcp-and-docs.md): Schemas settings page, Entity Sheet, Inspector and planning cleanup, New Project wizard, MCP tools, `AGENTS.md`, and manual updates.

## Goals and decisions

1. **Remove manuscript schema management & custom manuscript fields completely**
   (`[[manuscript.field]]`, `SceneMeta::custom`, `Section::custom`,
   `project/fields.rs`, and all custom-field UI, filters, columns, datasets,
   split/merge prompts, and MCP proposals). **No backwards-compatibility
   fallbacks are needed** — Longhand is pre-release and has no external users
   yet.
2. **Add two built-in optional manuscript metadata fields**:
   - `location: Option<Slug>` on scenes (`SceneMeta`), referencing a Codex
     `location` (or subtype) and feeding `world::audit::audit_travel` directly.
   - `author: Option<String>` on scenes (`SceneMeta`) and folders (`Section`),
     inheriting `Scene → ancestor Folder(s) → Manuscript byline → Project author`
     when blank.
3. **Hardcode 16 fixed top-level Codex entity types** (plus the existing
   built-in **Calendars** section):
   - `character`, `location`, `event`, `polity`, `institution`, `faction`,
     `item`, `vehicle`, `race`, `creature`, `plant`, `language`, `magic`,
     `technology`, `culture`, `concept`.
   - Top-level types have **fixed** `id`, `name`, `plural`, and built-in field
     definitions; they cannot be created, renamed, deleted, or reparented.
   - Writers (and agents via proposals) can create, rename, reparent (within
     the same top-level family), and delete **arbitrary subtypes** at any
     nesting depth, and add/edit/reorder/delete **custom fields** on both
     top-level types and subtypes.
4. **Bidirectional Show/Hide for built-in and inherited fields**:
   - Built-in fields on top-level types (including Location's **Distances &
     Travel**, Character's `first_name`/`last_name`, `appearance`, `knowledge`,
     `relationships`, etc.) cannot be deleted, only **hidden or shown**.
   - Subtypes inherit visibility from their parent chain and can **both hide** a
     parent-visible field **and re-show** a parent-hidden field.
   - Hidden fields are omitted from the Entity Sheet UI, while any stored
     values remain untouched on disk and underlying capabilities remain intact.
5. **Split `Species` into three dedicated top-level types** (clean break —
   delete `species.toml` and rename `species` → `race` everywhere):
   - **`Race`** (`race`, plural `races`, binder label **Races**) — sapient
     peoples/species; carries `appearance_table`, `default_travel_mode`, and
     links from `Character.race`.
   - **`Creature`** (`creature`, plural `creatures`, binder label
     **Creatures**) — animals, monsters, mounts, spirits, constructs; carries
     habitat, climate, diet, size/mass, traits.
   - **`Plant`** (`plant`, plural `plants`, binder label **Plants**) — flora,
     herbs, crops, trees, fungi; carries habitat, climate, uses & properties.

## Repository rules and lints

Before touching code, respect every rule in `AGENTS.md`:
- Every `.rs` file **≤ 500 lines** and starts with a `//!` doc comment. Split
  cleanly into submodules rather than exceeding 500 lines.
- **No `unwrap()` / `panic!`** outside tests (return `Result` or
  `.expect("reason")`).
- **No `as` casts** (`From`/`TryFrom`/`longhand_core::num::LossyFrom`).
- **Exhaustive enum matches** (no `_` wildcard arm on project enums like
  `FieldKind`, `SchemaNode`, etc.).
- **No `#[allow(...)]`** — use `#[expect(lint, reason = "...")]` only when
  unavoidable.
- **No `let _ =`** — handle errors, `.detach()` GPUI tasks, or comment +
  `.ok();`.
- **No indexing/slicing** (`v[i]`, `&s[a..b]`) — use `.get()`, iterators, slice
  patterns.
- Update `docs/design/` and `crates/longhand/manual/` in the same change (docs
  ≤ 2,000–3,000 words; every `docs/` directory keeps its `README.md` index
  accurate; all markdown links/anchors resolve).
- Final gates:
  ```sh
  cargo nextest run --profile agent
  cargo xtask lint
  cargo lint-rs
  ```

## Recommended phased execution order

Execute and run `cargo nextest run --profile agent` after **each phase**:

1. **Phase A (Core — Manuscript metadata & cleanup)**: Add
   `SceneMeta::location`, `SceneMeta::author`, `Section::author`, inheritance
   helpers, `Reference::SceneLocation`, and `world::audit` wiring; remove
   `Manifest::manuscript.fields`, `SceneMeta::custom`, `Section::custom`,
   `project/fields.rs`, and core custom-manuscript-field plumbing + unit tests.
2. **Phase B (Core — Built-in Codex types & visibility)**: Add
   `FieldKind::Travel`, `builtins.rs`, new TOMLs (`race`, `creature`, `plant`,
   `magic`, `technology`, `culture`, updated `character`/`location`/`language`,
   removed `species`), rename `SPECIES_KEY` → `RACE_KEY` in `appearance.rs`,
   rename `disabled_fields` → `hidden_fields` + add `shown_fields`,
   `merge_builtin_type`,
   `load_codex`/`refresh_entity_types`/`save_entity_type`/`delete_entity_type_with`/`validate_entity_type`
   updates, `presets.rs` refactor + core unit tests.
3. **Phase C (MCP & `AGENTS.md`)**: Update `upsert_entity_type`,
   `read_scene`/`list_structure`, retire manuscript custom-field MCP tools,
   update `defaults/agents.md` + MCP tests.
4. **Phase D (Desktop UI — Schemas, Sheet, Wizard, Binder)**: Make Schemas
   Codex-only, implement Show/Hide UI for built-in/inherited fields, lock
   top-level `TypeEditor` & binder/tree drag/delete, gate `SheetTravel` on
   `FieldKind::Travel`, exclude hidden built-in fields from `sheet.others`,
   update New Project Step 3, add icon-bundled test in `assets.rs`.
5. **Phase E (Desktop UI — Inspector & retire custom manuscript fields)**: Add
   `Location` and `Author` to Scene/Folder Inspector (and Outline columns),
   remove custom manuscript field UI/filters/columns/datasets/split-merge
   prompts.
6. **Phase F (Docs, Manual & Full Verification)**: Update design docs + manual,
   fix/update affected tests, verify with:
   - `cargo nextest run --profile agent`
   - `cargo xtask lint`
   - `cargo lint-rs`
   - Headless screenshot check of **Manuscript settings › Schemas** and
     **Entity Sheet** via `cargo xtask shot`.

## Existing tests expected to need updates

- `crates/longhand-core/src/project/tests/scenes.rs` — default type count
  changes to 16 top-level + 3 default character subtypes = 19.
- `crates/longhand-core/src/entity/tests.rs` &
  `crates/longhand-core/src/entity/appearance.rs` &
  `crates/longhand/src/workspace/tests/appearance.rs` — update `species`
  references cleanly to `race`.
- `crates/longhand-core/src/project/tests/entity_types.rs` — tests that create
  or delete top-level types (`character`, `location`, `species`, `ship`, etc.)
  must now test subtypes (e.g., `character-custom`, `vehicle-ship`) plus new
  tests asserting top-level creation/deletion/rename/cross-family reparenting
  are refused, bidirectional `hidden_fields`/`shown_fields` inheritance works,
  and deleting a built-in `.toml` on disk restores defaults on refresh.
- `crates/longhand-core/src/project/refresh/tests/external.rs` — update
  external deletion test for built-in vs subtype `.toml`.
- `crates/longhand-core/src/entity/presets.rs` tests — verify all
  `(GenrePreset, WorldSetting)` pairs produce all 16 built-ins cleanly with no
  `problems`.
- `crates/longhand/src/workspace/tests/empty_types.rs` — update `"species"`
  references to `"race"` (or `"creature"`/`"plant"`).
- `crates/longhand/src/workspace/tests/fields.rs` — replace manuscript
  custom-field UI tests with Codex built-in Show/Hide + subtype custom-field
  tests and Scene `location`/`author` inspector tests.
- `crates/longhand/src/workspace/tests/deleting.rs` & `commit_first.rs` —
  switch `delete_entity_type(slug("location"))` cases to a deletable subtype.
- `crates/longhand-mcp/src/tests/` — update `upsert_entity_type` tests for
  subtype-only creation and `hidden_fields`/`shown_fields`.

## Acceptance criteria

- [ ] **Schemas** page shows only Codex types (no Manuscript / Folder /
      Document branch).
- [ ] All 16 built-in top-level types (`Character`, `Location`, `Event`,
      `Polity`, `Institution`, `Faction`, `Item`, `Vehicle`, `Race`,
      `Creature`, `Plant`, `Language`, `Magic`, `Technology`, `Culture`,
      `Concept`) always exist, cannot be deleted/renamed/reparented, and survive
      missing `.toml` files on disk.
- [ ] `Race` (Races), `Creature` (Creatures), and `Plant` (Plants) replace
      `Species`; `Character.race` references `race` and drives
      `appearance_table`.
- [ ] Built-in fields (including Location's **Distances & Travel** and
      Character's
      `first_name`/`last_name`/`relationships`/`knowledge`/`appearance`) can be
      hidden/shown at top level and overridden in either direction on subtypes
      without losing data or leaking into "Other fields".
- [ ] Scenes have built-in optional `location` (feeding travel audit & entity
      references) and `author` (inheriting Folder → Manuscript byline → Project
      author); all `[[manuscript.field]]` / `custom` field machinery is cleanly
      removed.
- [ ] `cargo nextest run --profile agent`, `cargo xtask lint`, and
      `cargo lint-rs` all pass with zero warnings.
