# Knowledge (who knows what, when)

One file per **fact**. Each file records how every character's relationship to
that fact changes over the story.

```toml
# knowledge/admiral-is-maras-father.toml
id = "admiral-is-maras-father"
statement = "Admiral Hale is Mara's father."
truth = true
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
  { state = "believes_false", from = "start", belief = "Mara's father died at sea.", source = "lira" },
]

[[state]]
who = "@reader"              # pseudo-character, for dramatic irony
changes = [ { state = "knows", at_scene = "prologue" } ]
```

States: `unaware`, `suspects`, `knows`, `believes_false`, `forgot`.

A change can be anchored to a scene (reading order) or an event (story time).
The knowledge views can step through the story in either order.

Every state has a **color plus an icon**; color is never the only signal.
