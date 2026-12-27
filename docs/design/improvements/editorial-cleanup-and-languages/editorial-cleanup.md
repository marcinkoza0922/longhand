# Part 1: Editorial cleanup

Remove **Style Sheet** (`editorial/style.md`), **Checks and Review Brief**
(`editorial/checks/*.md`) and **Rules and Prose Statistics**
(`editorial/rules.toml`), and simplify **Story › Editorial** into
**Story › Agent**.

## What MUST stay intact

Do **not** remove or break any of the following:

- **`editorial/manuscripts/<book-id>.md`:** Multi-book generated manuscript
  guidelines in `crates/longhand-core/src/generated.rs`
  (`MANUSCRIPT_GUIDELINES_DIR`, `sync_manuscript_guidelines`).
- **Manuscript settings › Agent instructions** and **Manuscript settings ›
  Manuscript (Style and voice)** (`[manuscript.style]`, `[manuscript.agent]`).
- **`Findings`**, **`Project Review`**, **`Reading Mode`**, and **`find_problems`**:
  including `Finding::evidence: Vec<String>` and `Finding::uncertain: bool`
  (both remain useful for general story and factual-accuracy findings).
- **Backwards compatibility for existing projects on disk:**
  - `Finding` already has `#[serde(flatten)] pub extra: toml::Table`. Removing
    `Finding::check` leaves existing `findings/*.toml` files with `[check]`
    tables readable without error.
  - Stray `editorial/style.md`, `editorial/checks/`, or `editorial/rules.toml`
    files in older projects are simply ignored (never deleted automatically).

---

## Phase 1: `longhand-core` and `longhand-mcp`

### 1.1 Delete modules and bundled skill

Remove these files and their `pub mod` declarations in
`crates/longhand-core/src/lib.rs`:

- `crates/longhand-core/src/editorial.rs`
- `crates/longhand-core/src/editorial/review.rs`
- `crates/longhand-core/src/editorial/tests.rs`
- `crates/longhand-core/src/rules.rs` and the entire `crates/longhand-core/src/rules/` directory
- `crates/longhand-core/src/defaults/longhand-editorial.md`

Move `read_optional(root: &Path, relative: &str) -> Result<Option<String>>` from
`editorial.rs` into `crates/longhand-core/src/fsutil.rs` (as `pub(crate) fn read_optional`)
so `generated.rs` and `generated/setup.rs` keep using it cleanly.

### 1.2 `Project`, `generated.rs` and `defaults/agents.md`

- `crates/longhand-core/src/project.rs`:
  - Remove `pub(crate) checks: BTreeMap<Slug, crate::editorial::Check>` from `Project` and its initialization in `Project::open` / `Project::create*`.
  - Move `Project::refresh_guidance(&mut self) -> Result<bool>` (and `rebuild_guidance`) from `editorial.rs` into `crates/longhand-core/src/generated.rs` (or `project.rs`), simplified to sync only `MANUSCRIPT_GUIDELINES_DIR` and `AGENTS.md` (no check index).
- `crates/longhand-core/src/project/refresh.rs`:
  - Remove `pub editorial_checks: bool` from `ExternalChanges` and remove `changes.editorial_checks = self.follow_checks();`.
- `crates/longhand-core/src/generated.rs`:
  - Remove `use crate::editorial;` and `editorial::checks` / `editorial::index`.
  - Simplify `update_agent_files`, `refresh_agents` and `refresh_agents_with_guidelines` so `AGENTS_SECTION` replaces `## Layout` with `{manuscript_guidelines}## Layout` (no check list).
  - Keep `MANUSCRIPT_GUIDELINES_DIR = "editorial/manuscripts"`, `sync_manuscript_guidelines`, `read_agents_md`, `regions`, `updated_agents_md`, `updated_claude_md`, `updated_mcp_json`.
- `crates/longhand-core/src/generated/setup.rs`:
  - Remove `("longhand-editorial", include_str!("../defaults/longhand-editorial.md"))` from `SKILLS` (keep `longhand-codex` and `longhand-continuity`).
  - Remove `editorial::checks` / `editorial::index` in `AgentSetup::preview`; use `AGENTS_SECTION` directly (or with manuscript guidelines if loaded).
  - Update `crates/longhand-core/src/generated/setup/tests.rs` accordingly.
