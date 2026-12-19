# Knowledge (who knows what, when)

One file per atomic **fact** in `codex/facts/<slug>.toml`, with optional
project-defined predicates in `codex/predicates.toml`. Each fact is about one
or more Codex entries (`subjects = [...]`), can carry either a **structured
Subject–Predicate–Target form** (`[structure]`) or a **Codex field link**
(`[field]`) plus an optional **validity span** (`[valid]`), and records how
every character's relationship to that fact changes over the story.

```toml
# codex/facts/admiral-is-maras-father.toml
id = "admiral-is-maras-father"
statement = "Admiral Hale is Mara's father."
truth = true
subjects = ["admiral-hale", "mara-voss"]
provenance = "agent"

[structure]
predicate = "parent-of"
subject = "admiral-hale"
object = { entity = "mara-voss" }
qualifier = "father"
custom_statement = true

[valid]
from = "start"

[[state]]
who = "mara-voss"
changes = [
  { state = "unaware",       from = "start" },
  { state = "suspects",      at_scene = "audience" },
  { state = "knows",         at_scene = "the-letter" },
]

[[state]]
who = "tobin"
changes = [
  { state = "believes_false", from = "start", belief = "Mara's father died at sea.", source = "lira", note = "Told before the voyage." },
]

[[state]]
who = "@reader"              # pseudo-character, for dramatic irony
changes = [ { state = "knows", at_scene = "prologue" } ]
```

## Structured facts and viewpoints

Structured facts encode relationships (`friends-with`, `sibling-of`,
`parent-of`, `enemies-with`, `rival-of`, `mentor-of`, …), preferences
(`likes`, `dislikes`, `fears`, `wants`, `skilled-at`), places (`lives-in`,
`lives-with`, `visiting`, `imprisoned-in`, `travelling-through`,
`travelling-to`), and affiliations (`works-at`, `attends`, `member-of`,
`leads`, `owns`), plus geography (`located-in`, `borders`), politics,
possessions, and any custom predicates defined in
`codex/predicates.toml`. Each predicate stays compact and accepts an optional
`qualifier` (such as `"father"`, `"older sister"`, or `"secretly"`).

A single structured fact projects differently depending on viewpoint:

- **On Subject A's sheet**: rendered in the matching categorized `Facts`
  section (e.g. **Relationships** → `Friends with B`; **Likes & dislikes** →
  `Likes Burgers`) and omitted from **Other facts**.
- **On Target B's sheet** (when `object = { entity = "..." }`): projected
  automatically using the predicate's symmetric or inverse label (e.g.
  `Friends with A`, `Child of Admiral Hale`, or `Resident: Mara` on a
  Location).
- **Elsewhere** (third-party Knowledge pickers, Knowledge Matrix, Reader view):
  rendered as a third-person statement (auto-updated when entries are renamed
  unless `custom_statement = true`).
- **Self-awareness filtering**: participants assumed to know their own
  structured facts (`Both` for mutual relations, `SubjectOnly` for preferences
  and one-sided relations) do not see them in their own **Knowledge** picker or
  list unless explicit `[[state]]` entries exist (for secrets such as unknown
  parentage).

## Validity spans

Facts that change over time (moving house, friends becoming enemies) are stored
as separate atomic facts with complementary `[valid]` spans (`from` and `until`,
each `"start"`, `{ scene = "..." }`, `{ event = "..." }`, or
`{ date = { at = "...", calendar = "..." } }`). Characters' knowledge of the
earlier and later facts stays independent, and Codex sheets' **View as of…**
scrubber filters structured sections to facts active at that story point.

## Codex fields as facts (lazy promotion)

Every canonical Codex field value (anything whose type field does not set
`metadata = true` — excluding authorial notes such as `role`, `summary`,
`depicted_in`, and `threads`, plus `name`, `aliases`, and each time-spanned
field change) represents an in-world fact. Longhand does not clutter
`codex/facts/` with a file for every field up front; instead, a canonical field
value is **lazily promoted** into a tracked `Fact` file on demand — via the
eye icon beside the field on a Codex sheet, by choosing the field in a
character's Knowledge picker, or from **Track field…** in the Knowledge Matrix.

```toml
# codex/facts/mara-voss-born.toml
id = "mara-voss-born"
statement = "Mara Voss's Born is 2 November 1158."
subjects = ["mara-voss"]

[field]
entity = "mara-voss"
key = "born"
# change_from = { event = "the-wedding" }  # optional: links a specific timed change
# custom_statement = false                 # auto-syncs statement when the sheet is edited
```

When the owning Codex entry is edited or renamed, Longhand automatically
synchronizes the linked fact's `statement`, `subjects`, and `valid` span.

## Knowledge states

States: `unaware`, `suspects`, `knows`, `believes_false`, `forgot`.

A change can be anchored to the start (`from = "start"`), a scene (reading
order), an event (story time), or a calendar date (`at_date`, optional
`calendar`). Codex `Facts` (categorized or uncategorized) and `Knowledge`
fields project directly over this canonical store without duplicating fact data
into entity frontmatter. Multi-subject facts appear automatically on every
subject entry's sheet.

In the binder, **Knowledge Matrix** is a single visualizer row under
**Codex › World** rather than a separate mirrored tree of fact files. Facts
whose subjects have all been removed remain visible in the Knowledge Matrix
marked **Unlinked** so knowledge histories are never silently lost.
