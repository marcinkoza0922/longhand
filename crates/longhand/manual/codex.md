# The Codex
<!-- keywords: story bible, series bible, wiki, worldbuilding, encyclopedia -->

The Codex holds what you know about your story's world: its characters,
places, objects, groups and ideas. Each entry is an **entity**, kept on a
**sheet**: a form of fields at the top, and free notes below it in the same
editor you write scenes in.

Entities are listed in the binder under **Codex**, by type, and in the
[groups](#groups) you make in a type. Your
[calendars](story.md#calendars) are there too, after the types.
Longhand finds their names in your prose and links them, so a character's
sheet is never more than a key away from a scene that mentions them.

## Entity types
<!-- keywords: categories, character template, custom fields, kinds -->

Every entity has a type, and the type decides which fields its sheet has. A
new project comes with five:

| Type | Fields |
|---|---|
| Character | aliases, role (protagonist, antagonist, ally, rival, mentor, other), born, summary |
| Location | aliases, within (the larger location it is part of), summary |
| Item | aliases, owner, summary |
| Faction | aliases, members (characters), summary |
| Concept | aliases, kind (theme, motif, magic, technology, custom, other), summary |

You can change these and add your own: a ship, a spell, a family.

### Creating a type
<!-- keywords: new category -->

Run **New entity type…** from the command palette, or from the binder's
context menu on **Codex** or on a type. Give the type a singular name
("Ship"). The new type starts with an **aliases** list and a **summary**
field, and opens in the type editor.

### The type editor
<!-- keywords: field types, template, schema -->

To change a type, select it in the binder and press Enter, or run **Edit
entity type** with one of its entities selected or open. The editor shows:

- **Name**: what the type is called ("Character").
- **Plural**: the folder under `codex/` that holds its sheets
  (`characters`). Lowercase letters, digits and dashes. Changing it renames
  the folder. `types` and `calendars` are folders of the Codex's own and
  can't be used.
- **Icon**: shown beside the type in the binder. Type the name of any icon
  in the Lucide set (listed on lucide.dev), such as `user`, `map` or
  `sailboat`. A name that isn't one shows a plain set of shapes.
- **Groups**: see [Groups](#groups).
- **Fields**, one row each: the field's **key** (lowercase letters, digits
  and underscores; shown on the sheet as a label, so `first_appearance`
  reads "First appearance"), its **kind**, the kind's settings, and help
  text shown under the field on every sheet. Buttons beside each row move
  it up or down or remove it; **Add field** adds one at the end.

The kinds of field:

| Kind | On the sheet | Settings |
|---|---|---|
| Text | one line | |
| Long text | several lines | |
| Number | one line; anything else is refused | |
| Choice | a drop-down of options | the options, comma-separated |
| List | one line of comma-separated values | |
| Reference | another entity, picked by name | the type it must be (or any entity), and **Multiple** for a list of them |
| Date | one line: a date such as `1158-11-02` | |

A **Reference** with **Multiple** holds several entities, as a faction's
members do. The key `aliases` is special: its values are other names the
manuscript uses for the entity, and they are linked like the name.

The keys `id`, `type`, `name`, `group`, `provenance` and `source_hashes` belong to
every sheet and can't be used for fields. Changes save after a pause, once
the type is valid; until then the editor says what is wrong (a field with
no key, two fields with the same key, a choice with no options). The header
says how many sheets use the type.

Removing a field from a type doesn't remove its values from sheets: they
show under **Other fields** until you put the field back.

### Groups
<!-- keywords: main characters, supporting characters, minor characters, subfolders, organise, organize, sort -->

A type's entries can be in groups, which the binder lists under the type.
In a new novel, characters have three: **Main**, **Supporting** and
**Minor**. Rename or remove them, or give any type groups of its own, in
the type editor's **Groups** list: **Add group** adds one, and the buttons
beside each move it up or down or remove it. The binder shows groups in
that order. For characters with no groups, **Add the default groups** puts
the three back.

To put an entry in a group:

- [drag it](structure.md#dragging) onto the group in the binder;
- or choose the group beside the type at the top of its sheet;
- or run **Move to group…** from the binder's context menu, or **Move entity
  to group…** from the command palette;
- or make it there: **New entity…** with a group, or an entry in one,
  selected in the binder.

An entry doesn't need a group: those without one are listed after the
groups. Renaming a group keeps its entries. Removing one doesn't change
their sheets: they are listed without a group, and their sheets say "(not a
group)".

Folders you make yourself inside `codex/` aren't groups, and Longhand
doesn't show what is in them.

## Entity sheets
<!-- keywords: character sheet, character profile, location -->

To create an entity, run **New entity…** ({workspace::NewEntity}). With a
type, a group or an entity selected in the binder, the new entity is of
that type and in that group; otherwise Longhand asks which. Type its name, and the sheet
opens.

A sheet has:

- **The name**, large at the top. Edit it in place.
- **Its type, its group, its ID and who wrote it** (the group is a
  drop-down, there if the type has [groups](#groups)): "Written by you", "Generated,
  reviewed", or "Generated, not reviewed", which stands out (see
  [Provenance](agents.md#provenance)).
- If the entity was written from scenes that have changed since, a line
  naming them and a **Mark up to date** button: see
  [Staleness](story.md#staleness).
- **The fields** of its type, one per row, with the help text under each.
- **Other fields**: values the sheet has but its type doesn't define,
  shown read-only and kept as they are.
- **The prose** below: notes, history, voice, anything. It is the same
  editor as a scene's, with the same views, links and spelling checks.

Each field kind has its own control. Text, numbers, lists and dates are
typed; a list is written comma-separated (`Mara, Miss Voss, the Voss
girl`); a number that isn't one is shown in red and the field keeps its
last valid value. A choice is a drop-down, with **—** for none; a value
that isn't one of the options is kept and offered as "(not an option)". A
reference is a button: click it to pick an entity (or **None**), and the
arrow beside it to open the entity. A multiple reference shows a chip per
entity (click to open, × to remove) and **Add…**. A missing entity shows
in red with "(missing)".

Clearing a field removes it from the file. Everything saves on its own
after a pause, as scenes do.

### Moving around a sheet

The form and the prose are two stops:

- {entity_sheet::FocusFields} goes to the form; Tab and Shift+Tab move
  between its controls, also out of a long text field.
- {entity_sheet::FocusProse} goes back to the prose; Escape in a field
  does too.

### What a sheet looks like on disk
<!-- keywords: file format, toml -->

A sheet is a Markdown file in `codex/<plural>/<id>.md`: its fields as YAML
frontmatter, then the prose.

```markdown
---
id: mara-voss
type: character
name: Mara Voss
group: main
aliases: [Mara, Miss Voss, the Voss girl]
role: protagonist
born: { at: "1158-11-02", calendar: calder }
provenance: human
---

Grew up above her father's chandlery. Speaks quickly when she lies.
```

You can edit it in any text editor; Longhand picks up the change. A date
can be a plain string or a table with `at` and `calendar` (see
[Calendars](story.md#calendars)); the sheet edits its `at` and keeps the
calendar.

## Renaming, changing IDs and deleting
<!-- keywords: rename character, change name, remove -->

These work from the binder's context menu, or with the item selected in
the binder:

- **Rename…** ({workspace::RenameItem}) on an entity puts the cursor in its
  name if the sheet is open, and otherwise asks for the new name. On a type,
  it opens the type editor, where the name is.
- **Change ID…** ({workspace::ChangeItemId}) changes the entity's ID, which
  is also its file name. Everything that refers to it is updated: scenes'
  point-of-view, reference fields of other entities, links in the
  manuscript, and events, facts and threads that name it. Changing a type's
  ID updates its entities.
- **Delete…** ({workspace::DeleteItem}) asks first and commits a snapshot
  before deleting, so the entity can be restored from the project's
  history. References to it are left in place and point nowhere; the
  dialog says how many there are. A type can only be deleted once it has
  no entities.

**Move to Notes…** takes an entry out of the Codex and keeps it as a
[note](notes.md#to-the-codex-and-back).

An entity's name can change freely: references use its ID, which stays the
same.

## Links in the manuscript
<!-- keywords: mentions, nicknames, references, auto link -->

Longhand finds every entity's name and aliases in your scenes (and in other
sheets) and underlines them subtly. Rest the mouse on a linked name to see a
card with the entity's name, type, aliases and summary (the **summary**
field, or the first paragraph of its notes); click the card to open the
sheet. With the cursor on a name, {scene_editor::GoToEntity} opens it.

How names are matched:

- Whole words only: "Mara" doesn't match inside "Marabel". Possessives
  match: "Mara's", "Voss’".
- Case matters, except that a name written with a lowercase first letter
  ("the Voss girl") also matches capitalized, as at the start of a
  sentence.
- Where names overlap, the longer wins: "Mara Voss" is one link, not
  "Mara" and "Voss".
- Names of one character are ignored.

A name that two or more entities use (two characters both called "Hale") is
**ambiguous** and isn't linked. It gets a different underline over a faint
tint; its card, and {scene_editor::GoToEntity} on it, list the candidates.
The inspector lists a scene's ambiguous names.

When the automatic links get it wrong, you can link a passage to an entity
by hand, or stop a name from linking in one place: see
[Link overrides](annotations.md#link-overrides).

## Reviewing what agents wrote
<!-- keywords: ai, unreviewed -->

Agents can fill in the Codex for you. What they write is marked "Generated,
not reviewed" until you check it: **Mark reviewed**
({workspace::MarkConfirmed}) marks the selected or open entity as reviewed,
and editing it yourself marks it as yours. Either way, agents can then only
propose changes to it. See [Provenance](agents.md#provenance).
