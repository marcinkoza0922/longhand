# The Codex (milestone 15)

The story bible, renamed. It holds what is canonical about the story's
world: the entities the prose refers to, and the calendars it is dated by.
Links, the inspector and agents' tools work on it as they did.

## The rename

- **On disk**: `bible/` becomes `codex/`, with `codex/types/` and
  `codex/<plural>/` as before.
- **In the app**: "Story bible" becomes "Codex" in the binder, menus,
  palette, search scopes, dialogs and the manual, whose `bible.md` becomes
  `codex.md`. "Story bible" and "bible" stay as search keywords there and
  in the palette. What the Codex holds are *entries* to the writer and
  *entities* in code and tools ([one word per
  thing](../ui/README.md#one-word-per-thing)).
- **For agents**: no tool has "bible" in its name, so none is renamed.
  `search` takes the scope `codex` instead of `bible`. The generated
  `AGENTS.md` is rewritten on opening, as always.
- **In code**: names follow (`CODEX_DIR`, `Scope::Codex`), so the old word
  is left only in the keywords.

## Calendars

A calendar is a fact about the world, not something that happens in the
story, so it belongs here.

- **In the binder**, **Calendars** appears after the entity types in the
  Codex once the novel [has one](#types-with-no-entries). Its menu has
  New Calendar….
- **On disk**, `timeline/calendars/` becomes `codex/calendars/`, so
  `calendars` joins `types` as a folder name no entity type may use.
- Calendars stay what they are: their own
  [format](../file-formats/calendars-and-times.md) and sheet, not entities.
  They aren't linked in the prose and have no groups.

## Types with no entries

A new novel's Codex is Characters, Events and Locations (with Timeline and
Knowledge Matrix under the World divider). The other types it comes with
(Institutions, Items, Factions, Polities, Species, Vehicles, Concepts) are
listed once they have an entry, and Calendars once the novel has one of its
own. The types stay on disk, so agents see no difference.

- **New entry…** is the only creation command on the Codex row. Its **+**
  opens the picker directly, showing each type's icon with parent types always
  above their child subtypes. It offers every type and a separate Calendar
  choice (with a calendar icon) that opens the calendar preset picker
  (fictional or real-world calendars). Pickers for references, prose names
  and note templates keep to entity types. On a type or subtype, **+** asks
  for the entry's name directly.
- **Show empty types**, in the Codex's menu and the palette, lists them all,
  and is kept in the UI state (`show_empty_types`).
- Each Codex type (and subtype) also supports an explicit `show_when_empty`
  boolean in `codex/types/<id>.toml`, toggled in **Project settings › Schemas**
  (in the Codex overview, the type header, and **Type details…**), so writers
  can declare any default level visible or hidden when empty.
- A type the writer made is listed by default unless `show_when_empty = false`,
  and a filter finds every type.
- Any type, including the six defaults, can be deleted from **Project settings › Schemas**
  (with a red **Delete type…** button) or the binder. When a type or its
  subtypes have entries, Longhand saves a snapshot in History
  first and lets the writer reassign them to another type, move them to Notes,
  or delete them with the type.
- No row shows a count of zero: not a type, a subtype, a chapter or a scene.

## Subtypes

Subtypes replace the earlier groups concept. A subtype is a full Codex type
with a `parent` pointing to another type (e.g., Character › Main, Supporting,
Minor). Subtypes inherit their parent's fields by default, and can add their
own fields or disable inherited ones.

```toml
# codex/types/character-main.toml
name = "Main"
plural = "main-characters"
parent = "character"
disabled_fields = ["born"]  # optional: inherited field keys disabled here
```

```yaml
# codex/main-characters/mara-voss.md, frontmatter
type: character-main
```

- **Inheritance.** A subtype inherits its parent's active fields (recursively)
  and its parent's icon when it does not set one of its own. In **Project
  settings › Schemas**, inherited fields appear with **Disable** / **Enable**
  toggles alongside the subtype's own fields. A reference field targeting a
  parent type (such as Faction's `members` targeting `character`) accepts
  entries of that type and any of its subtypes.
- **IDs derived from names.** Type IDs are derived automatically from the
  type's name (and parent ID for subtypes, e.g. `character-main`). There is
  no separate **Change ID…** command on types; renaming a type in **Type
  details…** updates its ID (and cascades to its subtypes, sheets, references,
  views and note templates). Two sibling types at the same level cannot share
  a name.
- **In the schema tree**, expanding a Codex type reveals its subtypes (not its
  fields). Types with no subtypes have no expand arrow. Clicking **+** beside
  a type prompts to add a new subtype.
- **In the binder**, subtypes nest under their parent type, followed by entries
  directly of the parent type. An entry's type/subtype can be changed by
  dragging it in the binder, via **Change type…**, or from the type switcher
  in the sheet header when the type belongs to a family.
- **Defaults.** A new novel's Character type comes with three default subtypes:
  Main (`character-main`), Supporting (`character-supporting`) and Minor
  (`character-minor`), each inheriting Character's fields.
- **Agents**: `upsert_entity` takes any type or subtype id; `list_entities`
  with `type` includes subtypes; `upsert_entity_type` accepts `parent` and
  `disabled_fields`.

## Existing novels

Longhand is still in development, so nothing updates a novel made before
this. The manifest's `format` becomes 2, and a format 1 novel is refused
with a message saying that it was made by an older version, rather than
opened with its Codex seemingly empty.

## Testing

- Core: subtypes read, written, inherited, disabled and validated; sibling name
  uniqueness and automatic ID derivation on rename; the reserved folder
  and key names; a format 1 novel refused.
- The sample project in `crates/longhand-core/sample/` uses the default
  character subtypes (`character-main`, `character-supporting`).

## Type icons

The icon button in Type details shows the current binder icon and its name.
It opens a grid of bundled icons with a name search ("Search icons"). The first
row offers people, places, ships, swords and books. Enter selects the
highlighted icon. **Use general icon** removes the choice. An unknown name
stays in the type file until a new choice is made and draws the general icon.
