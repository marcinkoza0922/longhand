# Entity sheets

Entity types are **user-defined templates**. A new project comes with
`character`, `location`, `item`, `faction` and `concept`.

```toml
# codex/types/character.toml
name = "Character"
plural = "characters"
icon = "user"            # icon name

[[field]]
key = "aliases"
kind = "list"            # text | longtext | number | enum | list | ref | date | bool | scene | section
help = "Other names the manuscript uses for this character; used for auto-linking."

[[field]]
key = "role"
kind = "enum"
options = ["protagonist", "antagonist", "ally", "rival", "mentor", "other"]

[[field]]
key = "born"
kind = "date"

[[field]]
key = "mentor"
kind = "ref"
to = "character"         # optional: the type (or its subtypes) a reference must point to
# multiple = true        # a list of references (faction members)
```

```toml
# codex/types/character-main.toml (a subtype)
name = "Main"
plural = "main-characters"
parent = "character"
# disabled_fields = ["born"]
```

```markdown
---
id: mara-voss
type: character-main
name: Mara Voss
aliases: [Mara, Miss Voss, the Voss girl]
role: protagonist
born: { at: "1158-11-02", calendar: calder }
provenance: human
---

Free-form notes, history, voice, and so on.
```

**Subtypes** inherit their parent's fields by default and can add their own or
disable inherited ones ([The Codex](../sections/codex.md#subtypes)).

**In the app** (milestone 3), an entity sheet opens in the editor area: a
form with one control per effective type field (text, long text, number, a choice for
`enum`, a list of text boxes for `list`, a picker for `ref`, the `at` of a `date`),
above the sheet's prose in the same prose editor as scenes. Fields a sheet
has but its type doesn't are kept and shown read-only. [Schemas](../ui/novel-settings.md#the-pages)
edits types (whose IDs derive automatically from their names), and the binder
creates, renames, re-identifies and deletes entries. Changing an entity's id
updates every reference to it: scene `pov` and `ref` fields of other
entities (and, once they exist, events, facts and annotations). Deleting
an entity leaves references to it in place and says how many there are.

## Shared field settings

The same ten kinds apply to sheets, typed notes and manuscript fields.
A field's optional `name` labels its stable `key`. With no name the label
comes from the key as before. Numbers accept inclusive `min` and `max`.
A `bool` stores true or false. For `enum`, `ref`, `scene` and `section`,
`multiple = true` stores a list. A section's `to` names a level ID.
Scene and section IDs follow renames in their own namespaces, including
on notes. The Codex keeps its existing date spellings and aliases list.
The MCP type and value tools use the same kinds and constraints.

Editing a Codex type writes just its type file, except for a folder rename.
The project format still changes to 8 on the first manuscript field.
Old readers that lack a new field kind cannot read that type.
