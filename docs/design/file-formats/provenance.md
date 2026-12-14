# Provenance

Every derived record (entity, event, fact, thread) has a `provenance` field:

| Value | Meaning | Agent may… |
|---|---|---|
| `agent` | Generated, not reviewed | Overwrite freely |
| `human` | Written or edited by the writer | Only propose changes |
| `confirmed` | Agent-generated, then reviewed by the writer | Only propose changes |

Editing an `agent` record in the app automatically changes it to `human`.
Generated records can be **marked confirmed** with one key (`Ctrl+Alt+Enter`,
"Mark entity reviewed"). Entity sheets show their provenance in the header,
with unreviewed (`agent`) records marked.

**Staleness.** Derived records store `source_hashes` of the scenes they were
derived from. When a scene changes, the records that depend on it are flagged
**stale** in the UI. Agents can ask for the stale set and re-analyze only those
scenes.
