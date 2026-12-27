# Suggesting while typing

[Specification](README.md) · [Decision rules](suggestions.md)

Implement this after explicit **Suggest change…** works. A reviewer should
be able to select “ran quickly”, type “sprinted” and keep reading. One
suggestion appears. Every ordinary view of the draft, including export,
still reads “ran quickly” until the writer accepts.

## Toggle and scope

- Offer an **Editing** / **Suggesting** switch in the editorial toolbar and the
  checked **Story › Suggesting** command. Default to Editing on every new
  editor session. Keep the choice local to the active editor. Neither
  persist it as a project setting nor share it between panes. Show
  **Suggesting** even if the editorial toolbar is hidden, with a way to
  switch back. Disable the toggle with an explanation on unsupported surfaces.
- In Suggesting, hide the formatting toolbar and the TODO and Provisional
  controls. Show **Suggest change…**, **Report issue…** and **Add to issue…**
  directly in the editorial toolbar. Restore the writer’s toolbar choices
  on return to Editing.
- Support editable scene prose, the active inline scene of Continuous draft
  and the Notes body of an entry. Structured fields and other text controls
  use explicit **Suggest change…**. Reading mode has no feedback commands. Never intercept title, search, inspector or dialog
  input. End Suggesting on document close or replacement.
- Turning it off leaves all saved suggestions pending. Stage changes, opening
  Issues, marking a scene reviewed and pressing Save cannot accept anything.

## Typing contract

| Intent in the prose editor | Result |
|---|---|
| Type or paste over selection | Replace the selected source range in a suggestion. Use the same supported plain or formatted text conversion as the editor. |
| Type at a caret | Start a zero-width insertion with both surrounding contexts. |
| Backspace, Delete or Cut | Suggest deletion of the selection, or the editor’s normal deletion unit. Cut also copies the deleted text. |
| Continue typing, composing, deleting or moving within the pending edit | Update that same draft suggestion. Returning to the original text cancels a no-op draft. |
| Move to a disjoint range, change focus out of the draft, Save or switch modes | Finish composition, persist the suggestion and restore the source selection at the appropriate boundary. Start a new edit only on new input. |
| Escape inside the active draft | Cancel composition first, then discard only the current unsaved draft. Keep earlier saved feedback. |
| Click another reviewer’s mark | Open its detail. A new alternative requires a deliberate new suggestion. |

Use normal editing latency and cursor feedback. Show the pending insertion or
replacement inline at its location with a distinct original and proposed
value. An empty replacement remains visibly marked. Show a caret-sized
insertion target when there are no original characters. Display the reason
as optional through **More**. No modal prompt per keystroke, no suggestion
per character and no manual pass setup.

## Implementation constraints

1. Give `SceneEditor` a retained transient draft with a source identity,
   base revision, expected anchor, replacement buffer, selection, input
   history and save state. Reuse the same suggestion constructor and
   placement checks as the explicit command. Activate a separate input
   buffer for the pending range. Keep the source selectable for navigation.
   Preview through editor decorations and an anchored editable input.
   Keep the original source authoritative for offsets and all other tools.
2. Route edit intent **before** a source mutation. The current
   `InputEditsEvent` subscription in `editor.rs` and `editor/derived.rs`
   observes changes after input. Reverting text there risks autosaving
   reviewer prose or losing the author’s undo stack. Inspect
   `editor/visibility.rs`, `editor/clipboard.rs`, `editor/modal/`,
   `editor/prose_keys/` and the vendored `gpui-base/src/input/base/state.rs`
   under `vendor/`. Cover platform text replacement and IME composition,
   action-driven deletes, paste, menu commands and modal keymaps. Verify
   the available hooks. If a hook is missing, add a narrow documented
   pre-edit mechanism to the vendored input code per repository guidance.
3. Keep the base immutable during preview. Never send pending text through
   scene or entry autosave, spelling checks, word counts, links, History
   content, exports or MCP reads of the source. Resolve editor selection,
   clipboard and visible anchor placement against the displayed region.
   Keep review history independent of draft undo history. Undo and redo
   inside the draft affect that draft. Provide **Discard suggestion** for
   the reviewer’s own saved suggestion through its normal rejection path.
4. Save a draft through the feedback path at the normal autosave interval,
   reusing its ID while editing continues. Save boundaries above flush the
   latest change immediately. A saved draft is an open suggestion. Escape
   after autosave restores its last saved content. Returning to the original
   after autosave withdraws that open suggestion. A saved decision by
   another actor or a base change ends automatic updates. Preserve the
   input and offer **Copy text** or **Review again**. A failed save must
   block silent loss on navigation or window close.
5. Preserve source undo and redo across toggle changes. Block formatting,
   media insertion, drag edits, autocorrect writes, replacement commands
   and unsupported mutations that would bypass Suggesting in that editor.
   Explain **Switch to Editing**. Explicit decisions such as Accept or
   applying a selected diagnostic fix flush the draft and use their own
   verified write path once. Never turn an acceptance into another suggestion.

## Required tests

Simulate typing with selection, insertion at both ends of a document,
empty source, grapheme deletion, undo, paste, IME composition, lost focus,
a save timer, two panes, a saved suggestion edited again, failed save,
a stale target and closing a document. Assert the source stays byte-for-byte
unchanged before acceptance, including across a timer and reopen. Check a
single root ID per contiguous edit. Verify Edit resumes immediately, a
rejected insertion leaves no text, and accepting then undoing restores both
the original and the pending suggestion. Test actual editor input events,
including the Helix and Vim insert paths.
