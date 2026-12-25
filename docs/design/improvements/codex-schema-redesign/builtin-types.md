# Built-in Codex types

Hardcoded top-level Codex registry (`crates/longhand-core/src/entity/builtins.rs`,
exported from `crates/longhand-core/src/entity.rs`), default TOML definitions,
and binder visibility rules.

## The 16 built-in top-level types

| # | `id` | `name` | `plural` | `icon` | `no_auto_link` | `default_shown_when_empty` |
|---|---|---|---|---|---|---|
| 1 | `character` | `Character` | `characters` | `user` | `false` | `true` |
| 2 | `location` | `Location` | `locations` | `map` | `false` | `true` |
| 3 | `event` | `Event` | `events` | `calendar` | `true` | `true` |
| 4 | `polity` | `Polity` | `polities` | `flag` | `false` | `false` |
| 5 | `institution` | `Institution` | `institutions` | `landmark` | `false` | `false` |
| 6 | `faction` | `Faction` | `factions` | `users` | `false` | `false` |
| 7 | `item` | `Item` | `items` | `box` | `false` | `false` |
| 8 | `vehicle` | `Vehicle` | `vehicles` | `ship` | `false` | `false` |
| 9 | `race` | `Race` | `races` | `dna` | `false` | `false` |
| 10 | `creature` | `Creature` | `creatures` | `paw-print` | `false` | `false` |
| 11 | `plant` | `Plant` | `plants` | `leaf` | `false` | `false` |
| 12 | `language` | `Language` | `languages` | `languages` | `false` | `false` |
| 13 | `magic` | `Magic` | `magic` | `sparkles` | `false` | `false` |
| 14 | `technology` | `Technology` | `technologies` | `cpu` | `false` | `false` |
| 15 | `culture` | `Culture` | `cultures` | `globe` | `false` | `false` |
| 16 | `concept` | `Concept` | `concepts` | `lightbulb` | `false` | `false` |

> **Calendars** remain a built-in special Codex section (`codex/calendars/`),
> unchanged.
> **Binder display**: top-level types display `capitalize(plural)` (so
> **Races**, **Creatures**, **Plants**, etc.) automatically via
> `codex_type_item` in `crates/longhand/src/binder.rs`. Add a unit test in
> `crates/longhand/src/assets.rs` verifying every built-in type's default icon
> exists in `Assets` (fallback to a bundled Lucide icon if `dna` is absent in
> the vendored icon set).

## Default TOML files (`crates/longhand-core/src/defaults/types/`)

Keep embedded TOML files for all 16 built-in top-level types plus the 3
default character subtypes, parsed via `LazyLock` in `builtins.rs`. Remove
`species.toml`.

- **Unchanged built-in top-level TOMLs**: `event.toml`, `polity.toml`,
  `institution.toml`, `faction.toml`, `item.toml`, `vehicle.toml`,
  `language.toml`, `concept.toml`.
- **Updated `character.toml`**: update the `species` field to reference `race`:
  ```toml
  [[field]]
  key = "race"
  name = "Race"
  kind = "ref"
  to = "race"
  ```
  And update `appearance` help text to say *"using this character's race table
  or the Human default."*
  - **Appearance lookup** (`crates/longhand-core/src/entity/appearance.rs` &
    `crates/longhand/src/workspace/appearance.rs`):
    - Rename `SPECIES_KEY` → `RACE_KEY = "race"` cleanly (no `species` fallback).
    - Resolve a character's appearance table via `meta.extra.get(RACE_KEY)`.
    - Match race appearance tables (and `"human"`) via
      `entity_type_is_or_subtype_of(&kind, &race_slug)`.
- **Updated `location.toml`**: add built-in travel field right after
  `coordinates` (before `summary`):
  ```toml
  [[field]]
  key = "travel"
  name = "Distances & travel"
  kind = "travel"
  help = "Pairwise distances, routes and travel times from this location."
  ```
- **Updated `language.toml`**: update `speakers` help text from `"species"` to
  `"races"`.
