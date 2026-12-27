# Editorial cleanup and Language Codex category

Clean up the redundant tools under **Story › Editorial** and add a first-class
**Language** Codex category with a structured **Lexicon** field that feeds
directly into Harper's spell checker.

This directory is an implementation-ready specification intended to be executed
phase by phase without ambiguity.

## Parts

- [Editorial cleanup](editorial-cleanup.md): removing **Style Sheet**,
  **Checks and Review Brief**, and **Rules and Prose Statistics** across
  `longhand-core`, `longhand-mcp` and `longhand`; collapsing **Story ›
  Editorial** into **Story › Agent**; preserving `editorial/manuscripts/`,
  **Findings**, **Project Review**, **Reading Mode** and `find_problems`.
- [Language Codex category](language-codex.md): adding the default `language`
  Codex type, `FieldKind::Lexicon` (`LexiconEntry`), Harper spell-checker
  integration, entity-sheet summary & modal editor, editor context-menu
  action, Codex search indexing, MCP support and manual updates.

## Settled product decisions

1. **Retire three redundant Editorial features.** Now that
   [Manuscript settings](../manuscript-settings.md) holds structured Style &
   voice settings, prebaked review guidelines and custom Agent instructions
   (compiled into `AGENTS.md` and `editorial/manuscripts/<book-id>.md`), three
   earlier features no longer pull their weight and are removed completely:
   - **Style Sheet** (`editorial/style.md`, `get_style_sheet`).
   - **Checks and Review Brief** (`editorial/checks/*.md`,
     `list_editorial_checks`, `read_editorial_check`, `editorial_review`,
     `Finding::check` attribution, `longhand-editorial` bundled skill).
   - **Rules and Prose Statistics** (`editorial/rules.toml`, local rule/regex
     engine, prose frequency/echo/sentence statistics, live-pause status bar
     button, `Source::LocalChecks` dataset).
2. **Preserve Findings and multi-book generated guidelines.** **Findings**
   (including `evidence` and `uncertain`), **Project Review**, **Reading Mode**
   and `find_problems` stay intact. `editorial/manuscripts/<book-id>.md`
   generation in `generated.rs` stays intact. Existing `findings/*.toml` files
   with legacy `[check]` tables still deserialize cleanly via `#[serde(flatten)] extra`.
3. **Collapse Story › Editorial into Story › Agent.** With Style Sheet, Checks
   and Rules removed, only `Agent Instructions…`, `Open Agent` and
   `Choose Agent…` remain. Rename the submenu to **Story › Agent**, move
   `OpenAgentInstructions` into `workspace/agents.rs`, and remove the
   `BinderRef::Editorial` / `Doc::Editorial` document layer.
4. **Separate spell-check allowlist from story-world languages.**
   - **Manuscript settings › Language › Dictionary** (`longhand.toml`) stays
     the fast, uncategorized allowlist for one-off spell-check exceptions
     (real-world foreign words, uncommon surnames, house spellings). Right-click
     → **Add to dictionary** continues writing there.
   - **Codex › Languages** (`codex/types/language.toml`, `codex/languages/*.md`)
     holds canonical languages, dialects, alien slang, regional cant and
     in-world idioms.
5. **Group words and idioms inside each Language's Lexicon table.** Rather than
   creating one `.md` file per word or a separate Idioms Codex type, each
   Language entry carries a structured `lexicon` (`FieldKind::Lexicon`) table
   storing words and multi-word turns of phrase (`term`, `forms`, `kind`,
   `meaning`). All unknown words from `term` and `forms` feed automatically
   into Harper without auto-linking in prose.

## Implementation order

Execute in four self-contained phases. Run `cargo nextest run --profile agent`,
`cargo xtask lint` and `cargo lint-rs` after every phase.

| Phase | Scope | Primary crates | Key verification |
|---|---|---|---|
| **1. Remove Editorial features in core & MCP** | Delete `editorial.rs` (moving `read_optional` to `fsutil.rs`) and `rules.rs`; strip `Guide`, `Check`, `Attribution`, `Source::LocalChecks`, `Scope::Editorial`, `DocRef::Guide`, `longhand-editorial` skill; clean up `Finding`, `generated.rs`, `defaults/agents.md`, `longhand-mcp` | `longhand-core`, `longhand-mcp` | `cargo nextest run --profile agent -p longhand-core -p longhand-mcp`, legacy finding TOML deserialization test, single- and multi-book `AGENTS.md` tests |
| **2. Remove Editorial UI & simplify menus** | Delete `workspace/editorial*`, `workspace/checks*`, `workspace/rules*`; remove `BinderRef::Editorial`, `Doc::Editorial`, `local_rules`, `rule_status`; rename **Story › Editorial** to **Story › Agent**; move `OpenAgentInstructions` to `workspace/agents.rs`; clean up `findings_view`, `search_panel`, `commands/tables.rs`, `wording.rs` | `longhand` | `cargo nextest run --profile agent`, menu/wording tests, `cargo lint-rs` |
| **3. Language Codex type & Harper integration** | Add `defaults/types/language.toml`, `entity/lexicon.rs`, `FieldKind::Lexicon`, presets, `agent/fields.rs`, `search/corpus.rs`, `story/field_facts.rs`, `dataset/catalogue.rs`, MCP `read_entity`/`upsert_entity`, `Checker` lexicon ingestion & grammar suppression, `project/refresh/codex.rs` change detection | `longhand-core`, `longhand-mcp` | Lexicon parsing/cleaning tests, Harper tests (unknown words, inflections, idioms with English words, grammar suppression, non-auto-linking), MCP round-trip tests |
| **4. Lexicon UI, editor action & docs** | Add `sheet/lexicon.rs` and `workspace/lexicon.rs` modal editor (following `AppearanceTable`), `field_dialog.rs`, optional editor context-menu **Add to language lexicon…**, update manual chapters & design docs | `longhand`, `docs/` | Sheet & workspace lexicon tests, `type_icons_are_lucides_by_name`, `cargo nextest run --profile agent`, `cargo xtask lint`, `cargo lint-rs`, headless `cargo xtask shot` check |

## Agent guardrails

Follow every rule in `AGENTS.md`:

- **File size and docs:** Keep every `.rs` file at or under **500 lines** (split
  along clean seams using `foo.rs` + `foo/`, never `foo/mod.rs`). Start every
  `.rs` file in `crates/` with a `//!` doc comment.
- **Rust lints:** No `unwrap()` or `panic!` outside tests; no `as` casts
  (use `From`/`TryFrom`/`LossyFrom`); no indexing/slicing (`v[i]`, `&s[a..b]`);
  no wildcard enum arms (`_ =>`); no `#[allow]` (use `#[expect(lint, reason = "...")]`);
  no `let _ =` on fallible results or GPUI tasks (`.detach()` tasks; `.ok();`
  with a comment when ignoring an error is intentional).
- **UI wording:** Follow the [visual and interaction style guide](../../ui/style-guide.md)
  and [shared vocabulary](../../ui/README.md#one-word-per-thing). Never use
  `entity`, `entities`, `sheet`, `sheets`, `record`, `records`, `confirmed`, or
  `diagnostic`/`diagnostics` in user-facing labels, menus, tooltips or palette
  titles (`crates/longhand/src/wording.rs` enforces this in tests).
- **Tests:** Always run `cargo nextest run --profile agent`, `cargo xtask lint`
  and `cargo lint-rs` (never `cargo test`).
