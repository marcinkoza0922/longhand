# Structured world data (units, geography, politics and travel)

Longhand models geography, polities, measurements, distances, travel modes,
vehicles, species and inventories across three complementary layers so nothing
is duplicated across files and every detail can change over story time.

## Shared primitives

### Flexible choices (`allow_custom`)

Any `enum` field on a Codex type or manuscript schema may set
`allow_custom = true`. Curated `options` appear as suggestions in pickers while
the writer can still enter any custom value directly. Values remain compatible
with time-spanned `changes` and queries.

### Units and quantities (`codex/units.toml`, `FieldKind::Quantity`)

A `quantity` field stores `{ value, unit }` verbatim as entered (for example
`{ value = 24, unit = "league" }` or `{ value = 4.2, unit = "ly" }`), with an
optional `dimension` on the field definition (`"length"`, `"mass"`,
`"speed"`, `"acceleration"`, `"currency"`, or any custom dimension).

Built-in dimensions need no configuration file:

- **`length`** (base `m`, `f64` math): `m`, `km`, `ft`, `yd`, `mi`, `nmi`,
  `au`, `ls`, `lm`, `lh`, `ld`, `ly`, `pc`, `kly`.
- **`mass`** (base `kg`): `g`, `kg`, `t`, `oz`, `lb`, `ton`.
- **`speed`** (base `m/s`): `<length>/<time>` (such as `km/h`, `mi/h`,
  `ly/d`, `league/d`), plus `kn` and `c`.
- **`acceleration`** (base `m/s^2`): `m/s2`, `g`.

Optional `codex/units.toml` adds project-defined units, currencies and custom
non-Euclidean dimensions (chainable and cycle-checked like calendar epochs):

```toml
[[unit]]
id = "pace"
singular = "pace"
plural = "paces"
dimension = "length"
value = 1.4
in_unit = "m"

[[unit]]
id = "league"
singular = "league"
plural = "leagues"
dimension = "length"
value = 3000
in_unit = "pace"

[[unit]]
id = "copper"
singular = "copper"
plural = "coppers"
symbol = "cp"
dimension = "currency:calder"
base = true

[[unit]]
id = "silver"
singular = "silver"
plural = "silver"
symbol = "sp"
dimension = "currency:calder"
value = 12
in_unit = "copper"

[[unit]]
id = "jump"
singular = "jump"
plural = "jumps"
dimension = "hyperspace"
base = true
```

## Codex types and relations

- **`Location`**: `kind` (`allow_custom`), `climate` (`allow_custom`),
  `sovereignty` (`allow_custom`), optional `coordinates` (`{ frame, x, y }`,
  `{ frame, lat, lon }`, or `{ frame, x, y, z }`, time-spannable via
  `changes`), `summary`, plus projected **Geography & Politics**,
  **Distances & Travel**, **Residents & places**, and **Other facts**.
- **`Polity`** (new default type, hidden until it has entries): `kind`,
  `sovereignty`, `government`, `currency`, `summary`, plus projected
  **Territory & Borders**, **Leadership & Diplomacy**, **Citizens &
  Institutions**, and **Other facts**.
- **`Vehicle`** (new default type, hidden until used): `kind`, `medium`,
  `max_speed`, `typical_speed`, `max_hours_per_day`, `fixed_overhead`,
  `capacity`, `length`, `mass`, optional Advanced `model`/`accel`/`rate_per_unit`,
  plus **Owner & Crew** and **Other facts**. Any Vehicle entry can be selected
  directly as a travel mode in travel estimation and audits.
- **`Species`** (new default type, hidden until used): `lifespan`,
  `typical_height`, `typical_mass`, `preferred_climate`, `diet`, `senses`,
  `default_travel_mode`, `summary`, `Facts`. `Character` gains an optional
  `species` ref field.
- **`Item` and Possessions**: `Item` adds optional `weight` and `value` quantity
  fields. Structured facts gain an optional `quantity` on `[structure]` and
  `possessions` predicates (`carries`, `stored-in`, alongside `owns`),
  projecting onto Character, Location, Vehicle and Item sheets.
- **`Magic`**: stays deliberately unstructured on `Concept` (`kind = "magic"`),
  which gains a `Facts` section for free-form canonical facts.

### Built-in geography and politics predicates

- `geography`: `located-in` (*Located in* / *Contains*), `borders` (*Borders*, symmetric).
- `politics`: `part-of-polity` (*Part of* / *Governs*), `ruled-by` (*Ruled by* / *Rules*),
  `capital-of` (*Capital of* / *Capital*), `citizen-of` (*Citizen of* / *Citizen*),
  `operates-in` (*Operates in* / *Hosts*), `vassal-of` (*Vassal of* / *Overlord of*),
  `at-war-with` (*At war with*, symmetric).
- `possessions`: `carries` (*Carries* / *Carried by*), `stored-in` (*Stored in* / *Contains item*).

Walking active `located-in` and `part-of-polity` facts at any story point
resolves a Location's live geographic and political breadcrumb.

## Travel (`codex/travel/`)

All travel files live under `codex/travel/` (`travel` is a reserved folder
under `codex/`):

- **`codex/travel/frames.toml`** (optional): coordinate frames (`planar_2d`,
  `spherical` with planet radius defaulting to Earth `6371 km`, `space_3d`).
  Locations sharing a frame automatically have computed `raw` distances.
- **`codex/travel/modes.toml`** (optional): custom or overridden travel modes
  extending built-in presets (walking, forced march, horse, carriage, sailing
  ship, steam train, car, commercial jet, sublight). Standard fields:
  `medium`, `max_speed` (used for the floor), optional `typical_speed`,
  `max_hours_per_day`, `fixed_overhead`, optional `[valid]` span. Advanced
  fields: `model = "brachistochrone"` with `accel` and optional `max_speed`
  cap (relativistic Lorentz math near `c`), or non-Euclidean `dimension` +
  `min_time_per_unit` (e.g. hyperspace `jump`).
- **`codex/travel/routes/<slug>.toml`** (one file per link): either a
  **`raw`** (straight-line/geodesic) distance or a **`route`** (`road`,
  `trail`, `rail`, `river`, `sea`, `air_corridor`, `hyperlane`, `portal`) with
  `from`, `to`, `length` (and/or direct `min_time`), `bidirectional` (with
  optional `reverse_factor` for rivers/winds), `medium`, `terrain_factor`,
  `allowed_modes`/`blocked_modes`, `[valid]` span, `provenance` and
  `source_hashes`.

## Travel-time floors and continuity audits

Given `(from, to, at, mode)`:

1. Resolve active routes and coordinate-derived `raw` distances at `at`.
2. If an endpoint has no direct routes, walk up `located-in` to inherit its
   parent location's distances (reporting the result as **Inherited**).
3. Air/space modes use `raw` distances (and refuse to treat a winding road as
   an air floor); land/sea modes use shortest active matching routes via
   Dijkstra, falling back to `raw` as an unbeatable hard floor plus a
   circuity-adjusted realistic estimate (`1.25×` default).
4. Geometry checks warn when a non-portal route is shorter than the active
   `raw` distance or when Euclidean `raw` links violate the triangle
   inequality.
5. `audit_travel` compares every consecutive dated event/scene pair
   (`[s1, e1)` → `[s2, e2)`) for each character against the travel-time floor:
   `floor > e2 - s1` is **impossible**; `s2 - e1 < floor <= e2 - s1` is
   **tight**.
