# Codex

## Types and fields

### CODEX-001

A project MUST provide the following 16 top-level types.
Their IDs, names, folders, built-in field definitions and parentage
are fixed. Writers MUST be able to customize visibility, icons and
custom fields. The default character subtypes are Main, Supporting and
Minor.

| Family IDs | Default binder behavior |
|---|---|
| `character`, `event`, `location` | Listed even when empty |
| `polity`, `institution`, `faction`, `item`, `vehicle`, `race`, `creature`, `plant`, `language`, `magic`, `technology`, `culture`, `concept` | Hidden when empty |

### CODEX-002

The binder MUST honor per-type `show_when_empty` and
remember **Show empty types** per novel. Filtering and **New entry**
MUST include otherwise hidden types. The picker MUST place parents
above children and offer Calendar. Timeline and Knowledge Matrix MUST
remain available under World even when empty.

### CODEX-003

Each schema file MUST reside at `codex/types/<id>.toml`.
For built-ins it MUST store project customizations separately from
built-in fields. On refresh, removing a built-in type file MUST restore
the bundled definition. An ordinary schema save MUST refuse to overwrite
an external edit.

### CODEX-004

Creating a subtype MUST require a nonblank name and an
existing parent. The schema editor MUST reject duplicate sibling names,
cycles and reparenting across top-level families. The folder slug MUST
be unique across types and exclude `types`, `calendars`, `facts` and
`travel`.

### CODEX-005

Creating, renaming or reparenting a subtype in the app
MUST derive its ID from the parent and name, avoiding collisions.
When an ID changes Longhand MUST update descendant IDs, sheet types,
parent links and typed references. Changing the plural MUST move the
entry folder and refuse a nonempty destination.

### CODEX-006

The desktop MUST refuse deletion of a top-level type or a
subtype with entries or children. Deleting an empty subtype MUST require
confirmation, save open documents and checkpoint first. The confirmation
MUST identify affected template notes and reference fields when present.

### CODEX-007

Field resolution MUST start at the root, preserve definition
order, add each type's own fields and apply visibility at each level.
A child MAY hide a visible inherited field or show a hidden one. A field
MUST NOT be both hidden and shown at the same level. Choosing inherited
visibility MUST clear the local override.

### CODEX-008

Field keys MUST be nonempty, unique, use lowercase ASCII
letters, digits or underscores and avoid inherited keys even when hidden.
Reserved keys are `id`, `type`, `name`, `provenance`, `source_hashes`,
`source_agent` and `changes`. Choices MUST have options. Aliases MUST
be a list. A type MUST have at most one Knowledge field including its
ancestors' fields.

### CODEX-009

Renaming a custom field's label MUST preserve its key and
answers. Deleting its definition MUST leave stored answers available as
other fields. Hiding an inherited or built-in field MUST keep its data
and exclude it from both the form and **Other fields**. Restoring the
definition with a compatible key and kind MUST expose retained values.

### CODEX-010

References constrained to a Codex type MUST accept entries
of that type or its descendants. Scene and section references MUST
retain their target IDs independently of labels. Facts and Knowledge
sections MUST project shared records for the selected story point.
Character appearance MUST use the linked race's trait table when
available and the Human default otherwise.

## Entry identity and editing

### CODEX-011

Entry creation MUST require a known type and trimmed,
nonblank name. It MUST derive a unique ID across types, avoiding existing
sheets, IDs retained by review data and IDs reserved by related items.
An entry MUST store YAML frontmatter and a Markdown Notes body at
`codex/<plural>/<id>.md`. A mismatched sheet MUST be reported and
skipped. Ordinary edits MUST preserve unknown frontmatter keys.

### CODEX-012

An existing entry MUST normally open in **View**, with
empty fields hidden, clickable references and read-only Notes. Creating
an entry or entering **Edit** MUST expose editable controls. The app
MUST NOT autosave entry edits. **Save** MUST check for external changes
and return to View on success. Leaving with unsaved changes MUST offer
Save, Discard and Cancel. Cancel MUST retain the draft.

### CODEX-013

A type with personal name parts MUST initialize missing
parts from the display name when neither part has been supplied. Split
at the last whitespace, leaving a single word as first name. Editing
parts MUST update a matching composed display name and preserve an
independently customized one. Renaming a composed name MUST update
its parts.

### CODEX-014

Changing an entry's type MUST move its sheet, preserve ID,
Notes and field values and re-evaluate feedback against the destination
schema. Writer edits to an unreviewed entry MUST change its provenance
to human. Adding [feedback](review.md) alone MUST preserve authorship.

### CODEX-015

Renaming an entry MUST leave its ID unchanged. **Change ID**
MUST check collisions and affected saved sources before writing, move
the sheet and retarget structured references including POV, location,
template POV, typed fields, manual links, story references, related
items, review data and routes. The operation MUST NOT rewrite prose
based on a matching name.

### CODEX-016

Entry deletion MUST ask for confirmation, warn of surviving
references and checkpoint first. Facts solely about that entry MUST
remain by default, with an explicit choice to delete them too. Deletion
MUST retain nonempty entry feedback and leave surviving links to
the missing target recognizable as broken.

## Values over time

### CODEX-017

A timed change MUST identify a field, starting anchor and
value. It MAY include an end anchor and note. Dates, events and scenes
can anchor changes. **View as of** MUST resolve values without changing
the base entry. A dated event or scene uses the start of its story
span. Otherwise use reading order for a placed scene or the first scene
depicting the event.

### CODEX-018