- **New `race.toml`** (replaces `species.toml` for sapient peoples/species):
  ```toml
  name = "Race"
  plural = "races"
  icon = "dna"

  [[field]]
  key = "aliases"
  kind = "list"
  help = "Other names for this race or people. Used for automatic links."

  [[field]]
  key = "lifespan"
  name = "Lifespan"
  kind = "text"
  help = "Typical lifespan (for example, 80 years or 3 centuries)."

  [[field]]
  key = "typical_height"
  name = "Typical height"
  kind = "quantity"
  dimension = "length"

  [[field]]
  key = "typical_mass"
  name = "Typical mass"
  kind = "quantity"
  dimension = "mass"

  [[field]]
  key = "preferred_climate"
  name = "Preferred climate"
  kind = "enum"
  allow_custom = true
  options = ["tropical", "arid", "mediterranean", "temperate", "continental", "oceanic", "alpine", "polar", "subterranean", "vacuum", "toxic", "artificial", "other"]

  [[field]]
  key = "diet"
  name = "Diet"
  kind = "text"

  [[field]]
  key = "senses"
  name = "Senses & traits"
  kind = "list"

  [[field]]
  key = "appearance_table"
  name = "Appearance table"
  kind = "appearance_table"
  metadata = true
  help = "Physical traits shown in the Appearance menu for characters of this race. Leave empty to use the Human default."

  [[field]]
  key = "default_travel_mode"
  name = "Default travel mode"
  kind = "text"
  help = "Travel mode ID used by default (for example, walking)."

  [[field]]
  key = "summary"
  kind = "longtext"
  metadata = true

  [[field]]
  key = "facts"
  name = "Facts & biology"
  kind = "facts"
  help = "Canonical facts about this race."
  ```
- **New `creature.toml`**:
  ```toml
  name = "Creature"
  plural = "creatures"
  icon = "paw-print"

  [[field]]
  key = "aliases"
  kind = "list"
  help = "Other names for this creature. Used for automatic links."

  [[field]]
  key = "kind"
  name = "Kind"
  kind = "enum"
  allow_custom = true
  options = ["animal", "monster", "mount", "pest", "spirit", "construct", "other"]

  [[field]]
  key = "habitat"
  name = "Habitat"
  kind = "text"
  help = "Typical environment or biome."

  [[field]]
  key = "preferred_climate"
  name = "Preferred climate"
  kind = "enum"
  allow_custom = true
  options = ["tropical", "arid", "mediterranean", "temperate", "continental", "oceanic", "alpine", "polar", "subterranean", "vacuum", "toxic", "artificial", "other"]

  [[field]]
  key = "lifespan"
  name = "Lifespan"
  kind = "text"

  [[field]]
  key = "typical_height"
  name = "Typical size"
  kind = "quantity"
  dimension = "length"

  [[field]]
  key = "typical_mass"
  name = "Typical mass"
  kind = "quantity"
  dimension = "mass"

  [[field]]
  key = "diet"
  name = "Diet"
  kind = "text"

  [[field]]
  key = "traits"
  name = "Traits & behavior"
  kind = "list"

  [[field]]
  key = "summary"
  kind = "longtext"
  metadata = true

  [[field]]
  key = "facts"
  name = "Facts & ecology"
  kind = "facts"
  help = "Canonical facts about this creature."
  ```
- **New `plant.toml`**:
  ```toml
  name = "Plant"
  plural = "plants"
  icon = "leaf"

  [[field]]
  key = "aliases"
  kind = "list"
  help = "Other names for this plant or fungus. Used for automatic links."

  [[field]]
  key = "kind"
  name = "Kind"
  kind = "enum"
  allow_custom = true
  options = ["tree", "shrub", "herb", "flower", "fungus", "crop", "vine", "algae", "other"]

  [[field]]
  key = "habitat"
  name = "Habitat"
  kind = "text"
  help = "Where it grows (soil, biome, elevation)."

  [[field]]
  key = "preferred_climate"
  name = "Preferred climate"
  kind = "enum"
  allow_custom = true
  options = ["tropical", "arid", "mediterranean", "temperate", "continental", "oceanic", "alpine", "polar", "subterranean", "vacuum", "toxic", "artificial", "other"]

  [[field]]
  key = "uses"
  name = "Uses & properties"
  kind = "longtext"
  help = "Medicinal, culinary, toxic, magical or material uses."

  [[field]]
  key = "summary"
  kind = "longtext"
  metadata = true

  [[field]]
  key = "facts"
  name = "Facts & botany"
  kind = "facts"
  help = "Canonical facts about this plant."
  ```
