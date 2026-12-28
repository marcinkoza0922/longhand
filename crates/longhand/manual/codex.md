# The Codex
<!-- keywords: story bible, series bible, wiki, worldbuilding, encyclopedia, entity, entities -->

The Codex holds what you know about your story's world: its characters,
places, events, objects, groups and ideas. Each **entry** opens as a structured
page with distinct section cards — its details, facts and knowledge above, and
a **Notes** card below in the same editor you write scenes in.

Entries are listed in the binder under **Codex**, by type and
[subtype](#subtypes) — including **Events** in story order. Under a **World**
divider below your types sit **Timeline**, **Knowledge Matrix**, and your
[calendars](story.md#calendars). **Timeline** and **Knowledge Matrix** are
always visible under **Codex**, even when empty. Longhand finds the entries'
names in your prose and links them, so a character is never more than a key
away from a scene that mentions them.

## Types
<!-- keywords: entity types, categories, character template, custom fields, kinds -->

Every entry has a type, and the type decides which fields it has. A new
novel comes with **16 fixed top-level built-in types** (Characters, Events
and Locations are listed immediately; the other 13 appear once you add an
entry):

| Type | Fields |
|---|---|
| Character | first name, last name, aliases, race, role, born, appearance, summary, Relationships, Likes & dislikes, Places, Affiliations, Other facts, Knowledge |
| Location | aliases, type, climate, sovereignty, coordinates, Distances & travel, summary, Geography & borders, Polity & rule, Residents & visitors, Workplaces & owners, Other facts |
| Event | aliases, When (story time), Location, Participants, Leads to, Depicted in, Threads, summary, Facts |
| Polity | aliases, kind, summary, Polity & rule, Relationships, Other facts |
| Institution | aliases, kind (school, university, company, government, guild, hospital, religious, military, other), summary, Affiliations, Relationships, Other facts |
| Faction | aliases, summary, Members & leaders, Relationships, Other facts |
| Item | aliases, summary, Ownership, Other facts |
| Vehicle | aliases, mode, speed, summary, Ownership, Other facts |
| Race | aliases, lifespan, typical height, typical mass, preferred climate, diet, senses & traits, appearance table, default travel mode, summary, Facts & biology |
| Creature | aliases, kind, habitat, preferred climate, lifespan, typical size, typical mass, diet, traits & behavior, summary, Facts & ecology |
| Plant | aliases, kind, habitat, preferred climate, uses & properties, summary, Facts & botany |
| Language | aliases, kind (language, dialect, slang, cant, pidgin, sign, script, other), parent language, speakers, script, Lexicon, summary, Other facts |
| Magic | aliases, kind, source & fuel, rules & limitations, summary, Practitioners & orders, Canonical facts |
| Technology | aliases, kind, era / tech level, constraints & requirements, summary, Inventors & users, How it works & facts |
| Culture | aliases, kind, region / homeland, languages, values & beliefs, customs & traditions, summary, Regions & homelands, Polities, Relations, Other facts |
| Concept | aliases, kind (theme, motif, magic, technology, custom, other), summary, Other facts |

Top-level types are always available and cannot be created, renamed,
reparented or deleted. You can hide or show their built-in fields, add custom
fields, and create **subtypes** underneath them (such as *Ship* under Vehicle
or *Spell* under Magic).

### Add a word from a spelling issue

When **Languages** is visible, choose **Add to language lexicon…** on a
misspelling. Enter a name in **New Language** and edit the proposed word in
**Lexicon**. Save to create the entry and accept the spelling. To add a word
to a language you already have, open its entry and edit **Lexicon** there.

### Types with no entries
<!-- keywords: empty types, hidden types, where are items, factions, concepts, missing type -->

Until a novel has entries in Polities, Institutions, Factions, Items, Vehicles,
Races, Creatures, Plants, Languages, Magic, Technology, Cultures or Concepts,
the binder doesn't list those types; Characters, Events and Locations (plus any
subtypes you create) are always there.
Click **+** on **Codex** or right-click it and choose **New entry…**.
Search all types (shown with their icons, parent types always above their
subtypes), including hidden ones. Making the first entry brings its type into
the binder. Choose **Calendar** to add a real-world, historical or fictional
calendar and open its editor. Calendars appear in the binder once the novel
has one of its own.

To see them all, choose **Show empty types** in the right-click menu of
**Codex**, or run **Show or hide empty types** from the command palette. The
choice is kept for each novel. Filtering the binder finds them too. You can
also declare per type (or subtype) whether it stays visible in the binder when
empty using **Show in binder when empty** in **Project settings › Schemas** (or
in **Type details…**).

### Creating a subtype
<!-- keywords: new category, new type, subtype -->

The 16 top-level Codex types are built in. To create a more specific kind,
add a **subtype** under one of them:

- In **Project settings › Schemas**, click **+** beside any type (or choose
  **Add subtype…** in its header).
- Or use **Codex › New Subtype…** or right-click a type in the binder and pick
  its parent type first.

Give it a singular name, such as “Starship” under **Vehicle**. The new subtype
inherits its parent's fields and visibility, and you can hide or re-show
inherited fields or add custom fields of its own.

### The type editor
<!-- keywords: field types, template, schema, hide field, show field -->

Open **Project settings › Schemas** and select a Codex type in the tree, including
one with no entries. Expand a type that has [subtypes](#subtypes) to see them,
click **+** beside a type to add a new subtype, or drag a subtype onto another
type in the **same top-level family** to reparent it. Top-level built-in types
cannot be dragged or deleted. Types with no subtypes have nothing to expand.
You can also right-click **Characters** or a character
and choose **Edit character schema…**. Pressing Enter on a type or running
**Edit type** on an entry opens the same page.

The right-hand pane splits fields into two sections:

- **Custom fields**: click **Add field** or **Edit** to define your own fields
  on either a top-level type or a subtype. Give the field a **Name** and choose
  its **Kind**. Leave **Key** blank to derive it from the name (for example,
  *First appearance* gives `first_appearance`). Renaming a field keeps its key
  and answers. **Help** appears under the field on each entry. Try an answer
  in **Test value**, then click **Save field**. Drag custom fields or use
  **Up** and **Down** to reorder.
- **Built-in & inherited fields**: click **Hide** to omit a field from the
  entry (any values already stored stay safe on disk and won't spill into
  **Other fields**), or **Show** to bring it back. On a subtype, you can both
  hide a field inherited as visible and **Show** a field hidden on a parent.

For the type itself, open **Type details…** to edit it in a modal dialog and finish with **Save type**.

- **Name**: what the type is called ("Character"). On built-in top-level types,
  the name and folder are fixed. On subtypes, the ID is derived automatically
  from the name and parent, so two sibling subtypes cannot share a name.
- **Plural**: the folder under `codex/` that holds its entries
  (`characters`). Lowercase letters, digits and dashes. Fixed on built-in
  top-level types. On subtypes, changing it renames the folder. `types`,
  `calendars` and `facts` are folders of the Codex's own and can't be used.
- **Icon** appears beside the type in the binder. Click it to browse the
  icon grid or search for a name like `sailboat`. Click an icon or press
  Enter for the highlighted one. **Use general icon** clears the choice.
  An unknown name stays in the file and shows the general shapes icon.
- **Binder (`Show in binder even when empty`)** declares whether this type
  stays visible in the binder while it has no entries (`show_when_empty` in
  `codex/types/<id>.toml`).

The kinds of field:

| Kind | In the entry | Settings |
|---|---|---|
| Text | one line | |
| Long text | several lines | |
| Number | one line | optional minimum and maximum |
| Yes / No | a checkbox | |
| Choice | a drop-down or several choices | a list of options (`+ Add choice`) and **Multiple** |
| List | inline chips (click to edit, **+ Add** or Enter to add more, **×** to remove) | |
| Codex reference | another entry, picked by name | optional type and **Multiple** |
| Scene reference | a scene | **Multiple** |
| Section reference | a chapter, part or other section | optional level and **Multiple** |
| Date | one line: a date such as `2 March 1158` or `1158-03-02`, or chosen with [the button beside it](story.md#choosing-a-date) | |
| Place on timeline | exact date, range, or relative time (`after the-wedding + 2d`), with the full [date & time panel](story.md#choosing-a-date) | Codex types only |
| Thread reference | plot thread chips, picked or created inline | Codex types only; **Multiple** |
| Facts | live list of [facts](story.md#events-facts-and-threads) about this entry — either a viewpoint-projected structured section (**Relationships**, **Likes & dislikes**, **Places**, **Affiliations**) or **Other facts**; each row shows a single compacted tag that opens the fact modal when clicked, and **Add…** opens the modal to add a new fact | Codex types only; optional Category |
| Knowledge | what this entry knows over time across tracked facts and lazily promoted Codex fields (self-known structured facts stay out unless tracked as a secret) | Codex types only (at most one per type) |
| Appearance | opens the **Appearance** menu for physical traits (driven by the character's race table or the standard Human table) and miscellaneous distinguishing features (scars, beauty marks, tattoos) | Codex types only (built-in) |
| Appearance table | defines the physical traits shown in the **Appearance** menu for characters of this race (falls back to the Human default when empty) | Codex types only (built-in) |
| Distances & travel | pairwise distances, routes and travel times on **Location** entries | Codex types only (built-in) |
| Lexicon | structured vocabulary table of words, inflections (`forms`), category (`kind`) and meanings/idioms; unrecognized words here are accepted by the spell checker without auto-linking in prose | Codex types only (built-in) |

Every canonical Codex field (anything not marked **Author metadata** in the
field editor — fields such as **Role**, **Summary**, **Depicted in**, and
**Threads** are author metadata by default) can be tracked directly as a fact:
click the **eye** icon beside **Name**, any populated canonical field, or any
timed field change to lazily promote it into a tracked fact and note who knows
it when. Editing the entry later keeps that fact's statement in sync
automatically.

**Facts** and **Knowledge** fields do not duplicate data into the entry's
frontmatter: they project directly from the shared knowledge base in
`codex/facts/`, and both follow the entry's **View as of…** preview point.
Structured facts and multi-subject facts appear automatically on every entry
they are about (for example, adding *Works at Harbour Watch* on a character also
shows them under **Affiliations** on that institution), while appearing as
third-person statements elsewhere (such as another character's **Knowledge**
picker).

A **Codex reference** with **Multiple** holds several entries, as a faction's
members do. The key `aliases` always takes a list. Its values are other names the
manuscript uses for the entry, and they are linked like the name.

The keys `id`, `type`, `name`, `provenance` and `source_hashes`
belong to every entry and can't be used for fields. The editor explains
problems such as a duplicate key or a choice with no options.

**Delete…** on a custom field shows which answers are affected. Longhand
keeps them under **Other fields**. Restore the field with the same key and
kind to edit those answers again. Built-in fields cannot be deleted, only
hidden with **Hide** (and restored with **Show**). A **subtype** can be
deleted once it has no children and no entries (or after reassigning/moving/deleting
them). Top-level built-in types cannot be deleted.

### Subtypes
<!-- keywords: groups, main characters, supporting characters, minor characters, subfolders, organise, organize, sort -->

Any Codex type can have subtypes nested under it. In a new novel,
**Characters** comes with three subtypes: **Main**, **Supporting** and
**Minor**. Click **+** next to a type in **Project settings › Schemas** to
add a subtype.

Subtypes inherit their parent's fields and visibility by default (and its icon
unless you choose another). On a subtype's schema page, built-in and inherited
fields appear with **Hide** and **Show** buttons so you can hide a field the
parent shows or re-show a field hidden on a parent, while adding the subtype's
own custom fields above. A reference field targeting a parent type (such as
Faction's **members** or Character's **race**) accepts entries of that type
and any of its subtypes.

To move an entry to a subtype or another type:

- [drag it](structure.md#dragging) onto the type or subtype in the binder;
- or choose its type from the drop-down at the top of the entry (shown when
  the type has a parent or subtypes);
- or run **Change type…** from the binder's context menu, or **Change entry
  type…** from the command palette (type a new name there to create a subtype);
- or create it directly in that subtype: **New entry…** with a subtype or an
  entry in it selected in the binder.

Folders you make yourself inside `codex/` aren't types, and Longhand
doesn't show what is in them.

## Entries
<!-- keywords: entity sheets, sheet, character sheet, character profile, location -->

To create an entry, run **New entry…** ({workspace::NewEntity}). With a
type, a subtype or an entry selected in the binder, the new one is of that
type; otherwise Longhand asks which (type a new name there
to make a type). Type its name, and it opens.

### From a name in your prose
<!-- keywords: add to codex, new character from selection, alias, nickname, another name -->

You don't have to leave a scene to add someone you have just named. Select
the name, or right-click a word, and choose:

- **Add “Lira Hale” to Codex…** to make an entry of that name. Longhand asks
  for its type, the one you used last first. {workspace::NewEntity} does the
  same while a name is selected.
- **Another name for…** to add it to the aliases of an entry you pick: a
  nickname, a title, a first name.

You stay in the scene, and the name is underlined at once. A possessive
ending and punctuation are left out, so “Lira’s” becomes "Lira". This works
in notes and in the prose of entries too.

An entry has two modes — **View** and **Edit** — toggled with **Edit** /
**Save** in the top-right of the header or {entity_sheet::ToggleEditMode}
(and `e` while viewing):

- **View mode** opens whenever you return to an entry, even if it only has
  a name. It hides empty fields, form borders, quick-add buttons and the Notes
  formatting bar, turns references into clickable links, resolves **View as
  of…** values in place, and keeps Notes read-only (with text copying and
  Codex links active).
- **Edit mode** opens when you create an entry,
  click **Edit**, rename an open entry, or jump to the fields or prose. Edits
  to Codex entries are never autosaved: click **Save** (or press `Ctrl+S`) to
  save them and return to the clean reference view. Leaving or quitting with
  unsaved edits asks whether to **Save**, **Discard**, or **Cancel**. Choose
  **Save** to continue and see the entry in **View mode** when you return.

An entry holds:

- **Its type** at the top (a drop-down when the type has a parent or
  [subtypes](#subtypes)), with a **Generated, not reviewed** badge when
  an agent wrote it. The entry's ID and who wrote it ("Written by you",
  "Generated, reviewed", or "Generated, not reviewed": see
  [Provenance](agents.md#provenance)) are in the inspector.
- **The name**, large below the type. Edit it in place, or hover/focus it and
  click the **clock** button to track how the entry's name changes over story
  time (for example, a city renamed after a war). Characters also come with
  **First name** and **Last name** fields: creating a character splits its
  initial name into both fields, and editing them keeps the main name in sync
  unless you edit the main name directly.
- **The summary** directly beneath the name (when the type defines a `summary`
  field), editable in place.
- If it was written from scenes that have changed since, a line naming them
  and a **Mark up to date** button: see [Staleness](story.md#staleness).
- **Details**: the fields of its type arranged in a collapsible key–value
  table, followed by dedicated cards for populated structured facts, distances
  and knowledge. Empty fact, knowledge and distance sections stay out of the
  way until they have entries; use **Add fact…**, **Add knowledge…** or
  **Add distance…** below Details to add to any of them directly. Hover a label
  or focus a field to see its help text and its **clock** / **eye** buttons
  (which stay visible once timed changes or tracking exist).
- **Other fields**: values the entry has but its type doesn't define, shown
  read-only in their own card and kept as they are.
- **Notes**: free-form prose below — history, voice, anything — in its own card
  with the formatting buttons in the card header and the same links and
  spelling checks as a scene.

Each field kind has its own control. Text, numbers and dates are
typed; a list is a row of inline chips (click a chip to edit, click **Add** or
press Enter in a chip to add another, and **×** to remove one);
a number that isn't one is shown in red and the field keeps its last valid
value. A choice is a drop-down, with **None** for none; a value that isn't one
of the options is kept and offered as "(not an option)". A reference is a
button: click it to pick an entry (or **None**), and the arrow beside it to
open the entry. A multiple reference shows a chip per entry (click to open,
× to remove) and **Add…**. A missing entry shows in red with "(missing)".

Clearing a field removes it from the file. Everything saves on its own
after a pause, as scenes do.

### Values that change over story time
<!-- keywords: time-spanned, timeline, married name, maiden name, last name, history, changes, anachronism -->

Any field on any Codex entry — or the entry's **Name** itself — can hold
different values at different points in the story. For example, a character
who marries mid-novel can keep her maiden **Last name** as the base value and
switch to her married **Last name** from the wedding onward; an item's
**Owner**, a character's **Role**, or a city's **Name** can change the same
way.

- Click the **clock** button at the right end of any field (or beside **Name**)
  to add a timed change.
- Choose **From** (`*`) as a **Date** (with its calendar), an **Event**, or a
  **Scene**. Leave **Until** as **None (onward)** for permanent changes, or
  pick an end date, event, or scene for temporary states (after which the
  field reverts to its earlier or base value).
- Enter the new **Value** (leave blank or choose **Clear (none)** to clear the
  field during that span) and an optional **Note**, then click **Save**.
- When an entry has timed changes, click **View as of…** in the header to
  preview its resolved name and fields at any event or scene.

Longhand uses timed changes across the app:

- **Hover cards and the scene inspector** automatically show each entry's
  resolved name and changed fields as of the scene you are writing.
- **Automatic links** recognize every name variant across time (such as both
  maiden and married full names).
- **Timed name warnings** in the scene inspector's **Continuity** section flag
  when a scene uses a name from the wrong part of the story (for example,
  using a character's married name before the wedding).

### Moving around an entry

Use **Previous document** and **Next document** in the pane header to
open entries of the same type at the top, across groups in binder order.
Hover over either button to see the destination. Open an entry from the
binder to resume where you left off.
In a narrow pane, open **Document navigation** in the header. The four
scroll buttons move the whole entry, even when a field has focus.

- {entity_sheet::ToggleEditMode} switches between **View** and **Edit** mode
  (in View mode, `e` — and `i` in Helix and Vim — also enters Edit mode, and
  arrow keys / `j` and `k` scroll).
- {entity_sheet::FocusFields} enters Edit mode if needed and goes to the form;
  Tab and Shift+Tab move between its controls, including empty lists, out of a
  long text field, and between the fields and the prose notes.
- {entity_sheet::FocusProse} enters Edit mode if needed and goes to the prose;
  Escape in a field does too. Shift+Tab from the prose returns to the fields
  above it.

### Reviewing an entry

Choose **Review** in the entry header. Its count includes open feedback on
the entry, its fields and Notes. Click a field’s count to see its feedback. Use
**Show all** to return to the entry.

Use the **Story** menu to leave feedback on the entry. Select text in Notes
or a text field first to target those words. Right-click a field label to
comment, suggest a change, report an issue or add the field to an issue,
even when the field has no feedback yet. Check the target
in the dialog. A proposed field change uses a separate copy of the controls.
For an entry, edit the proposed values and Notes together. Choose **Suggest**
to save the suggestion or **Cancel** to discard it.

Open **Suggestions** in the inspector and select a row to compare the proposed values. Choose **Show in Issues** to open the same item there.
**Accept** applies the changes together. If a proposed value has changed,
review the source and make a fresh suggestion. **Reject** closes the
suggestion. A proposed name change leaves manuscript wording for the
[separate rename workflow](#updating-the-manuscript-after-editing-a-codex-entry).

Entry comments and text suggestions live in `entry-annotations/`. Leaving
feedback keeps the entry’s authorship. Accepting an edit uses the same
ownership rules as editing the entry.

### What an entry looks like on disk
<!-- keywords: file format, toml -->

An entry is a Markdown file in `codex/<plural>/<id>.md`: its fields as YAML
frontmatter, then the prose.

```markdown
---
id: mara-voss
type: character-main
name: Mara Voss
first_name: Mara
last_name: Voss
aliases: [Mara, Miss Voss, the Voss girl]
role: protagonist
born: { at: "1158-11-02", calendar: calder }
changes:
  - field: last_name
    from: { event: the-wedding }
    value: Kader
    note: Married Tobin Kader
provenance: human
---

Grew up above her father's chandlery. Speaks quickly when she lies.
```

You can edit it in any text editor; Longhand picks up the change. A date can
be a plain string or a table with `at` and `calendar` (see
[Calendars](story.md#calendars)); a calendar chooser appears beside date fields
only when the project defines more than one calendar (otherwise dates default
to the project's single calendar, or Gregorian if none has been added).

## Renaming, changing IDs and deleting
<!-- keywords: rename character, change name, remove -->

These work from the binder's context menu, or with the item selected in
the binder:

- **Rename…** ({workspace::RenameItem}) on an entry puts the cursor in its
  name if it is open, and otherwise asks for the new name. On a type, it
  opens **Type details…**, where the name is.
- **Change ID…** ({workspace::ChangeItemId}) changes an entry's ID, which
  is also its file name. Everything that refers to it is updated: scenes'
  point-of-view, reference fields of other entries, links in the manuscript,
  and events, facts and threads that name it. (A type's ID is derived
  automatically when you rename it in **Type details…**.)
- **Delete…** ({workspace::DeleteItem}, or **Delete type…** in **Project settings › Schemas**) asks first and commits a snapshot
  before deleting, so anything removed can be restored from the project's history.
  When deleting an entry, references to it are left in place and point nowhere;
  the dialog says how many there are, and if any tracked facts are solely about
  that entry, lets you delete them or leave them unlinked in the Knowledge
  Matrix. Any Codex type — including the defaults —
  can be deleted even when it has entries: choose whether to reassign its entries
  to another type, move them to Notes, or delete them with the type.

**Move to Notes…** takes an entry out of the Codex and keeps it as a
[note](notes.md#to-the-codex-and-back).

An entry's name can change freely: references use its ID, which stays the
same.

### Updating the manuscript after editing a Codex entry
<!-- keywords: review mentions, update manuscript, replace name, change surname, rename character, aliases, field link, find in project -->

When you edit a Codex entry and click **Save** (or press `Ctrl+S`, rename
the entry in the binder, or accept an agent suggestion that alters it), Longhand
checks whether any altered name, alias, or linked field appears in your
manuscript. If nothing linked is affected, **Save** writes the entry and
returns quietly to View mode. Otherwise, the **Update manuscript** dialog
opens before saving, with every affected occurrence listed one by one. Closing
the dialog with **×** or `Escape` returns to editing without saving or changing
anything.

1. Review the altered fields at the top (such as **First name**, **Last name**,
   **Alias**, or **Born**). Editing only a character’s **First name** updates
   their first name everywhere—both standalone and inside their full name—while
   leaving their last name alone. For a removed alias with no direct
   replacement, pick a replacement spelling from its dropdown or leave it
   unchanged.
2. Check or uncheck individual occurrences, a scene, a book, a changed field,
   or use **Select all** / **Select none** (`A`) to toggle everything at once.
   The active book starts selected and unplaced scenes stay separate. Press
   **E** (or click a row’s replacement text) to edit the proposed wording for
   that passage—useful for dates or phrases written out in dialogue.
3. Click **Update selected** (or press Ctrl+Enter) to apply every checked
   change in one checkpoint in History (and one undo step in any open scene),
   or click **Skip** to leave the manuscript as written. If you skip a manually
   linked field, hovering that link in the scene shows what the Codex now says
   with an **Update** button.

Shared names need a manual link to the entry. **Don’t link here**, links to
other entries and general descriptions such as “the captain” stay untouched.
Press **F** or click **Find in project** to search for unlinked occurrences of
the old text.

## Links in the manuscript
<!-- keywords: mentions, nicknames, references, auto link, field link -->

Longhand finds every entry’s name, structured first and last name, and aliases
in your scenes (and in other entries) and underlines them subtly. When a full
name matches a character’s **First name** and **Last name**, each part links to
its own field while hovering over either word consolidates them into one
summary card. Rest the mouse on a linked span to see the entry’s name, type,
aliases, summary, and any linked field value; click the card to open the entry.
With the cursor on a link, {scene_editor::GoToEntity} opens it, and
{scene_editor::GoToEntityToSide} opens it [beside the
scene](getting-started.md#two-documents-side-by-side).

How names are matched:

- Whole words only: "Mara" doesn't match inside "Marabel". Possessives
  match: "Mara's", "Voss’".
- Case matters, except that a name written with a lowercase first letter
  ("the Voss girl") also matches capitalized, as at the start of a
  sentence.
- Where names overlap, the longer wins: "Mara Voss" is one link, not
  "Mara" and "Voss".
- Names of one character are ignored.

A name that two or more entries use (two characters both called "Hale") is
**ambiguous** and isn't linked. It gets a different underline over a faint
tint; its card, and {scene_editor::GoToEntity} on it, list the candidates.
The inspector lists a scene's ambiguous names.

When the automatic links get it wrong, you can link a passage to an entry by
hand, or stop a name from linking in one place: see [Link
overrides](annotations.md#link-overrides).

## Units and travel
<!-- keywords: location, polity, climate, sovereignty, border, distance, route, road, raw distance, travel, units, league, lightyear, currency, vehicle, race, creature, plant, magic, technology, culture, possessions, inventory, coordinates, brachistochrone -->

Longhand includes 16 built-in Codex types, including **Locations**,
**Polities**, **Vehicles**, **Races**, **Creatures**, **Plants**,
**Institutions**, **Items**, **Factions**, **Languages**, **Magic**,
**Technology**, **Cultures** and **Concepts** (unused types stay hidden in
the binder until you add an entry or turn on **Show empty types**).

- **Locations and Polities.** A **Location** stores its **Type**, **Climate**,
  **Sovereignty**, optional **Coordinates**, and time-spanned **Geography &
  borders** (`located-in`, `borders`) and **Polity & rule** (`part-of-polity`,
  `ruled-by`, `capital-of`) facts. **Polities** (kingdoms, republics, empires,
  city-states, federations) are separate Codex entries that Characters,
  Institutions, Factions and Locations can link to. Everything supports
  time-spanned `changes` and `[valid]` spans, and the entry header shows a live
  geographic and political breadcrumb for the active **View as of…** story
  point.
- **Flexible choices and quantities.** Choice fields with **Allow custom
  values** let you pick from presets or type your own value (choose
  **Custom…**). **Quantity** fields store unit-bearing values verbatim (such as
  `24 leagues`, `14 kn`, `4.2 ly`, or `50 gp`).
- **Raw distances vs. routes.** On a **Location** entry, **Distances** holds
  both **Raw (straight-line)** separation and named **Routes** (roads, trails,
  railways, rivers, sea lanes, air corridors, hyperlanes, portals), each stored
  in its own `codex/travel/routes/<id>.toml` file with optional `[valid]` spans
  (such as winter-closed passes, collapsed bridges, or orbiting planets). Air
  and space modes use raw distance; land and sea modes follow active routes
  (falling back to raw distance as an unbeatable geometric floor) and inherit
  distances from parent `located-in` locations when needed.
- **Units, coordinate frames and travel modes.** Open **Project settings ›
  Units & Travel** to define custom units and currencies (`codex/units.toml`),
  2D/globe/3D coordinate frames (`codex/travel/frames.toml`), and custom travel
  modes (`codex/travel/modes.toml`, with an **Advanced** fold for
  constant-acceleration brachistochrone flight and non-Euclidean jumps). Named
  **Vehicle** Codex entries also act as travel modes automatically.
- **Character appearance and race tables.** Characters include an
  **Appearance** field that opens a dedicated menu for physical traits (Height,
  Build, Eye color, Hair color, Hair style, Skin color by default for humans)
  plus miscellaneous distinguishing features (scars, beauty marks, tattoos, etc.).
  Any **Race** entry can define its own **Appearance table** — directly on
  the race entry or from **Race tables…** inside the Appearance menu — so
  non-human races get their own physical trait fields.
- **Travel continuity checks.** Longhand warns when a non-portal route is
  shorter than raw distance or when raw distances violate the triangle
  inequality. Agents can call `estimate_travel` and `audit_travel` during
  continuity passes to flag characters traveling between dated events or scenes
  faster than the travel-time floor allows.

## Reviewing what agents wrote
<!-- keywords: ai, unreviewed, mark confirmed -->

Agents can fill in the Codex for you. What they write is marked "Generated,
not reviewed" until you check it: **Approve agent item**
({workspace::MarkConfirmed}) marks the selected or open entry as reviewed,
and editing it yourself marks it as yours. Either way, agents can then only
propose changes to it. See [Provenance](agents.md#provenance).
