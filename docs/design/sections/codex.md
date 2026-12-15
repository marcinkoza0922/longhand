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
  *entities* in code and tools, as today.
- **For agents**: no tool has "bible" in its name, so none is renamed.
  `search` takes the scope `codex` instead of `bible`. The generated
  `AGENTS.md` is rewritten on opening, as always.
- **In code**: names follow (`CODEX_DIR`, `Scope::Codex`), so the old word
  is left only in the keywords.

## Calendars

A calendar is a fact about the world, not something that happens in the
story, so it belongs here.

- **In the binder**, **Calendars** is the last row of the Codex, after the
  entity types, instead of a group of Story. Its menu has New Calendar….
- **On disk**, `timeline/calendars/` becomes `codex/calendars/`, so
  `calendars` joins `types` as a folder name no entity type may use.
- Calendars stay what they are: their own
  [format](../file-formats/calendars-and-times.md) and sheet, not entities.
  They aren't linked in the prose and have no groups.

## Groups

A type's entries can be in groups the writer defines (Characters › Main,
Supporting, Minor). Groups are independent of the type's fields.

```toml
# codex/types/character.toml
[[group]]
id = "main"
name = "Main"
```

```yaml
# codex/characters/mara-voss.md, frontmatter
group: main
```

- **The type lists its groups**, in the order the binder shows them; the
  sheet says which one it is in. Files don't move. One level of groups:
  a type that needs two is usually two types.
- **An entry needs no group.** Those without one are listed under the type,
  after its groups. A `group` the type doesn't have is kept in the file,
  and the entry is listed as without one; its sheet says "(not a group)".
- **In the binder**: an empty group is shown, so that entries can be made
  in it. New entity… on a group, or on an entry in one, makes the new entry
  in that group. **Move to group…** moves the selected entry; filtering
  matches group names too.
- **On the sheet**, the group is a drop-down beside the type, shown when
  the type has groups. **In the type editor**, Groups is a list above
  Fields: add, rename, reorder, remove. Removing a group doesn't touch
  the sheets, as removing a field doesn't: its entries are listed without
  one, and are back in it if it returns.
- **Agents**: `upsert_entity` takes `group` (an id the type has),
  `list_entities` filters by it, and `list_entity_types` lists each type's
  groups. Provenance applies as for a field.
- `group` joins the reserved keys.

**Defaults.** A new novel's Character type has Main, Supporting and Minor.
Its `role` field then no longer offers `supporting` and `minor`, which said
the same thing twice: it becomes protagonist, antagonist, ally, rival,
mentor, other. The other types start with no groups, since a field already
sorts them (a location's `within`, a concept's `kind`). Existing novels'
types aren't changed: the type editor offers **Add the default groups** on a
Character type with none.

## Existing novels

Longhand is still in development, so nothing updates a novel made before
this. The manifest's `format` becomes 2, and a format 1 novel is refused
with a message saying that it was made by an older version, rather than
opened with its Codex seemingly empty.

## Testing

- Core: groups read, written, removed and left unknown; the reserved folder
  and key names; a format 1 novel refused.
- The sample project in `crates/xtask/sample/` moves to the new layout,
  with groups.