- **New `magic.toml`**:
  ```toml
  name = "Magic"
  plural = "magic"
  icon = "sparkles"

  [[field]]
  key = "aliases"
  kind = "list"
  help = "Other names for this magic system, school or spell. Used for automatic links."

  [[field]]
  key = "kind"
  name = "Kind"
  kind = "enum"
  allow_custom = true
  options = ["system", "school", "spell", "ritual", "curse", "enchantment", "phenomenon", "other"]

  [[field]]
  key = "source"
  name = "Source & fuel"
  kind = "text"
  help = "What powers or enables this magic."

  [[field]]
  key = "limits"
  name = "Rules & limitations"
  kind = "longtext"
  help = "Costs, constraints, taboos and hard limits."

  [[field]]
  key = "summary"
  kind = "longtext"
  metadata = true

  [[field]]
  key = "affiliations"
  name = "Practitioners & orders"
  kind = "facts"
  category = "affiliations"
  help = "People, factions or institutions that practice or regulate this magic."

  [[field]]
  key = "facts"
  name = "Canonical facts"
  kind = "facts"
  help = "Canonical facts and rules about this magic."
  ```
- **New `technology.toml`**:
  ```toml
  name = "Technology"
  plural = "technologies"
  icon = "cpu"

  [[field]]
  key = "aliases"
  kind = "list"
  help = "Other names for this technology. Used for automatic links."

  [[field]]
  key = "kind"
  name = "Kind"
  kind = "enum"
  allow_custom = true
  options = ["device", "system", "weapon", "medicine", "infrastructure", "software", "science", "material", "other"]

  [[field]]
  key = "era"
  name = "Era / tech level"
  kind = "text"

  [[field]]
  key = "limits"
  name = "Constraints & requirements"
  kind = "longtext"
  help = "Power, cost, maintenance, scarcity and failure modes."

  [[field]]
  key = "summary"
  kind = "longtext"
  metadata = true

  [[field]]
  key = "affiliations"
  name = "Inventors & users"
  kind = "facts"
  category = "affiliations"
  help = "People, polities or institutions that build or rely on this technology."

  [[field]]
  key = "facts"
  name = "How it works & facts"
  kind = "facts"
  help = "Canonical facts about this technology."
  ```
- **New `culture.toml`**:
  ```toml
  name = "Culture"
  plural = "cultures"
  icon = "globe"

  [[field]]
  key = "aliases"
  kind = "list"
  help = "Other names for this culture or tradition. Used for automatic links."

  [[field]]
  key = "kind"
  name = "Kind"
  kind = "enum"
  allow_custom = true
  options = ["ethnic", "regional", "religious", "subculture", "nomadic", "civic", "other"]

  [[field]]
  key = "region"
  name = "Region / homeland"
  kind = "text"

  [[field]]
  key = "languages"
  name = "Languages"
  kind = "ref"
  to = "language"
  multiple = true
  help = "Languages or dialects associated with this culture."

  [[field]]
  key = "values"
  name = "Values & beliefs"
  kind = "longtext"
  help = "Worldview, religion, ethics and social norms."

  [[field]]
  key = "customs"
  name = "Customs & traditions"
  kind = "longtext"
  help = "Rituals, holidays, etiquette, dress and cuisine."

  [[field]]
  key = "summary"
  kind = "longtext"
  metadata = true

  [[field]]
  key = "geography"
  name = "Regions & homelands"
  kind = "facts"
  category = "geography"

  [[field]]
  key = "politics"
  name = "Polities"
  kind = "facts"
  category = "politics"

  [[field]]
  key = "relationships"
  name = "Relations"
  kind = "facts"
  category = "relationships"
  help = "Allies, rivals and cultural ties."

  [[field]]
  key = "facts"
  name = "Other facts"
  kind = "facts"
  help = "Canonical facts about this culture."
  ```
- **Prebaked default subtypes** (3 total — under `character`):
  - Existing: `character-main.toml`, `character-supporting.toml`,
    `character-minor.toml`.

## Binder visibility rule for default subtypes

Update `EntityType::default_shown_when_empty`:
- A built-in top-level type defaults to visible when empty iff
  `matches!(id.as_str(), "character" | "location" | "event")`.
- A **default prebaked subtype** (`character-main`, `character-supporting`,
  `character-minor`) inherits its **parent's** default visibility when
  `show_when_empty` is `None`.
- A **writer-created subtype** still defaults to `true` (`show_when_empty` when
  `None`) so creating a subtype shows up immediately.
- Helpers: `pub fn is_default_subtype(id: &Slug) -> bool` and
  `pub fn is_builtin_top_level(id: &Slug) -> bool`.
