# Editorial checks (milestone 46)

> **Superseded.** Checks and Review Brief were removed in favor of
> [Manuscript settings](manuscript-settings.md) and
> [Editorial cleanup and Language Codex category](editorial-cleanup-and-languages/README.md).
> Kept here for historical links.

Let the writer ask for a specific reading of a draft. “Look for
expressions that give this fantasy world a connection to Earth” is
different from a general request to find plot holes. A human editor
can use the same brief as the writer's agent.

## Write a check

Under [Editorial](editorial-guidelines.md) › **Checks**, create, name,
edit, duplicate, enable or disable a check. Keep a stable ID on rename.
Show the instructions, examples and exceptions together. A check is a
Markdown file with a small YAML header. For example, in
`editorial/checks/earth-references.md` write

```markdown
---
id: earth-references
name: Unintended references to Earth
enabled: true
---
Flag real places and expressions that depend on Earth's geography or
history. Include comparisons such as “a Trojan horse”. Ignore dialogue
in the traveller's journal and place names established in the Codex.
Quote the words and explain the connection. Say when it is uncertain.
```

Support copying a check into another project. If the ID exists, show
both versions and offer to import the new one under a fresh ID.
Other checks might ask about scientific accuracy, anachronisms, repeated
gestures, character voice or an unearned revelation. Supply a few
editable examples. Only enabled checks appear in the generated index.
Disabling or removing one leaves its findings and their attribution
readable. Avoid reusing an ID for an unrelated check.

## Request a review

Select one or more checks and a scope. Offer the current scene, selected
scenes, a section, a manuscript or the whole project. Show the resolved
book and scene count. Allow copying the brief for an editor or adding
a finding by hand with the selected check. Keep running an agent under
the writer's control.

Capture the source scene and selected passage before replacing the
editor. Mark **Current** on that scene in the scope tree once. Show the
quote and verify it against the scene again when recording a finding,
including changes in the other pane or on disk. With no source scene
start with no selection. The whole project requires an explicit choice.

Add MCP reads `list_editorial_checks` and `read_editorial_check` and the
prompt `editorial_review(checks, scope)`. Reuse the section and scene
resolution of [find_problems](../ui/views/findings.md#the-agent). Reject
unknown, disabled or empty selections and ambiguous targets. Never widen
a failed selection to the whole project. The existing prompt keeps its
general story criteria. The new prompt asks only the selected questions.

1. Read the standing instructions, style sheet, selected checks and
   existing findings, including dismissal reasons.
2. Read the scoped scenes in manuscript order. Consult the Codex,
   timeline and surrounding passages for context. Identify the passages
   that support each concern. A fictional premise can be intentional.
3. For factual claims, distinguish a demonstrated conflict from an
   assumption that needs checking. Cite sources actually consulted.
   When evidence is unavailable, state what remains uncertain.
4. Use one agent task for the findings. Report what was read, skipped
   or left uncertain and group the results by check. Never rewrite the
   prose or propose fixes during this review.

## Review the evidence

Extend [Findings](../ui/views/findings.md) with an optional check ID,
the check name and a hash of its contents at review time, evidence
references and an indication of uncertainty. Keep the existing kind,
summary, author and anchored passages. A style concern can use `other`.
Expose the fields in `add_finding`, `list_findings` and `update_finding`.
Filter by check and show its instructions alongside the evidence. Flag a
changed check separately from a changed passage.

For a checked finding, compare overlapping passages within the same
check ID. Keep the existing kind-based comparison for findings without
a check. An open match points to the existing item. An unchanged
dismissal returns the writer's reason. A second check can still raise
a different concern on the same sentence. Only the writer dismisses,
resolves or reopens. Keep the existing agent ownership checks.

## Check

Run a place-name check and a voice check on the same line. Dismiss one,
repeat both, then edit the line and repeat. Check the other finding stays
intact. Try an unsupported scientific claim, a documented fictional
exception, a renamed check and a partial review of book two. Verify the
report identifies omissions and the original story prompt still works.
