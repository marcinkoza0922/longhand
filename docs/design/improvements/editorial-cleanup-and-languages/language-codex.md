# Part 2: Language Codex category

Add **Language** as a built-in Codex entity type (`codex/types/language.toml`)
with a structured **`Lexicon`** field (`FieldKind::Lexicon`) for defining
custom languages, dialects, alien slang, regional cant and in-world idioms.
Every unrecognized word in a Language entry's lexicon automatically feeds into
Harper's spell checker without auto-linking in prose, while
**Manuscript settings › Language › Dictionary** (`longhand.toml`) remains the
fast allowlist for one-off real-world/foreign spell-check exceptions.

---

## Phase 3: Core model, presets, Harper and MCP (`longhand-core`, `longhand-mcp`)

### 3.1 Data model (`crates/longhand-core/src/entity/lexicon.rs` — new)

Create `crates/longhand-core/src/entity/lexicon.rs` and re-export its public
items from `crates/longhand-core/src/entity.rs`:

```rust
/// Default field key for a language's vocabulary and phrases table.
pub const LEXICON_KEY: &str = "lexicon";

/// One entry in a language's lexicon (a single word or a multi-word idiom/phrase).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexiconEntry {
    /// Canonical word or phrase (e.g. `"beltalowda"`, `"by the Ash"`, `"darin"`).
    pub term: String,
    /// Optional inflections, plurals, or alternate spellings (e.g. `["darini"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<String>,
    /// Optional category tag (e.g. `"word"`, `"slang"`, `"idiom"`, `"curse"`,
    /// `"greeting"`, `"title"`). Free text so writers can extend it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// Translation, figurative meaning, or usage/register notes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub meaning: String,
}
```

Implement helpers mirroring `crates/longhand-core/src/entity/appearance.rs`:

- `LexiconEntry::new(term, forms, kind, meaning)`
- `LexiconEntry::cleaned(&self) -> Option<Self>`: trims `term`, `kind`,
  `meaning`; trims each item in `forms`, drops blanks and case-exact duplicates
  (including duplicates of `term`); returns `None` if `term` is empty.
- `parse_lexicon(value: &serde_json::Value) -> Result<Vec<LexiconEntry>, String>`:
  - Accepts a JSON array of objects matching `LexiconEntry` (or shorthand string
    elements converted to `LexiconEntry { term: s, ..Default::default() }` for
    ergonomic hand-editing in YAML frontmatter).
  - Rejects non-arrays with a clear error message.
  - Cleans entries, drops blank terms, and deduplicates exact duplicate `term`
    strings (preserving order, first wins).
- `lexicon_to_json(entries: &[LexiconEntry]) -> Option<serde_json::Value>`:
  - Cleans entries; returns `None` when empty (so the frontmatter key is omitted
    cleanly), or `Some(Value::Array(...))` otherwise.
- `lexicon_spell_terms(entries: &[LexiconEntry]) -> impl Iterator<Item = &str>`:
  - Yields `entry.term.as_str()` followed by every `form.as_str()` in `entry.forms`.
- `lexicon_summary_text(entries: &[LexiconEntry]) -> String`:
  - Joins non-empty `term`, `forms` and `meaning` text for search indexing.

On disk in YAML frontmatter (`codex/languages/aelish.md`):

```yaml
---
id: aelish
type: language
name: Aelish
kind: language
script: Runic
lexicon:
  - term: darin
    forms: [darini]
    kind: word
    meaning: hearth-guard; sworn watchman
  - term: by the Ash
    kind: curse
    meaning: mild oath invoking the burned capital
---
Phonology, cadence, and naming notes in ordinary Markdown.
```

### 3.2 `FieldKind::Lexicon`

Add `FieldKind::Lexicon` (`#[serde(rename = "lexicon")]`) to
`crates/longhand-core/src/fields.rs`:

- Update `FieldKind::ALL` (count becomes 18).
- Keep `FieldKind::MANUSCRIPT` unchanged (`Lexicon` is Codex-only).
- `is_codex_only`: include `Self::Lexicon`.
- `key()`: `"lexicon"`.
- `label()`: `"Lexicon"`.
- `supports_multiple()`: `false`.

Update every exhaustive `match FieldKind` site (no wildcards):

- `crates/longhand-core/src/fields/order.rs` (place next to `AppearanceTable`).
- `crates/longhand-core/src/agent/fields.rs`:
  - Validate with `parse_lexicon(value)` and normalize with `lexicon_to_json(&parsed)`.
  - Include `FieldKind::Lexicon` in the type-editor/proposal validation arms alongside `AppearanceTable`.