- `crates/longhand-core/src/defaults/agents.md`:
  - Update the `## Editorial guidelines` section (or rename to `## Manuscript guidelines` guidance paragraph) so it no longer mentions `get_style_sheet`, `editorial/style.md`, `list_editorial_checks`, `read_editorial_check`, or `editorial_review(checks, scope)`. Keep the instruction to follow any **Manuscript guidelines** above (or `editorial/manuscripts/<book-id>.md` in a multi-book project) and that writer guidelines cannot grant new tools or override the rules.
- `crates/longhand-core/src/defaults/longhand-codex.md`:
  - Update wording if it references "editorial guidance" to "manuscript guidelines".

### 1.3 Findings (`finding.rs`, `project/findings.rs`, `agent/findings.rs`)

- `crates/longhand-core/src/finding.rs`:
  - Remove `pub check: Option<crate::editorial::Attribution>` from `Finding`.
  - Keep `pub evidence: Vec<String>` and `pub uncertain: bool`.
- `crates/longhand-core/src/project/findings.rs`:
  - Remove `create_review_finding` or replace its `review: crate::editorial::Evidence` parameter with `evidence: Vec<String>, uncertain: bool` (update `create_finding` / `create_review_finding` callers).
  - Remove check-ID comparison branch in duplicate/dismissal detection (`check_not_raised`); keep the standard `kind`-based overlapping-passage comparison.
- `crates/longhand-core/src/agent/findings.rs`:
  - Replace `pub review: crate::editorial::Evidence` on `FindingInput` with `pub evidence: Vec<String>` and `pub uncertain: bool`.
  - Remove `pub check: Option<Slug>` from `FindingUpdate` and update its error/help text (drop `check` from the "nothing to change" list).
  - Remove `crates/longhand-core/src/agent/tests/findings.rs` check-specific tests; keep general finding, evidence and uncertainty tests.

### 1.4 Search and datasets

- `crates/longhand-core/src/search/corpus.rs` and `crates/longhand-core/src/search.rs`:
  - Remove `Scope::Editorial` from `Scope` and `Scope::ALL` (4 variants remain: `Manuscript`, `Codex`, `Everything`, `Planning`).
  - Remove `DocRef::Guide(Guide)` and all branches reading `Guide::Style` in `corpus.rs`, `search.rs`, `project/replace.rs`, and `search/tests/project.rs`.
- `crates/longhand-core/src/dataset/` and `crates/longhand-core/src/views/references.rs`:
  - Remove `Source::LocalChecks` from `dataset::Source`, `dataset/catalogue.rs`, `dataset/rows.rs`, `dataset/tests.rs` and `views/references.rs`.
  - In `dataset/rows.rs` (`Source::Findings`), remove the `"check"` column (and from `dataset/catalogue.rs` for `Source::Findings` if listed).

### 1.5 MCP server (`crates/longhand-mcp`)

- `crates/longhand-mcp/src/tools/reading.rs`: remove `get_style_sheet` tool definition and handler.
- `crates/longhand-mcp/src/tools/findings.rs`: remove `list_editorial_checks` and `read_editorial_check` tool definitions and handlers; remove the `check` property from `list_findings`, `add_finding` and `update_finding` schemas (keep `evidence` and `uncertain`).
- `crates/longhand-mcp/src/findings.rs`: remove `check` filtering, `check` output line in `describe()`, and `check` input parsing in `add_finding` / `update_finding`.
- `crates/longhand-mcp/src/prompts.rs`: remove `EDITORIAL` (`editorial_review`) prompt definition and handler; keep `find_problems`.
- `crates/longhand-mcp/src/server.rs`: remove `get_style_sheet` / `list_editorial_checks` / `editorial_review` references from server instructions; keep manuscript guidelines guidance.
- `crates/longhand-mcp/src/tools/views.rs`: remove `get_style_sheet` mention from tool description.
- `crates/longhand-mcp/src/search/exact.rs`: remove `DocRef::Guide` match arm.
- `crates/longhand-mcp/src/tests/protocol.rs` and `crates/longhand-mcp/src/tests/findings.rs`: update tool list assertions and remove tests for deleted tools/prompt; keep tests for `find_problems`, `list_findings`, `add_finding` (with `evidence`/`uncertain`), `update_finding`.

---

## Phase 2: Desktop app (`crates/longhand`)

### 2.1 Delete Editorial UI modules and tests

Remove these files/directories and their `mod` declarations:

- `crates/longhand/src/workspace/editorial.rs` and `crates/longhand/src/workspace/editorial/`
- `crates/longhand/src/workspace/checks.rs` and `crates/longhand/src/workspace/checks/`
- `crates/longhand/src/workspace/rules.rs` and `crates/longhand/src/workspace/rules/`
- `crates/longhand/src/workspace/tests/editorial.rs` (retain one test verifying `OpenAgentInstructions` opens Manuscript settings at **Agent instructions** — move it into `workspace/tests/novel_settings.rs` or `workspace/agents/tests.rs`)
- `crates/longhand/src/workspace/tests/rules.rs`

