# Working on Longhand

Guidance for agents (and people) working on this repository. This is about
developing Longhand itself, not the `AGENTS.md` that Longhand generates inside
novel projects.

## Third-party repositories

Agents must get the user's explicit permission before posting a comment,
opening an issue or creating a pull request in any third-party repository.
Permission must cover the specific action and repository. Instructions to
commit, push, open a pull request or merge changes in Longhand do not
authorize activity in upstream repositories.

## Start here

- Start with the [behavioral specification](docs/spec/README.md). Its
  numbered requirements define intended behavior. Read the relevant
  sections and their tests. The user's latest explicit decisions take
  precedence. Update affected requirements and tests in the same change.
- The running app and code establish current behavior. When the spec is
  silent, preserve deliberate refinements, including visual changes made
  after trying a design. Check tests, recent commits and, for visual
  questions, the app or `cargo xtask shot`. Never revert a refinement just
  to match an older design or manual.
- When code and spec disagree, check the evidence for a later decision
  or a regression. Record unresolved cases as observations and surface
  decisions that need the user's judgment. Don't turn a possible bug
  into a requirement just because it exists.
- Link a non-obvious rule from the code or test that enforces it, for
  example `docs/spec/persistence.md#save-012`. Explain the reason locally.
  Keep IDs stable and references selective. Ordinary implementation
  details need no spec comment. The documentation lint checks the links.
- [Design](docs/design/README.md) records rationale, proposals, milestone
  history and the roadmap. Read the parts your change touches and keep
  active plans current. Preserve historical context.
- `docs/spikes/` holds technical investigations and their conclusions.
- `crates/longhand/manual/` is the user manual, shown in the app. When a
  change alters what the writer sees or does (a command, a key, a setting,
  a file format), update the manual in the same change.

## Writing for the app

For UI changes, follow the [visual and interaction style guide](docs/design/ui/style-guide.md).
Check the [UI audit](docs/design/ui/style-audit.md) before copying an existing pattern.

