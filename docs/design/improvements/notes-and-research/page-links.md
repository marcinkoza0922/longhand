# Phase 2 · Page links

A writer consulting a source beside the draft can follow its link without
leaving a permanent control in the editor. In Notes and Research page
bodies, underline web links. Ctrl+click (Cmd+click on Mac) opens the
destination in the system browser. Ordinary clicks, selection and typing
stay unchanged. Give web links priority over overlapping Codex names.

Right-click or press Shift+F10 at the link for **Open in browser**,
**Copy link address** and **Edit link address**. Edit selects the original
address for ordinary typing and undo. For reference links this changes
every use of the definition. Copy preserves spelling. No fetching,
bookmarks, metadata, migration or change to saving and recovery.

Rebuild byte ranges on text changes. Parse Markdown once per scan, share
definition ranges and respect parser expansion limits. Skip code and
images. Unresolved labels must never offer a different destination.
Accept explicit HTTP(S) addresses with a host, checking both byte limits
in the [roadmap](README.md#2-web-references) before dispatch. Invalid
addresses remain editable text. Reject credentials, empty ports, malformed
percent escapes and bidirectional overrides or isolates before the browser
parser normalizes the address. Browser handling belongs to the OS.

Check plain and formatted bodies, reference exhaustion, trailing
punctuation, Unicode and length limits, menu scope and selection.
Document the gestures in the Notes manual.
