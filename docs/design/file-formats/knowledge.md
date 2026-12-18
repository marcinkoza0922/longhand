# Knowledge (who knows what, when)

One file per atomic **fact** in `codex/facts/<slug>.toml`, with optional
**Fact Groups** in `codex/facts/groups/<slug>.toml` and optional project-defined
predicates in `codex/predicates.toml`. Each fact belongs to at most one group
(`group = "<group-slug>"`), can list the Codex entries it is about
(`subjects = [...]`), can carry a **structured Subject–Predicate–Target form**
(`[structure]`) and optional **validity span** (`[valid]`), and records how
every character's relationship to that fact changes over the story.

```toml
# codex/facts/admiral-is-maras-father.toml
id = "admiral-is-maras-father"
statement = "Admiral Hale is Mara's father."
truth = true
group = "maras-parentage"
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
(`likes`, `dislikes`, `fears`, `wants`, `skilled-at`), and places or
affiliations (`lives-in`, `lives-with`, `works-at`, `attends`, `member-of`,
`leads`, `owns`, `located-in`), plus any custom predicates defined in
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

## Knowledge states and Fact Groups

States: `unaware`, `suspects`, `knows`, `believes_false`, `forgot`.

A change can be anchored to the start (`from = "start"`), a scene (reading
order), an event (story time), or a calendar date (`at_date`, optional
`calendar`). Codex `Facts` (categorized or uncategorized) and `Knowledge`
fields project directly over this canonical store without duplicating fact data
into entity frontmatter.

Fact Groups roll up atomic member facts per character into color + icon + label
completeness states: Green (`Full`), Yellow (`Incomplete`), Orange (`Mixed`),
Red (`Wrong`), plus `Forgot` and `Unaware`. Every state has a **color plus an
icon**; color is never the only signal.

A Fact Group can set an optional `subject = "<entity-id>"` when created for a
specific Codex entry. In the binder, **Facts** live-mirrors the Codex
`Type › Subtype › Entry` hierarchy (hiding empty folders and following renames
or type changes automatically): each fact appears under its primary Codex entry
(`structure.subject`, falling back to the first live entry in `subjects`), each
Fact Group appears under its `subject` (or its members' unanimous primary
entry), and world-level or cross-entity items stay directly under **Facts**.