Use the [shared vocabulary](docs/design/ui/README.md#one-word-per-thing)
in the interface and manual. Read each message next to the controls the
writer will see.

- Lead with the action. In an empty view, give the next useful step.
  Use the exact control names and mention hidden steps such as **More**.
- Let headings and labels do their work. Skip descriptions that repeat
  them. Keep commands short and put synonyms in search keywords.
- Name the thing that changes. Prefer “the current draft” to “what it
  is now”. For destructive actions, say what will be lost, what can be
  undone and which items are affected. Name the action on the button.
- Mark required fields with an asterisk (`*`) on their label rather than
  explaining in prose which fields are required or optional. Don't show
  missing-field messages before the writer acts; show a validation error
  when they try to save or submit without filling them in.
- Make optional fields consistent. Use a placeholder such as “None”
  or explain the effect of leaving a field blank, especially when it
  inherits a default.
- Save technical details for settings, the manual and messages where
  they help the writer decide or fix a problem. For everyday tasks,
  describe the result in the writer's terms.

## Layout

| Path | Contents |
|---|---|
| `crates/longhand-core` | Project model and file formats. No GUI dependencies. |
| `crates/longhand-mcp` | `longhand mcp`: the MCP server for agents. No GUI dependencies. |
| `crates/longhand` | The desktop app (GPUI Kit). Its user manual is `crates/longhand/manual/`. |
| `crates/longhand-theme` | Theme format, Helix/kitty/Ghostty conversion, semantic palette. No GUI dependencies. |
| `crates/longhand-fuzz` | Fuzz targets, run by `cargo xtask fuzz` through `fuzz/` (`docs/fuzzing.md`). |
| `crates/xtask` | Development tools: `cargo xtask help` (e.g. `cargo xtask shot` screenshots the app, without a window). |
| `vendor/` | Vendored third-party crates, if any (see below). |

## Building and testing

```sh
cargo run -p longhand -- path/to/project
cargo nextest run --profile agent    # quiet unless something fails
cargo xtask lint                     # the size and structure rules below
cargo lint-rs                        # clippy, every crate and target; fails on any warning
cargo xtask fuzz [TARGET...]         # fuzz parsers, writers, text commands (docs/fuzzing.md)
```

Use `cargo nextest`, not `cargo test`. The `agent` profile in
`.config/nextest.toml` prints only failures, grouped at the end.

## Lints

`cargo nextest`, `cargo xtask lint` and `cargo lint-rs` must pass before a
change is done. Lint levels
are in `[workspace.lints]` in the root `Cargo.toml`, with a comment on why
each is there; thresholds and test exemptions are in `clippy.toml`.

- Outside tests, don't `unwrap()` or `panic!`: return an error, or use
  `.expect("why this can't fail")` for a real invariant.
- To suppress a lint, write `#[expect(lint, reason = "...")]` on the
  smallest item that needs it. `#[allow]` is itself a warning: an
  expectation that stops firing is reported, so stale ones get removed.
- Fix the code rather than suppress when you reasonably can, and never
  turn a workspace lint off to get a change through.
- Indexing and slicing (`v[i]`, `&s[a..b]`): use `get`, `first`,
  `split_first`, `split_once`, `strip_prefix`, slice patterns
  (`if let [a, b] = parts`) or iterators, and decide what a miss means.
  A `str` offset must sit on a char boundary, or slicing panics.
- No `as` casts: `From`/`into()` when lossless, `TryFrom` when failure
  should be handled, `longhand_core::num::LossyFrom` when a lossy
  conversion is meant (pixels, ratios, display counts).
- Match enums by naming their variants, not with `_`, so a new variant
  makes the compiler ask what it should do.
- Don't discard a result with `let _ =`: handle or report the error, or
  `.detach()` a GPUI task (dropping one cancels it). When ignoring an
  error is right, say why in a comment and write `.ok();`.

## Size and structure

- Keep every `.rs` file at or under 500 lines. Split along clean seams:
  submodules, one concern per file.
  Do not remove comments from a `.rs` file to meet the 500-line limit.
- Exception: a file holding one large function with no clean seam to split
  on, or a file that is only large constant tables, may stay over the limit.
- Every `.rs` file in `crates/` starts with a `//!` doc saying what it holds.
- Docs (`docs/`, `skills/`, `AGENTS.md`) aim for under 2,000 words and must
  stay at or under 3,000. Above that, split along clean seams: the doc
  becomes a directory `<name>/` whose `README.md` is the overview and index
  of its parts. A doc that is one large table may stay over the limit.
- Every directory under `docs/` has a `README.md` linking each file and
  subdirectory with a one-line summary. Update it in the same change that
  adds, splits, moves or renames a doc.
- Links, and `docs/….md#anchor` mentions in docs, code comments and config,
  must resolve. Mention a doc a plan will create as `` `docs/x.md` (new)``.
- `cargo xtask lint` checks all of this and prints `path:line:` problems.
  Exceptions the rules allow go in `crates/xtask/lint-allow.toml`, each
  with a reason. A test runs the lint, so `cargo nextest` fails too.

## Tooling for testing and debugging: build it

Don't hesitate to build whatever tooling or functionality you need to test
or debug something: test helpers, fixtures, a debug view or command in the
app, a headless driver, a command-line tool that inspects a project. If you
can't see or check something, make a way to, rather than guessing or
settling for less coverage.

Write such tooling **in Rust**, like the rest of the project: a test
helper, an example (`crates/*/examples/`), a binary in the workspace, or a
feature of the app itself. Avoid shell, Python or other scripts beyond a
line or two of glue.

## Third-party dependencies: vendor without hesitation

If a dependency gets in the way — a missing feature, a bug, or a performance
problem — **don't hesitate to vendor it** and fix it in place, rather than
building workarounds around it or settling for a worse design. This applies to
GPUI Kit and GPUI as much as to small crates.

How:

1. Copy the crate at the exact version in use into `vendor/<crate>/`, as an
   unmodified first commit, so later diffs show only our changes.
2. Point the workspace at it with `[patch.crates-io]` in the root
   `Cargo.toml`, so every crate that depends on it gets the fix.
3. Keep changes small and focused. Mark them with a `// longhand:` comment that
   says what changed and why.
4. Add `vendor/<crate>/LONGHAND.md` recording the upstream version, the reason
   for vendoring, and a list of our changes. Keep the crate's own license file.
5. If the fix would help upstream, describe it to the user and ask for explicit
   permission before posting there. Link any approved upstream issue or pull
   request from `LONGHAND.md`. When upstream releases the fix, drop the vendored
   copy.
