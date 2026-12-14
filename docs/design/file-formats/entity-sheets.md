# Entity sheets

Entity types are **user-defined templates**. A new project comes with
`character`, `location`, `item`, `faction` and `concept`.

```toml
# bible/types/character.toml
name = "Character"
plural = "characters"
icon = "person"

[[field]]
key = "aliases"
kind = "list"            # text | longtext | number | enum | list | ref | date
help = "Other names the manuscript uses for this character; used for auto-linking."

[[field]]
key = "role"
kind = "enum"
options = ["protagonist", "antagonist", "supporting", "minor"]

[[field]]
key = "born"
kind = "date"

[[field]]
key = "mentor"
kind = "ref"
to = "character"         # optional: the type a reference must point to
# multiple = true        # a list of references (faction members)
```

```markdown
---
id: mara-voss
type: character
name: Mara Voss
aliases: [Mara, Miss Voss, the Voss girl]
role: protagonist
born: { at: "1158-11-02", calendar: calder }
provenance: human
---

Free-form notes, history, voice, and so on.
```

**In the app** (milestone 3), an entity sheet opens in the editor area: a
form with one control per type field (text, long text, number, a choice for
`enum`, comma-separated `list`, a picker for `ref`, the `at` of a `date`),
above the sheet's prose in the same prose editor as scenes. Fields a sheet
has but its type doesn't are kept and shown read-only. Types are edited in a
type editor (name, folder, fields), and the binder creates, renames,
re-identifies and deletes entities and types. Changing an entity's id
updates every reference to it: scene `pov` and `ref` fields of other
entities (and, once they exist, events, facts and annotations). Deleting
an entity leaves references to it in place and says how many there are.
