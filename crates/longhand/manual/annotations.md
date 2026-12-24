# Annotations, spelling and grammar
<!-- keywords: track changes, proofreading -->

Annotations are notes attached to passages of a scene: **comments** in the
margin, **suggestions** of a replacement, and **link overrides** that correct
the automatic links to the Codex. You write them, agents write them,
and the spelling and grammar checker can write suggestions too. None of them
changes your prose until you say so.

Annotations belong to scenes. Codex entries get spelling and grammar checks
but no annotations.

## Comments and suggestions
<!-- keywords: notes, margin notes, track changes, tracked changes, edits -->

### Adding a comment
<!-- keywords: note, annotate, remark, margin note -->

Highlight a passage in the active scene, then choose **Format › Comment…**
({scene_editor::AddComment}) or **Add comment…** in the inspector.
Type the comment and press
Ctrl+Enter, or click **Comment**. In this box Enter starts a new line, so a
comment can run to several paragraphs; Escape cancels.

The commented text gets a faint background, and an icon appears in the
gutter to the left of the line.

### Suggesting a replacement
<!-- keywords: track changes, tracked change, propose edit, redline -->

Highlight the text in the active scene and choose **Format › Suggestion…**
({scene_editor::AddSuggestion}). The box starts with the text as it is;
change it to what you'd write instead, and press Ctrl+Enter. The text is
underlined until the suggestion is applied or rejected.

Both commands need highlighted scene text. One character is enough.
In Helix or Vim, press `v` to select the character under the cursor.
The dialog quotes the passage as it appears in your current view. The
replacement field includes any Markdown formatting in the selection.

### Reading, replying and resolving
<!-- keywords: done, close comment, mark resolved -->

Rest the mouse on annotated text to see its card:

- A **comment** shows the thread, who wrote each note and when, with
  **Reply**, **Resolve** and **Delete**.
- A **suggestion** shows the original struck through beside the
  replacement, with **Apply** and **Reject**.

The same actions are commands, which act on the annotation whose card is
showing, or else the one under the cursor:

| Command | Keys |
|---|---|
| **Reply to comment…** | {scene_editor::ReplyToComment} |
| **Resolve comment** (resolves the whole thread) | {scene_editor::ResolveComment} |
| **Apply suggestion** | {scene_editor::ApplySuggestion} |
| **Reject suggestion** | {scene_editor::RejectSuggestion} |
| **Delete comment or suggestion** | {scene_editor::DeleteAnnotation} |
| **Next comment or suggestion** | {scene_editor::NextAnnotation} |
| **Previous comment or suggestion** | {scene_editor::PreviousAnnotation} |

