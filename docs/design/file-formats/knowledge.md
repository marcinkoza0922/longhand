# Knowledge (who knows what, when)

One file per atomic **fact** in `codex/facts/<slug>.toml`, with optional
**Fact Groups** in `codex/facts/groups/<slug>.toml`. Each fact belongs to at
most one group (`group = "<group-slug>"`), can list the Codex entries it is
about (`subjects = [...]`), and records how every character's relationship to
that fact changes over the story.

```toml
# codex/facts/admiral-is-maras-father.toml
id = "admiral-is-maras-father"
statement = "Admiral Hale is Mara's father."
truth = true
group = "maras-parentage"
subjects = ["admiral-hale", "mara-voss"]
provenance = "agent"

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

States: `unaware`, `suspects`, `knows`, `believes_false`, `forgot`.

A change can be anchored to the start (`from = "start"`), a scene (reading
order), an event (story time), or a calendar date (`at_date`, optional
`calendar`). Codex `Facts` and `Knowledge` fields project directly over this
canonical store without duplicating fact data into entity frontmatter.

Fact Groups roll up atomic member facts per character into color + icon + label
completeness states: Green (`Full`), Yellow (`Incomplete`), Orange (`Mixed`),
Red (`Wrong`), plus `Forgot` and `Unaware`. Every state has a **color plus an
icon**; color is never the only signal.