### 2.2 Move `OpenAgentInstructions` and rename menu to **Story › Agent**

- `crates/longhand/src/workspace/agents.rs`:
  - Add `OpenAgentInstructions` to `actions!(workspace, [OpenAgent, ChooseAgent, OpenAgentInstructions]);`.
  - Handle `OpenAgentInstructions` in `Workspace` by calling `ws.open_novel_settings(Some("Agent instructions"), None, window, cx)`.
- `crates/longhand/src/workspace/status_bar/problems.rs`:
  - Update `super::super::editorial::OpenAgentInstructions` to `super::super::agents::OpenAgentInstructions`.
- `crates/longhand/src/menus/table.rs`:
  - Replace the `Editorial` submenu under **Story** with:
    ```rust
    Item::Submenu {
        label: "Agent",
        items: &[
            cmd("Open Agent", "workspace::OpenAgent"),
            cmd("Choose Agent…", "workspace::ChooseAgent"),
            SEP,
            cmd("Agent Instructions…", "workspace::OpenAgentInstructions"),
        ],
    },
    ```
  - Update `crates/longhand/src/menus/tests.rs` to assert `submenu(story, "Agent")` has `["Open Agent", "Choose Agent…", "-", "Agent Instructions…"]`.
- `crates/longhand/src/commands/tables.rs`:
  - Remove `workspace::OpenStyleSheet`, `workspace::OpenEditorialChecks`, `workspace::OpenRules` from command titles, aliases and keywords.
  - Rename `workspace::OpenAgentInstructions` title to `"Agent: instructions…"` (keeping `"editorial"`, `"standing instructions"`, `"AGENTS.md"` in its search keywords).

### 2.3 Remove `BinderRef::Editorial`, `Doc::Editorial`, and `local_rules`

Clean up every match arm and field across `crates/longhand/src/`:

- `binder/refs.rs`: delete `enum Editorial` and `BinderRef::Editorial(Editorial)` (and `"editorial"` parse arm). Keep `StoryView::Findings` (update its `path()` from `"Editorial › Findings"` to `"Story › Findings"` if appropriate, or keep consistent with binder group label — check `story_doc.rs` and tests).
- `workspace.rs`: remove `local_rules: rules::Live` field and `editorial_actions` hookup (register `OpenAgentInstructions` with agent actions).
- `workspace/doc.rs`, `workspace/open.rs`, `workspace/save.rs`, `workspace/kept.rs`, `workspace/pane.rs`, `workspace/pane/render.rs`, `workspace/panels.rs`, `workspace/palette.rs`, `workspace/pickers.rs`, `workspace/history.rs`, `workspace/external.rs`, `workspace/search.rs`, `workspace/replace.rs`, `workspace/story.rs`, `workspace/story_doc.rs`, `workspace/story_info.rs`, `workspace/structure.rs`, `workspace/findings.rs`, `workspace/annotations.rs`, `workspace/import.rs`, `workspace/reading_mode.rs`, `workspace/zoom.rs`, `workspace/datasets.rs`, `workspace/status_bar.rs`, `workspace/binder_panel.rs` and `workspace/binder_panel/{labels,landing,menu,renaming}.rs`:
  - Remove `Doc::Editorial(_)`, `BinderRef::Editorial(_)`, `Source::LocalChecks`, `DocRef::Guide(_)`, `schedule_rules`, `refresh_rules`, `rule_status`.
- `search_panel.rs` and `search_panel/render.rs`:
  - Remove `Scope::Editorial` and `DocRef::Guide(_)` handling.
- `story/findings_view/{model,render,toolbar,tests}.rs` and `inspector/story.rs`:
  - Remove `check` / `check_changed` fields, check filter dropdown and check badge; keep `evidence` and `uncertain` rendering.
- `workspace/tests/panes.rs` and `workspace/tests/story_doc.rs`:
  - Update tests that opened `BinderRef::Editorial(...)` to use another non-scene document (e.g. `Manual` or `Settings`) or remove editorial-only assertions.
- `wording.rs`:
  - Remove the special `"style"` + `"sheet"` exemption in `old_words()` and update `old_words_are_found`.
- `config/template.rs`:
  - Update comment `# Hide the Open agent button (keeps it in Story › Agent and the palette).`.