Applying a suggestion replaces the text. If the text has changed since the
suggestion was made, Longhand shows what it was made for and what is there
now, and asks before replacing it. If a [returned draft](export.md#comparing-a-returned-draft)
suggestion no longer matches its passage or insertion point, it stays
pending. Check the text and make any changes yourself.

Applying, rejecting and resolving can be undone like typing: undo puts the
text and the annotation back as they were, and redo does it again. Adding
and deleting annotations aren't undo steps.

Deleting asks first when a comment has replies, or when someone else wrote
it (a reader, an agent or the checker). Your own notes go at once.

Resolving a comment, or applying or rejecting a suggestion, doesn't delete
it: it is kept in the file and listed under **Closed** in the inspector.

### Finding annotations
<!-- keywords: jump to comment, next comment, list comments, scrollbar, ticks, pips, marks -->

- **The gutter**: each line with annotations has an icon; several on one
  line share an icon with a count, and its tooltip lists them. Click an
  icon to put the cursor there.
- **The overview ruler** is the thin line on the scrollbar. Its ticks
  show where marks fall in the whole scene. Comments, suggestions, findings
  and revision marks sit on the left, spelling and grammar issues on the right.
  Point at a tick to preview the passage. Longhand highlights the passage
  and its gutter icon if they're in view. Point at a gutter icon to find
  its tick. When several marks share a tick, the preview counts them by
  kind and gives open comments priority. Click to jump to the passage shown.
- **Scene review** in the inspector lists the scene's comments and suggestions under
  **Comments & suggestions**, in text order. Click a row to show it in the
  editor. Below it, **Closed** holds the resolved, applied and rejected
  ones.
- **Go to annotation…** ({picker::Annotations}) lists them all in a
  picker; pick one to go to it.
- Comments and suggestions from readers, agents or the checker, across all
  scenes, also appear in [Project review](agents.md#project-review).

### Orphaned annotations
<!-- keywords: lost comment, deleted text, detached -->

If the text an annotation was attached to is deleted, the annotation isn't
lost: it is **orphaned**. The inspector lists orphans under **Orphaned**,
with the text they were on. To attach one again, select the right text in
the editor and click **Place at selection**; or delete it.

## TODO and provisional text
<!-- keywords: todo, provisional, placeholder, tentative, unfinished, draft mark -->

Unlike comments, **TODO** and **provisional** marks label actual text in
your scene that stays in the collated manuscript and exported files. They
are highlighted clearly in the editor—even when **Hide all marks** is on—so
you can spot unfinished passages while writing or reviewing:

- **TODO** text is enclosed in a rounded warning-colored box.
- **Provisional** text is enclosed in a rounded cyan box.

Text color adjusts automatically if needed to stay readable against the
box fill in your theme. Neither mark underlines text, so spelling and
grammar underlines appear normally inside them.

Text cannot be marked as both **TODO** and **provisional** at the same
time. Marking a passage with the opposite kind replaces any overlapping
draft mark.

To mark existing text, select it in the scene and choose **Mark as TODO…**
or **Mark as provisional…** from the context menu or command palette (with
an optional note). To insert new marked text at the cursor, choose
**Add TODO text…** or **Add provisional text…**.

To unmark text while keeping the prose, right-click it and choose
**Clear TODO mark** or **Clear provisional mark**, hover the passage and
click **Clear mark**, click **Clear mark** on its row in
**Comments & suggestions** in the inspector, or run **Clear mark**
({scene_editor::ClearDraftMark}) from the command palette. Hover a marked
passage to switch between **TODO** and **Provisional**.

When you collate or export a draft containing TODO or provisional text,
Longhand shows a warning listing how many passages are included.

## Link overrides
<!-- keywords: unlink, wrong link, not a name, ignore name, disambiguate -->

Longhand links the names of Codex entries in your prose automatically (see
[Links in the manuscript](codex.md#links-in-the-manuscript)). When it gets
one wrong, override it at that place:

- **Link selection to entry…** ({scene_editor::LinkSelectionToEntity}) links
  the selection, or the name under the cursor, to an entry you pick. Use it
  for a nickname that should link only here (for one that should link
  everywhere, choose **Another name for…** in the context menu), or to settle an ambiguous name ("Hale"
  here means the admiral). For an ambiguous name, the entries that use it
  are listed first.
- **Don't link here** ({scene_editor::DontLinkHere}) stops the selection,
  or the name under the cursor, from linking at that place only.
- **Remove link override** ({scene_editor::RemoveLinkOverride}) takes an
  override away, so the automatic links apply again. The card of a linked
  name has a **Remove link** button too.

A link to an entry that has since been deleted is shown as broken. Changing
an entry's ID updates the links to it.

## Where annotations are kept
<!-- keywords: file format, storage, sidecar -->

Each scene's annotations are in `annotations/<scene-id>.jsonl`, one per
line, beside the scene rather than in it, so your prose files stay clean.
They are saved and committed with the scene.

An annotation remembers the text it is on and a little of what comes
before and after. When you edit in Longhand, annotations move with the
text exactly. When a scene is changed outside Longhand (in another editor,
or by checking out an older version), Longhand finds each annotation's
text again: where it was, then where the surrounding text matches best,
then a close match. Anything it can't place with confidence is orphaned
rather than put in the wrong place.

Revision marks are annotations too; see
[Revision passes](revision.md#revision-passes).

## Spelling and grammar
<!-- keywords: spell check, spellcheck, proofreading, typos, red underline, grammar check -->

Longhand checks spelling and grammar as you write, in scenes and Codex
entries, with the Harper checker built in. Nothing is sent anywhere. The
check runs a moment after you stop typing.

Problems are underlined: spelling in the error color, grammar and
punctuation in the warning color, style in a third color. The card names
the kind, so color is never the only sign.

### Fixing a problem
<!-- keywords: correct spelling, quick fix, fix typo, context menu, right click -->

Rest the mouse on an underline to see what's wrong and up to four fixes;
click one to apply it. A misspelling also has **Add to dictionary**; a
grammar, punctuation or style issue has **Ignore**, which silences that
exact phrasing for that rule in the project. Right-click an issue for the
same choices.

From the keyboard:

| Command | Keys |
|---|---|
| **Next spelling or grammar issue** | {scene_editor::NextDiagnostic} |
| **Previous spelling or grammar issue** | {scene_editor::PreviousDiagnostic} |
| **Fix spelling or grammar issue…** | {scene_editor::FixDiagnostic} |
| **Add word to dictionary** | {scene_editor::AddWordToDictionary} |
| **Ignore grammar or style issue** | {scene_editor::IgnoreDiagnostic} |

**Fix spelling or grammar issue…** works on the problem at the cursor: it
lists every fix (and **Add to dictionary** for a misspelling), or applies
the only one there is. **Add word to dictionary** takes the misspelled word
at the cursor, or the word under it.

The status bar counts the problems in the open scene or entry ("3 issues");
click it to go to the next one. **List spelling and grammar issues**
({workspace::ShowDiagnostics}) opens the Spelling and grammar tab of the
bottom panel, which lists them; choose one to put the cursor there.

### Reviewing them as suggestions
<!-- keywords: fix all, batch fix -->

To go through the problems at your own pace, run **Turn spelling and
grammar issues into suggestions** in a scene. Each problem that has a fix
becomes a suggestion by Harper, with its first fix as the replacement,
unless an open suggestion already proposes the same change. Then apply or
reject them like any suggestion. They appear in Project review too.

### The dictionary
<!-- keywords: custom dictionary, ignore word, learn spelling, british spelling, american spelling -->

Names and aliases of your entries are never flagged: the Codex is part of
the dictionary. Words you add with **Add to dictionary** go into the
project's `longhand.toml`:

```toml
[language]
dialect = "british"
dictionary = ["Calder", "harbourmaster"]
disabled_rules = ["SentenceCapitalization"]
enabled_rules = ["OxfordComma"]
```

- `dialect`: the English to check against: `american` (the default),
  `british`, `canadian`, `australian` or `indian`.
- `dictionary`: words accepted as spelled right. You can edit the list by
  hand.
- `disabled_rules`: Harper rules to turn off, by name.
- `enabled_rules`: rules to turn on, including the ones below that are off
  by default. If a rule is in both lists, it is off.
- `ignored`: specific issues to silence, each with a `rule` and the exact
  flagged `text`. **Ignore** adds an entry here.

A rule name Harper doesn't know is ignored.

### Rules that are off by default
<!-- keywords: style rules, enable rules, lint, stricter checking -->

Some of Harper's rules misfire on fiction, so Longhand turns them off. Turn
any of them back on with `enabled_rules`.

| Rule | Why it's off |
|---|---|
| `AvoidCurses` | Characters swear; tone isn't the checker's business. |
| `DiscourseMarkers` | Wants a comma after "Meanwhile" or "Besides", which fiction often skips. |
| `DisjointPrefixes` | Flags "re-entered", "over-wound" and phrases like "under cover of". |
| `Dashes` | `--` stands for an em dash in manuscripts, not an en dash. |
| `EllipsisLength` | "...." (a period and an ellipsis) is standard. |
| `Excellent` | Wants "excellent" for "very good", in dialogue too. |
| `LongSentences` | Long sentences are a literary choice. |
| `MassNouns` | Flags "a liking", "an affection", "a pinching, frosty morning". |
| `MissingPreposition` | Flags "I am sure", "his sisters were fine women". |
| `OxfordComma` | Fires on forms of address and asides; a style choice anyway. |
| `PossessiveYour` | Flags "you two gentlemen", "an eye upon you day and night". |
| `PronounInflectionBe` | Flags dialect in dialogue ("We was") and long subjects. |
| `PronounVerbAgreement` | Flags irregular past tenses after a pronoun: "he swore", "she flung". |
| `QuiteQuiet` | Flags "quite" everywhere: "quite early", "quite a while". |
| `RedundantThat` | "He said that that was fine" is grammatical. |
| `UnclosedQuotes` | Speech running over several paragraphs leaves all but the last open. |
| `UseEllipsisCharacter` | Three dots or "…" is a matter of typography, not grammar. |

## Local rules and prose statistics
<!-- keywords: word frequency, repetition limit, phrase count, preferred spelling, repeated neighbours, sentence length -->

For a quick count, choose
**Story › Editorial › Rules and Prose Statistics**. Choose a scene,
section, book or the whole project and press **Run check**. Project
includes all placed scenes. An unplaced scene can be checked on its own.
Checks run on your device and work with unsaved prose.

You can run a check with no rules. **Totals** lists scenes and chapters.
**Words** and **Phrases** show the most frequent words and groups of two
or three words within a sentence. **Repeated neighbours** counts pairs
like “the the”. **Sentences** gives each sentence's length in words.
Select a row to follow the count back to the source sentences.

Counts use Unicode word and sentence boundaries and ignore case. They
include visible prose across italics and other formatting, skipping
markup, metadata, cuts and footnote definitions.

### Checking your own patterns

Type a word or phrase in **New word or phrase**. To suggest a change,
add the **Preferred spelling**. For instance, enter “harbour master” and
“harbourmaster”. This matches whole words regardless of case. Press
**Run check** to preview the matches. Go back to **Rules** to adjust
the wording. Selecting text in the [style sheet](agents.md#editorial-guidelines)
and clicking **New rule…** starts a rule in the other pane.

**Advanced · Edit TOML** shows the whole file, including any phrase you
just entered. You can change an existing rule or insert an example for
a word or phrase, preferred spelling, regular expression or repetition limit.
Here is a repetition rule.

```toml
[[rule]]
id = "for-a-moment"
name = "Repeated pause"
kind = "repetition"
pattern = "for a moment"
whole_word = true
match_case = false
window_words = 250
max_occurrences = 2
enabled = true
```

This flags the third use of “for a moment” in 250 words and links to
the earlier uses. Longhand counts from the start of each match, in
manuscript order, across scenes and chapters. Each book starts a fresh
window.

Keep each `id` unique and stable. Set `enabled = false` to pause a rule.
Use `message` for a reminder and `preferred` for a suggested form. The
word, case and regular expression options work as in Find. Empty
matches are skipped.

**Run check** (`Ctrl+Enter`, or `Cmd+Enter` on Mac) previews your changes.
**Save rules** or {workspace::Save} writes
`editorial/rules.toml`. A broken rule shows its error and leaves the
saved file intact. Save your changes before jumping to the manuscript.
Switching panes keeps a draft. To leave without saving it, choose
**Discard changes** when asked. Escape keeps your draft.

In **Matches**, use **Previous** and **Next** or the left and right
arrows. Press **Enter** to open the selected passage. **Ignore this
occurrence** saves an exception for that rule and wording in the rules
file. If the wording changes, the rule can flag it again. **New finding…**
keeps a match for later review. **Suggest** adds a suggestion when the
replacement can preserve formatting. You decide whether to accept it.
Checks never change your draft or prevent saving or exporting it.

Turn on **Check scene while typing** for a count in the status bar after
you pause. Click the count to see the matches. This uses saved rules
and checks only the current scene.
Longhand remembers this choice on this device. The count disappears
in Hide all marks and when you hide spelling and grammar marks.
