# Terminology

These names connect the [interface vocabulary](../design/ui/README.md#one-word-per-thing)
to persisted data, Rust types and MCP arguments. The links lead to the
requirements governing each distinction.

## Manuscript

| Term | Meaning |
|---|---|
| Project | The folder containing `longhand.toml`. Its [UUID](project.md#project-001) identifies the project independently of its title. |
| Manuscript or book | One work in a project. A single work is implicit until [manuscript roles](project.md#project-017) designate explicit boundaries. **New manuscript** creates a folder with this role. |
| Section | An item in the ordered [structure](project.md#project-010). Its section ID identifies the binder item independently of the document ID. |
| Folder | A section that can contain other items. Its own title and synopsis can be edited. |
| Document or file | A manuscript prose file (`DocumentFile` in Rust). Its [document ID](project.md#project-007) is the filename stem. An [unplaced document](project.md#project-004) has a file and no binder position. |
| Hint | A suggested role for [collation](interchange.md#io-009), such as Chapter or Scene. A Book hint alone creates no separate manuscript. |
| Scene | A collation hint or a unit of the assembled book. [Continue](interchange.md#io-010) lets several documents form one scene. The project format and MCP also use `scene` for a source document, as in `manuscript/scenes/` and a scene ID. |
| Active draft | The [included, placed documents](project.md#project-013). Exclusion and placement are independent. An excluded document remains editable. |
| Draft | The [editable view](editor.md#edit-002) of one document or consecutive documents. **Reading mode** presents the assembled book. Draft also names a document status and a manuscript stage in their respective controls. |
| Scope | The items an operation considers. A folder, a book, a search area, a set of issues and a dataset query can have different scopes. |
| POV | Point-of-view character, referenced by entry ID. The reader has a separate [knowledge history](story.md#story-009). |

## People, records and evidence

| Term | Meaning |
|---|---|
| Writer | The person using Longhand. An author or byline in manuscript metadata supplies publication information. |
| Agent | An external client. Longhand controls its own [MCP operations](agents.md#agent-014). A client name attributes changes by convention. |
| Codex entry | A typed story-bible item, often called an entity in code. Its sheet includes fields and entry Notes. The Notes binder tab holds separate pages. |
| Provenance | The record's [edit and review state](agents.md#agent-015), stored as `human`, `agent` or `confirmed`. A source hash measures freshness separately. |
| Anchor | A [passage location](editor.md#edit-014) using quote, context and position within a text slot. A suggestion retains the expected original separately. |
| Issue | A reported problem with one or more locations. Older code uses “finding”. The **Issues** page also gathers comments, suggestions and automatic checks. |
| Suggestion | A proposed change, sometimes called a proposal in code. It can target text, record values, a schema or a view. [Deciding it](review.md#review-013) leaves any linked issue independently decidable. |
| Review | The current item's feedback inspector. Marking a document reviewed records a separate [progress decision](review.md#review-030). |
| Reference | In Research, a file represented by a stable item ID once registered. Attachments and [related items](research.md#research-013) identify different relationships to that item. An edition distinguishes particular contents of a reference. |

## Copies of the work

| Term | Meaning |
|---|---|
| Pending edit | A change still held by an editor or form. It may already appear in the interface. |
| Saved | The local operation has written the affected project data. Other panes and files have their own [save states](persistence.md#save-001). |
| Checkpoint | A local Git commit of eligible changes. A [snapshot](history.md#history-014) gives a revision a name and records omissions. |
| Export | A manuscript rendition with selected content and format. A [recorded submission](interchange.md#io-022) keeps a baseline for later comparison. |
| Archive | A [portable project package](interchange.md#io-026) with optional history and optional linked sources. Its file selection differs from a Git commit. |
| Push | Sending committed revisions to a remote. It covers the files in those revisions. |
