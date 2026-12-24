# Manuscript settings, agent guidelines and tense checking

Writers think in terms of the manuscript they are drafting: its voice, tense,
world and review instructions. Today those choices have no structured home—
**Project settings** mixes book-level and repo-wide options (plus a redundant
startup override), and editing `AGENTS.md` lives in a separate raw marker
editor under **Story › Editorial**.

This plan refocuses **Project settings** into **Manuscript settings** with a
clear split between current-manuscript and project-wide settings, moves
**Startup view** strictly into app Settings, lets the author configure
stylistic guidelines, prebaked review rules and custom agent instructions in
one place (generating token-efficient `AGENTS.md` output automatically), and
adds a high-precision local tense checker to Harper.

## 1. Manuscript settings dialog and scope delineation

Rename **Project settings** to **Manuscript settings** everywhere—binder gear
tooltip, File menu (`Manuscript Settings…`), command palette, dialog header
(`Manuscript settings — <Title>`), `Scope::Novel` title, manual and
[shared vocabulary](../ui/README.md#one-word-per-thing). Keep `"project
settings"` and `"novel settings"` in search keywords, and keep the command ID
(`workspace::OpenNovelSettings`) and shortcut (`Ctrl+K ,`).

Keep **one modal dialog**, but divide its left navigation rail into two
labeled sections with a hairline divider:

| Rail section | Pages | Scope |
|---|---|---|
| **This manuscript** | **Manuscript** (Title, Author, Style & voice) · **Agent instructions** · **Language** · **Goals** · **Export** · **Templates** | Applies to the selected manuscript (the whole novel in a single-book project, or a chosen book / Project defaults in a series). |
| **All manuscripts** | **Schemas** · **Units & Travel** · **Timeline** · **Version control** · **Images** | Applies across the entire project and shared Codex. |

- **Clear scope cues.** Every page under **All manuscripts** displays a quiet
  caption (*"Applies to all manuscripts in this project"*). In a multi-book
  project, move the book selector from the footer into the top of the **This
  manuscript** section (defaulting to the active scene's manuscript, or
  *Project defaults* when none is active), and show an explicit *Inherited from
  project defaults* / **Reset** cue on overridden manuscript rows.
- **Move Startup view out of project files.** Remove `[startup]` (`startup.open`)
  from `longhand.toml` (`Manifest`, `novel_table.rs`, `Workspace::startup` and
  `ProjectConfigSource` override notices). **Startup view** lives exclusively
  in app **Settings** (`config.toml`).

## 2. Stylistic guidelines and manifest model

Add two optional tables to `longhand.toml` (`[manuscript.style]` and
`[manuscript.agent]`), with matching per-book override tables under
`[manuscript.books.<id>.style]` and `[manuscript.books.<id>.agent]`. Missing
fields in a book override inherit independently from the project defaults;
**Reset** removes the override key.

### `[manuscript.style]` (Manuscript › Style & voice)

| Key | Control / values | Purpose |
|---|---|---|
| `narration` | Choice: Unspecified, `first-person`, `second-person`, `third-limited`, `third-omniscient`, `third-objective`, `mixed` | Guides agents on POV discipline (e.g., head-hopping and POV knowledge leaks in `third-limited`, paired with each scene's `pov` field). |
| `tense` | Choice: Unspecified, `past`, `present`, `mixed` | Guides agents on narrative tense and drives the local tense checker. |
| `world_type` | Choice: Unspecified, `contemporary`, `historical`, `fantasy`, `scifi`, `other` | Grounds factual and anachronism reviews. |
| `setting` | Short text (e.g., *"1920s London"*, *"Pre-industrial secondary world"*) | Names the specific era, place or world premise. |
| `quotes` | Choice: `double` (default), `single` | Dialogue quotation convention; informs both agents and the tense checker's dialogue exclusion. |
| `thoughts` | Choice: `italics` (default), `plain` | Internal-thought convention; tells the tense checker whether to skip `*italics*`. |
| `tone` | Short text (e.g., *"Adult literary fiction; dry, restrained prose"*) | Optional genre, audience and register note. |

### `[manuscript.agent]` (Agent instructions page)

- `guidelines`: list of enabled prebaked guideline IDs, shown as switches on
  the **Agent instructions** page:
  - `anachronisms` — Check for historical anachronisms (objects, idioms,
    customs or terminology out of place for the era/setting) and flag them on
    review.
  - `factual-accuracy` — Check for scientific, political, religious and
    geographical errors and flag them on review, distinguishing verified
    conflicts from assumptions needing confirmation.
  - `earth-references` — Flag idioms, eponyms or allusions tied to real-world
    Earth history or geography (for secondary-world fantasy or sci-fi).
  - `pov-continuity` — Flag characters acting on facts they have not learned
    yet, cross-referencing the Codex and Knowledge Matrix.
  - `character-voice` — Flag dialogue or internal thought that drifts out of a
    character's established voice or register.
  - `repetition-filters` — Flag unintentional repeated phrasing, crutch words
    or distancing filter words.
- `instructions`: multi-line Markdown string (`Control::Markdown` or
  `Control::Multiline`, saved via `toml_edit` with blur/debounce commit) for
  the writer's own manuscript-specific instructions.

Narration-style and tense-consistency instructions are derived automatically
whenever `narration` or `tense` is set (no separate redundant toggle needed).

## 3. Single editing surface and token-efficient `AGENTS.md`

**Manuscript settings › Agent instructions** becomes the only GUI place where
the author edits agent instructions.

- **Retire duplicate raw editors.** Remove `Guide::Standing`
  (`editorial/instructions.md`), `Guide::Agents` raw 3-pane editing,
  `OpenStandingInstructions` and the standalone `AGENTS.md` editor tab. Keep
  **Story › Editorial › Agent Instructions…** as a direct shortcut that opens
  **Manuscript settings** at the **Agent instructions** page. Keep **Style
  Sheet** (`editorial/style.md`), **Checks and Review Brief**
  (`editorial/checks/*.md`) and **Rules and Prose Statistics**
  (`editorial/rules.toml`) unchanged in **Story › Editorial**.
- **Deterministic regeneration.** Longhand regenerates `AGENTS.md` whenever
  the project opens, whenever `[manuscript.style]`, `[manuscript.agent]` or
  book overrides change, and whenever enabled editorial checks change. Keep
  the `<!-- longhand:begin -->` / `<!-- longhand:end -->` markers so any
  external hand-written text outside them is preserved verbatim.
- **Token-efficient layout:**
  - **Single-manuscript project.** Render a compact `## Manuscript guidelines`
    section directly inside root `AGENTS.md`: one terse summary line of active
    style fields, concise bullets for auto-derived narration/tense rules and
    enabled prebaked guidelines, and a `### Manuscript-specific instructions`
    subsection containing the writer's custom text (omitted when blank). Agents
    read everything in zero extra tool calls.
  - **Multi-manuscript project (2+ books).** Avoid loading every book's full
    instructions into every session's root context. Write each manuscript's
    resolved guidelines and custom instructions to an auto-managed file
    `editorial/manuscripts/<book-id>.md` (pruning stale files on book rename
    or deletion). In root `AGENTS.md`, emit only a 1-line-per-book index
    naming its style summary and file path (plus shared defaults if set).
    MCP's `project_info` and `editorial_review` include only the guidelines
    for the requested manuscript scope.

## 4. Local tense consistency checking in Harper

Extend `longhand-core::language` with a high-precision, zero-external-model
tense checker driven by the active manuscript's effective `style.tense`,
`style.quotes` and `style.thoughts`, controlled by a **Check narrative tense**
switch in **Manuscript settings › Language** (`language.check_tense`, default
on when `tense` is `past` or `present`, inactive when unset or `mixed`).

### Exclusions in `tokens.rs`

Extend the `pulldown-cmark` walker in `crates/longhand-core/src/language/tokens.rs`
to collect excluded char ranges for tense checking without altering existing
Harper spelling and grammar checks:

- **Italics (`Tag::Emphasis`)**: excluded when `thoughts == italics` (default).
- **Non-narrative blocks**: blockquotes (`Tag::BlockQuote`), headings,
  footnotes, code blocks and Pandoc fenced divs (`::: ...`).
- **Quoted dialogue**: track straight and curly double quotes (`"..."`,
  `“...”`), including multi-paragraph speeches that open with a quote and
  leave it unclosed at paragraph end. When `quotes == single`, also track
  single-quoted dialogue while skipping apostrophes (`don't`, `boys'`,
  `'90s`). **Dialogue tags outside the quotes** (`"I'm ready," she says.`)
  remain included so tag tense slips are caught.

### Linter heuristics (`language/tense.rs`)

Run as a post-parse pass on Harper's existing `Document` (reusing the Brill
`UPOS` tagger, nominal-phrase chunker `is_np_member()`, and
`DictWordMetadata` `VerbFormFlags` already computed per paragraph) and store
its results in `Checker`'s per-paragraph cache:

- **Past-tense narration (`tense = "past"`):**
  1. Flag unambiguous finite present auxiliaries and copulas outside excluded
     spans (`is`, `am`, `are`, `has`, `have`, `does`, `do`, `isn't`, `aren't`,
     `hasn't`, `doesn't`, `'m`, `'re`, `'ve`), excluding `'s` possessives.
  2. Flag unambiguous 3rd-person singular present verbs
     (`is_verb_third_person_singular_present_form()`, tagged `UPOS::VERB`, not
     `is_np_member()`), catching narrative slips and dialogue tags while
     avoiding plural noun homographs (*the leaves fell*, *his hands shook*).
  3. Flag high-confidence `I` / `we` / `they` / `you` + `LEMMA` verb pairs
     outside excluded spans, skipping infinitives (`to <verb>`), modal or
     auxiliary complements (`could`/`would`/`might`/`should`/`did`/`didn't`),
     perception/causative bare infinitives (`watched`/`saw`/`heard`/`felt`/
     `made`/`let`/`helped` + object + verb), subjunctive triggers, and
     invariant past/present verbs (`put`, `set`, `cut`, `hit`, `let`, `read`,
     `cost`, `shut`, `hurt`, `cast`, `split`, `spread`, `burst`, `beat`,
     `fit`).
- **Present-tense narration (`tense = "present"`):**
  - Stay conservative so legitimate backstory (*"She enters the room where he
    died"*) does not flood the writer with false positives: flag unambiguous
    **past-tense dialogue tags** adjacent to closing quotes (`"Let's go," she
    said` / `asked` / `replied` / `whispered`), leaving broader narrative
    drift to AI editorial review.
- **Presentation and per-manuscript checker.** Emit `DiagnosticKind::Style`
  under rule name `TenseConsistency` so issues use softer style underlines,
  work with hover cards, per-occurrence **Ignore** (for gnomic truths like
  *"The river runs east"*) and **Project review**. In multi-book projects,
  resolve `Checker` per manuscript so books with different tenses or dialects
  each get the right rules.
- **Corpus benchmark.** Add a `--tense past|present` flag to
  `crates/longhand-core/examples/check.rs` and tune false-positive rates
  against the sample novel and Project Gutenberg novels.

## 5. Touchpoints across the repository

| Area | Files and impact |
|---|---|
| Manifest & book overrides | `crates/longhand-core/src/manifest.rs`, `crates/longhand-core/src/levels/settings.rs`, `crates/longhand-core/src/project/series.rs`, `crates/longhand-core/src/project/settings.rs`: add `StyleSettings`, `AgentSettings`, `LanguageSettings::check_tense`, per-book inheritance helpers; remove `StartupSettings` from `Manifest`. |
| Generated `AGENTS.md` & editorial | `crates/longhand-core/src/generated.rs`, `crates/longhand-core/src/defaults/agents.md`, `crates/longhand-core/src/editorial.rs`, `crates/longhand-core/src/editorial/review.rs`, `crates/longhand-core/src/search/corpus.rs`: render single-book inline or multi-book indexed guidelines (`editorial/manuscripts/<id>.md`); retire `Guide::Standing` and `Guide::Agents`. |
| MCP server | `crates/longhand-mcp/src/server.rs`, `crates/longhand-mcp/src/read/overview.rs`, `crates/longhand-mcp/src/tools/`: serve scoped manuscript guidelines from manifest/book settings in `project_info` and `editorial_review`. |
| Tense checker | `crates/longhand-core/src/language.rs`, `language/tokens.rs`, `language/tense.rs` (new), `language/rules.rs`, `crates/longhand-core/examples/check.rs`: exclusion spans, `TenseConsistency` linter, corpus benchmark flag. |
| Settings UI & workspace | `crates/longhand/src/settings/registry.rs`, `registry/novel_table.rs`, `settings/view.rs`, `settings/view/{render,controls}.rs`, `workspace/novel_settings.rs`, `workspace/novel_settings/source.rs`, `workspace/settings.rs`, `workspace/editorial.rs`, `workspace/status_bar/problems.rs`: split rail into **This manuscript** / **All manuscripts**, add Style & Agent instructions controls, rename to **Manuscript settings**, remove `startup.open` from manifest, resolve per-manuscript checker. |
| Menus, commands & wording | `crates/longhand/src/menus/table.rs`, `commands/tables.rs`, `binder/refs.rs`, `wording.rs`, `crates/longhand/manual/{settings,agents,annotations,files,configuration}.md`, `docs/design/ui/{novel-settings,settings,README}.md`, `docs/design/improvements/editorial-guidelines.md`. |

## 6. Implementation order and verification

1. **Manifest model & Startup cleanup.** Add `StyleSettings`, `AgentSettings`
   and `LanguageSettings::check_tense` with per-book inheritance; remove
   `StartupSettings` from `Manifest` and `Workspace::startup`.
2. **Token-efficient `AGENTS.md` & MCP guidelines.** Implement single-book
   inline rendering and multi-book `editorial/manuscripts/<id>.md` + compact
   root index; update MCP `project_info` and `editorial_review`; retire
   `Guide::Standing` and `Guide::Agents`.
3. **Manuscript settings UI.** Rename to **Manuscript settings**, split the
   navigation rail into **This manuscript** and **All manuscripts**, move the
   book selector into the manuscript section, add the Style & voice and Agent
   instructions controls, and point **Story › Editorial › Agent Instructions…**
   at the new page.
4. **Local tense checker & corpus tuning.** Implement exclusion spans in
   `tokens.rs` and `TenseConsistency` in `language/tense.rs`, wire
   per-manuscript `Checker` selection, and benchmark false positives via
   `examples/check.rs` against the sample novel and Gutenberg texts.
5. **Docs, manual & verification.** Update manual chapters, design docs,
   `wording.rs` and tests (single-book vs multi-book `AGENTS.md` generation,
   inheritance/reset, startup view in app settings only, tense checker unit
   tests for quotes/italics/blockquotes/tags/infinitives/invariant verbs).
   Finish with `cargo nextest run --profile agent`, `cargo xtask lint`,
   `cargo lint-rs` and headless screenshots via `cargo xtask shot`.
