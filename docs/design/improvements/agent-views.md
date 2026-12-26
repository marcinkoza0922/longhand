# Agent proposals for fields and views (milestone 50)

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

“Does my protagonist stop making decisions halfway through the book?”
An agent can propose a way to track the question, read the scenes and
prepare a view. The writer can disagree with an assessment and still
keep the view.

## From a question to a preview

1. Discover existing fields and [datasets](datasets.md). Use
   `list_views` to find an existing [view](custom-views.md) to adapt.
   Read the applicable editorial guidance. Confirm the scope in the
   preview, especially for a series.
2. If needed, use `propose_field` to suggest a scene field such as
   *Agency* with the choices Active, Reactive, Absent and Unclear.
   Describe what each choice means. Reuse an existing compatible field
   where possible.
3. Use `propose_field_values` for a batch of assessments. Include the
   item ID, field key, proposed value, reason and supporting passages
   for each. Keep a missing answer distinct from *Unclear*. Separate
   a subjective reading from a directly recorded detail.
4. Use `preview_view` to validate a candidate definition and inspect
   the result. Let the preview include explicitly named pending proposals
   in memory. Show what relies on unaccepted data. Return a rendered
   preview, the effective scope, sample rows and warnings about missing
   values, labels or incompatible axes. Support headless use and a text
   summary for clients that cannot display images.
5. Revise the definition if needed and call `propose_view`. Save the
   definition and its dependencies for Project review. Group the proposals in
   one [agent task](../agents/milestone-5.md). Previewing alone writes
   nothing. A chart of existing data needs no field proposals.

## The writer decides

Extend [proposals](../agents/proposals.md) with targets for definitions,
individual field values and saved views. Keep new and changed targets
pending, including a proposed value for an empty cell. Through MCP an
agent may write these proposals but cannot write manuscript files,
reorder scenes, edit the writer's instructions or accept proposals.

- In **Project review**, show the author and task, old and proposed values,
  reasons, quoted passages and a chart preview. Allow selecting rows
  by book, field or scene. Accept, reject or leave individual rows
  pending. Explain dependencies before applying a selection. An accepted
  view can show gaps where the writer rejected assessments.
- Check the original schema, target value and supporting passage against
  the current project, including live edits, before accepting. Show
  conflicts for changed evidence, a deleted scene or a new value in a
  previously blank field. Recompute the preview against the current data.
  Never replace a whole scene from an agent's copy.
- Validate selected changes together, checkpoint and apply them through
  the same writer commands as a manual edit. Report any incomplete save
  and preserve unapplied proposals for retry. Keep the agent attribution
  and evidence for accepted assessments available in the inspector and
  History. Distinguish a later writer edit from the original assessment.
- Extend the generated project guidance and MCP tool descriptions with
  the new workflow. The saved view continues to work when the agent
  disconnects. Reordering recomputes positions without asking the agent
  to judge the prose again.

## Check

Preview an Agency chart on book two with a proposed field and three
values. Accept the definition, edit one scene while Project review is open,
reject another assessment and accept the third. Verify the conflict,
gaps, attribution and drill-down after reopening. Reject a second
batch entirely. Check the manuscript prose, ordering and earlier views
are unchanged. Repeat with a headless agent using only existing fields.

## MCP requests

`list_views` includes example definitions, limits and planning fields.
For `propose_field` pass a complete `field` and a `reason`. Send up to
200 rows in `propose_field_values.values`. Each row has a `target`,
`item`, `key`, typed `value`, `reason`, `reading` (subjective or recorded)
and `passages`. Each passage gives a scene ID and quote, with optional
paragraph and occurrence numbers. Supply pending definition IDs in
`pending`. The result lists proposal IDs in input order.

Both view tools take a TOML string in `definition`, an optional `book`
for relative scope and explicit proposal IDs in `pending`. A proposal
also needs a `reason`. The preview returns a JSON summary with up to ten
rows per source and five links per row. A graphic adds an MCP image
block with the PNG. Project review can omit conflicting values from its preview,
with a warning, while still showing the saved data.