- `crates/longhand-core/src/story/field_facts.rs`:
  - Exclude `FieldKind::Lexicon` from canonical field-fact promotion alongside `Facts | Knowledge | AppearanceTable`.
- `crates/longhand-core/src/dataset/catalogue.rs`:
  - Map `FieldKind::Lexicon` to `Text` column type alongside `AppearanceTable`.
- `crates/longhand-core/src/search/corpus.rs`:
  - In `sheet_fields()`, index `(FieldKind::Lexicon, Some(val))` by parsing with `parse_lexicon(val)` and pushing `(Field::Value(def.key.clone()), lexicon_summary_text(&entries))` when non-empty. This lets Find/Replace and MCP `search` find conlang words, alternate forms and English meanings inside Language entries.
- `crates/longhand-mcp/src/read/codex.rs`:
  - Handle `FieldKind::Lexicon` wherever `AppearanceTable` is handled; `read_entity` already emits the TOML/YAML block of `meta`, so agents immediately see the full lexicon table.
- `crates/longhand-core/src/defaults/agents.md`:
  - Add `lexicon` to the `[[field]]` kind list and briefly document that Language entries store words, inflections and idioms in `lexicon` (automatically recognized by the spell checker).

### 3.3 Default `language` Codex type and presets

Create `crates/longhand-core/src/defaults/types/language.toml`:

```toml
name = "Language"
plural = "languages"
icon = "languages"

[[field]]
key = "aliases"
kind = "list"
help = "Other names for this language or dialect. Used for automatic links."

[[field]]
key = "kind"
name = "Kind"
kind = "enum"
allow_custom = true
options = ["language", "dialect", "slang", "cant", "pidgin", "sign", "script", "other"]

[[field]]
key = "parent"
name = "Parent language"
kind = "ref"
to = "language"
help = "Root or parent language this dialect, slang or descendant derives from."

[[field]]
key = "speakers"
name = "Speakers"
kind = "ref"
multiple = true
help = "Characters, polities, species, factions or places that use this speech."

[[field]]
key = "script"
name = "Script"
kind = "text"
help = "Writing system, if any (for example, Runic, Syllabary, or Spoken only)."

[[field]]
key = "lexicon"
name = "Lexicon"
kind = "lexicon"
metadata = true
help = "Words, inflections, slang and idioms. Unrecognized words here are accepted by the spell checker."

[[field]]
key = "summary"
kind = "longtext"
metadata = true
help = "Tone, cadence, naming feel and brief overview."

[[field]]
key = "facts"
name = "Facts & notes"
kind = "facts"
help = "Canonical facts about this language."
```

Wire it into defaults and presets:

- `crates/longhand-core/src/entity.rs`: add `("language", include_str!("defaults/types/language.toml"))` to `DEFAULT_TYPES`.
- `EntityType::default_shown_when_empty`: keep returning `false` for `"language"` (same as `species`, `polity`, `concept`) so non-worldbuilding projects stay uncluttered until a Language entry is added or shown via **Show empty types**.
- `crates/longhand-core/src/entity/presets.rs`:
  - `default_parsed_types()` already loads every entry in `DEFAULT_TYPES`, so `GenrePreset::General`, `Fantasy`, `SciFi`, `Mystery`, `Historical` automatically inherit `language`.
  - In `GenrePreset::Nonfiction`, keep `retain` as-is (or leave `language` out of Nonfiction starter types).
- Verify `crates/longhand/src/assets.rs` test `type_icons_are_lucides_by_name` passes for `"languages"` (if `icons/languages.svg` is absent in bundled Lucide assets, fall back to `"message-square-text"` or `"book-a"` and verify with `cargo nextest`).

### 3.4 Harper spell-checker integration

Update `crates/longhand-core/src/language.rs`, `language/dictionary.rs`,
`project/settings.rs` and `project/refresh/codex.rs`:

1. **Collect lexicon terms across the Codex (`project/settings.rs`):**
   - Add a helper `Project::lexicon_terms(&self) -> Vec<String>` that iterates all `self.entities.values()`, resolves each entity's type (`self.resolved_entity_type(&meta.kind)`), finds all fields with `FieldKind::Lexicon`, parses `meta.extra.get(&def.key)` with `parse_lexicon`, and collects all `lexicon_spell_terms(&entries)`.
   - Pass both Codex entity `names` (names + aliases) and `lexicon_terms` from **both** `language_checker_builder` and `language_checker_builder_for_scene`.
   - **Important:** Do **not** add lexicon terms to `entity::link_names()` or `Mentions` — lexicon words must **not** auto-link in prose. Only the Language entity's own `name` and `aliases` auto-link (normal entity behavior).

