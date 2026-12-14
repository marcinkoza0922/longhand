# Automatic entity links

- Names and `aliases` from all entities are matched in the manuscript with word
  boundaries, including possessives ("Mara's", "Voss’"). Matching is
  case-sensitive, except that a name with a lowercase first letter ("the
  Voss girl") also matches capitalized at the start of a sentence. Where
  matches overlap, the leftmost and then the longest wins ("Mara Voss" over
  "Mara"). The matching lives in `longhand-core` (`mentions`), for the MCP
  server's `list_mentions` too.
- Matches are underlined subtly. Hovering shows a summary card (name, type,
  aliases, the `summary` field or the sheet's first paragraph), and a key
  jumps to the entity (`F12`; `g d` in Helix and Vim). Entity sheets link
  other entities too.
- An ambiguous name is marked differently (a warning-colored underline and a
  faint tint); its card, and the jump key on it, list the candidates.
- An alias shared by two entities is **not** linked automatically; it is
  listed as ambiguous (in the inspector).
- `link` and `no-link` annotations override the matching (with annotations,
  milestone 4). An override claims its range first, and automatic matching
  runs around it, so a `link` also settles an ambiguous name. A `link` to an
  entity that no longer exists (deleted; changing an entity's id retargets
  links) isn't a mention, and still keeps automatic links out of its range;
  the editor shows it as broken.
- The mention index (which scenes mention which entities) is always rebuilt
  from the files. Through milestone 3 it is built in memory when a project
  opens, which takes milliseconds for a novel; it moves into the SQLite
  cache if full-text search (milestone 5) needs it there.