A change MUST start inclusively and end exclusively at
a resolved end. Unplaced starts MUST NOT contribute. For each field
the latest active start wins. At equal starts prefer a change with an
end, then the later listed change. A null, blank string, empty list
or empty object as the winning value MUST clear the field. With no
winner the base value applies.

### CODEX-019

The app MUST recognize names and aliases across time and
use scene-specific values for continuity checks. It MUST distinguish
a name outside its effective period from an unknown name. A resolved
explicit name takes precedence over recomposing changed name parts.

## Mentions and manuscript updates

### CODEX-020

Automatic matching MUST use visible prose, whole words
and spellings of at least two characters. Possessive endings stay
outside the match. Case MUST match except that a lowercase initial
also accepts capitalization. Prefer the earliest start, then the
longest match. Types with `no_auto_link`, including the built-in Event,
MUST suppress name matching while keeping explicit aliases eligible.

### CODEX-021

A spelling shared across entries MUST yield candidates
without choosing an entry. Repetition on one entry MUST NOT create
ambiguity. For that entry, composed names take precedence over separate
parts, then display names, then aliases. A composed name MUST retain
field attribution for each part. Adjacent links to the same entry
SHOULD share a hover card.

### CODEX-022

The writer MAY create an entry or add an alias from a
selected name without leaving the source. Manual links MAY target the
whole entry, one field or a specific alias. A manual link or **Don't link
here** MUST suppress overlapping automatic matches even when its target
is missing. Removing the override MUST restore automatic matching.

### CODEX-023

Saving an edited sheet MUST compare its initial names,
aliases and linked fields with the draft. With affected manuscript
occurrences it MUST defer saving for **Update manuscript**. Closing
that dialog MUST retain the unsaved draft. **Skip** MUST save the entry
and leave manuscript wording untouched. A binder rename of a closed
entry saves first and then offers occurrence review.

### CODEX-024

Occurrence review MUST respect overrides, exclude ambiguous
matches and preserve general descriptions. Reordering or adding aliases
alone MUST NOT trigger replacements. An unmapped removed alias MUST
require a replacement choice before selection. A first-name edit MUST
leave an unchanged surname intact. Changes to both parts together SHOULD
appear as one occurrence. Proposals SHOULD preserve case, formatting
and yearless date style.

### CODEX-025

Review MUST group occurrences by book and scene, separate
unplaced documents and initially select eligible occurrences in the
active book. It MUST allow selection by field, book, scene, individual
occurrence or all, and per-occurrence replacement edits. **Find in
project** MUST allow looking for unlinked spellings.

### CODEX-026

Before applying selected edits, Longhand MUST recheck the
entry, Codex name data, each selected scene's prose, book and overrides,
and the proposed ranges and replacements. A stale selection MUST block
the batch and permit renewed review. A failed checkpoint or deferred
entry save MUST prevent manuscript changes. Updates MUST affect only
selected occurrences and group edits per open scene for undo.

## Languages

### CODEX-027

A Language lexicon MUST accept strings or records of term,
forms, kind and meaning. It MUST trim values, omit blank terms and forms,
retain the first exact duplicate term, and omit duplicate forms including
the term itself. A form MAY be supplied as a string or a list of strings.
Malformed shapes MUST fail validation.

### CODEX-028

Lexicon terms and forms MUST feed spelling and search
without creating automatic mention links. **Add to language lexicon**
from a spelling result MUST stage a new Language when available and
require a name before creation. A project dictionary addition MUST NOT
create a Language.

## Observations

The [manual](../../crates/longhand/manual/codex.md) describes recursive
type deletion and occurrence review after accepting suggestions. The
[desktop deletion guard](../../crates/longhand/src/workspace/codex/delete_type.rs)
limits operations to empty subtypes. The [acceptance path](../../crates/longhand/src/workspace/review.rs)
refreshes the entry without invoking the sheet's occurrence dialog.

## Evidence

| IDs | Implementation and named tests |
|---|---|
| 001–010 | [Schemas](../../crates/longhand-core/src/project/entity_types.rs), [tests](../../crates/longhand-core/src/project/tests/entity_types.rs) `bidirectional_hidden_and_shown_field_inheritance`, [binder tests](../../crates/longhand/src/workspace/tests/empty_types.rs) `schema_show_when_empty_overrides_default_visibility`, [appearance](../../crates/longhand-core/src/entity/appearance.rs) `race_table_resolves_for_linked_character` |
| 011–016 | [Entries](../../crates/longhand-core/src/project/entities.rs), [tests](../../crates/longhand-core/src/project/tests/entities.rs) `change_entity_id_checks_every_file_first`, [desktop tests](../../crates/longhand/src/workspace/tests/rename.rs) `leaving_unsaved_codex_entry_prompts_save_or_discard` |
| 017–019 | [Resolution](../../crates/longhand-core/src/entity/resolve.rs), [tests](../../crates/longhand-core/src/entity/tests_changes.rs) `timed_marriage_resolves_across_story_time_links_and_flags_anachronisms` |
| 020–026 | [Linker](../../crates/longhand-core/src/mentions/linker.rs), [tests](../../crates/longhand-core/src/mentions/tests.rs) `overrides_settle_ambiguous_names`, [review](../../crates/longhand-core/src/mentions/rename.rs), [tests](../../crates/longhand/src/workspace/tests/rename.rs) `stale_scene_blocks_entire_batch_then_review_again` |
| 027–028 | [Lexicon](../../crates/longhand-core/src/entity/lexicon.rs) `parse_and_serialize_lexicon_handles_shorthand_cleaning_and_dupes`, [language tests](../../crates/longhand-core/src/language/tests.rs) `project_lexicon_feeds_checker_and_search_without_auto_linking` |