2. **Ingest lexicon words into `Checker` (`language.rs` & `language/dictionary.rs`):**
   - Add `Checker::new_with_style_and_lexicon` (keeping `Checker::new` and `Checker::new_with_style` forwarding with empty lexicon so existing callers/tests stay clean).
   - Add `lexicon_words: HashSet<String>` (lowercased, normalized curly apostrophe `’` → `'`) on `Checker`.
   - For each phrase in `lexicon_terms`, iterate `words(phrase)`:
     - Check if Harper's `curated` dictionary already knows the word (either exact or lowercased, in all dialects — same check as `dictionary::add_word`).
     - If **already in `curated`**: skip! (This guarantees an English idiom like *"by the Ash"* never weakens Harper's English grammar rules on *"by"*, *"the"* or *"Ash"*.)
     - If **not in `curated`**:
       - Add to `project: MutableDictionary` via `add_word(&mut project, &*curated, word, meta)` (using `proper_noun()` when capitalized, `DictWordMetadata::default()` otherwise — which also adds the `'s` possessive).
       - Insert `word.replace('’', "'").to_lowercase()` into `self.lexicon_words`.
   - In `Checker::check`, skip a diagnostic when `self.is_name(&text) || self.is_lexicon(&text)`, where `is_lexicon` returns `true` only when `text` contains at least one word and **every** word (after `strip_possessive` and lowercasing) is in `self.lexicon_words`. This suppresses false English grammar lints on runs of invented conlang words (e.g. *"Valar morghulis"*) without muting lints on surrounding English prose.

3. **External-edit refresh (`project/refresh/codex.rs`):**
   - When an entity file changes on disk, check whether any `FieldKind::Lexicon` field value changed alongside `entity::link_names(old_meta) != entity::link_names(new.meta())`. Because `workspace/external.rs` calls `self.codex_changed(cx)` whenever `changes.entities` is non-empty (which calls `self.language_changed(cx)`), verify an external edit to a Language sheet's `lexicon` rebuilds the live `Checker` automatically.

---

## Phase 4: Lexicon UI, editor workflow and documentation (`crates/longhand`, `docs/`)

### 4.1 Entity-sheet summary and modal editor

Mirror the existing `AppearanceTable` implementation (`sheet/appearance.rs` +
`workspace/appearance/table_dialog.rs`) so the visual language matches the rest
of Longhand:

- `crates/longhand/src/sheet/events.rs`:
  - Add `EditLexicon { field_index: usize }` to `EntitySheetEvent`.
- `crates/longhand/src/sheet/lexicon.rs` (new):
  - `EntitySheet::lexicon(&self, ix: usize) -> Option<(String, Vec<LexiconEntry>)>`
  - `EntitySheet::set_lexicon(&mut self, ix: usize, entries: Vec<LexiconEntry>, cx: &mut Context<Self>)`
  - `EntitySheet::render_lexicon_field(&self, ix: usize, def: &FieldDef, cx: &mut Context<Self>) -> AnyElement`:
    - Displays compact chips/rows for up to the first ~8 entries (showing **term** + truncated **meaning**, plus a `+{n} more` muted chip when longer) and an **Edit…** / **Add words…** button.
    - Clicking the card or button emits `EntitySheetEvent::EditLexicon { field_index: ix }`.
- Wire `FieldKind::Lexicon` in `sheet.rs`, `sheet/{schema,layout,controls,edits,refs,changes,view,view/values}.rs`, `manuscript/controls.rs`, and `workspace/novel_settings/fields/field_dialog.rs` (every place `FieldKind::AppearanceTable` appears).
- `crates/longhand/src/workspace/lexicon.rs` (new):
  - Modal dialog `open_lexicon_editor(&mut self, sheet: Entity<EntitySheet>, ix: usize, window: &mut Window, cx: &mut Context<Self>)` modeled on `table_dialog.rs`:
    - Header with a filter input (search by term, form or meaning) and **Add entry** button.
    - Scrollable list of editable rows, each with:
      - **Term** input (`placeholder: "Word or phrase (e.g. darin, by the Ash)"`)
      - **Forms** input (`placeholder: "Plurals / variants, comma-separated"`)
      - **Kind** input or compact selector (`word`, `slang`, `idiom`, `curse`, `greeting`, `title`, or custom)
      - **Meaning** input (`placeholder: "Meaning or usage notes"`)
      - Up/Down reorder buttons and Delete row button.
    - Footer showing entry count, **Cancel**, and primary **Save** button.
    - Saving calls `sheet.update(cx, |s, cx| s.set_lexicon(ix, entries, cx))`, saves the sheet, and triggers `ws.codex_changed(cx)` (which rebuilds Harper immediately).
- Handle `EntitySheetEvent::EditLexicon { field_index }` in `workspace/codex.rs` (and `workspace/notes.rs` for notes using a Language template).

### 4.2 Optional quick-add from prose spelling squiggle

Keep the right-click context menu clean and fast:

- **Add “word” to dictionary** stays unchanged and writes to `longhand.toml` (`[language] dictionary`) — fast path for foreign words, surnames and general exceptions.
- When the project has **at least one Language entry** (an entity whose resolved type has a `FieldKind::Lexicon` field), also offer **"Add “word” to language lexicon…"** in the editor context menu (`crates/longhand/src/editor/context_menu.rs`, right under `Add “word” to dictionary`) and on the spelling hover card (`crates/longhand/src/editor/diagnostics/card.rs`):
  - If there is exactly one Language entry, open a compact modal pre-filled with `term = word` (plus optional `forms`, `kind`, `meaning`) targeting that Language.
  - If there are multiple Language entries, show a picker to choose which Language entry first, then open the compact add-entry modal (or append directly with optional meaning).
  - Saving appends the `LexiconEntry` to that Language entity's `lexicon` field, saves it, and triggers `codex_changed(cx)` so the red squiggle vanishes immediately.

### 4.3 Documentation and manual updates

Update every affected user manual page and design doc (keeping all links valid
for `cargo xtask lint`):

- `crates/longhand/manual/agents.md`: remove Style Sheet and Editorial checks sections; document **Story › Agent** (`Open Agent`, `Choose Agent…`, `Agent Instructions…`).
- `crates/longhand/manual/annotations.md`: remove the Rules and Prose Statistics section; under **The dictionary**, explain both **Manuscript settings › Language › Dictionary** (quick allowlist for foreign words/surnames) and **Codex › Languages** (conlangs, dialects, slang and idioms).
- `crates/longhand/manual/codex.md`: document the **Language** default type and its **Lexicon** field.
- `crates/longhand/manual/writing.md`, `structure.md`, `story.md`, `keyboard.md`, `settings.md`, `files.md`: remove references to Style Sheet, Checks, Rules/Prose Statistics, and `Scope::Editorial`; update menu paths from **Story › Editorial** to **Story › Agent**.
- `docs/design/ui/menus.md`, `docs/design/sections/codex.md`, `docs/design/editor/language-tools.md`: reflect **Story › Agent**, the `Language` type, and lexicon spell-check ingestion.
- Mark `docs/design/improvements/editorial-guidelines.md`, `editorial-checks.md` and `local-rules.md` with a top note stating they were superseded by [Manuscript settings](../manuscript-settings.md) and [Editorial cleanup and Language Codex category](README.md) (keep the files intact so historical cross-links in `docs/design/` continue to resolve).

---

## Verification checklist

Before marking the work complete, verify all of the following:

1. **Core & MCP tests (`cargo nextest run --profile agent -p longhand-core -p longhand-mcp`):**
   - Legacy `findings/*.toml` containing `[check]` still opens cleanly.
   - Single-book and multi-book `AGENTS.md` / `editorial/manuscripts/<id>.md` generation still passes with zero regressions.
   - `parse_lexicon` / `lexicon_to_json` handles shorthand strings, structured entries, duplicate terms, blank entries and invalid non-array inputs.
   - `Checker` accepts lexicon `term`, `forms`, capitalized sentence-start forms and `'s` possessives; suppresses false grammar lints on runs of invented words; does **not** suppress English grammar checks when an idiom contains normal English words (e.g. `"by the Ash"`).
   - Lexicon terms do **not** create `Mentions` / auto-links in prose, while the Language entity's own `name` and `aliases` still do.
   - Codex search (`Scope::Codex` / `Scope::Everything`) finds matches in lexicon `term`, `forms` and `meaning`.
   - MCP `upsert_entity` / `read_entity` validates and round-trips `lexicon`.
2. **App tests (`cargo nextest run --profile agent`):**
   - `menus::tests` verifies **Story › Agent**.
   - `wording` tests pass with zero banned words in any new UI label or command.
   - `assets::tests::type_icons_are_lucides_by_name` passes for `language.toml`.
   - Workspace test: creating a Language entry, editing its Lexicon via the sheet/modal, verifying red squiggles clear in an open scene, and verifying **Add “word” to language lexicon…** appends cleanly.
3. **Lints & visual check:**
   - `cargo xtask lint` passes with zero errors (every `.rs` file ≤ 500 lines, every doc link valid).
   - `cargo lint-rs` passes with zero warnings.
   - Headless screenshot via `cargo xtask shot` confirming the Language sheet & Lexicon dialog render cleanly without clipping or overflow.
