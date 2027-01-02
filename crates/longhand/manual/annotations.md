# Annotations, spelling and grammar
<!-- keywords: track changes, proofreading -->

Annotations are notes attached to passages of a scene: **comments** in the
margin, **suggestions** of a replacement, and **link overrides** that correct
the automatic links to the Codex. You write them, agents write them,
and you decide which changes to apply.

Annotations belong to scenes. Codex entries get spelling and grammar checks
but no annotations.

## Highlights
<!-- keywords: highlighter, color, marker, private, highlight color -->

Click **Highlighter** on the editorial toolbar in a scene or Draft.
The pointer becomes a marker over the text. Drag across the words you
want to mark and release to save the highlight. Drag again to mark
another passage. Right-click, press `Escape` or click **Highlighter** again to stop.

Click the swatch beside **Highlighter** to choose a color. Gold is selected
by default. Choose **Custom color…** to drag in the color square and hue
strip or enter six hex digits, then click **Apply**. With the pen off,
choose a color to highlight the selection or recolor the highlight under
the caret. With no passage selected, choosing a color activates the pen.
**Manage palette…** edits the same project colors as **Text color**.
Gold and the other Longhand colors follow the writing page.
Drag across any part of a highlight to change its color.
Painting within a highlight of the same color leaves it alone. Paint the
gap between two highlights of the same color to join them.

While **Highlighter** is on, hold `Shift` to switch to the eraser.
Click a highlight to erase it. Release `Shift` to switch back.
Undo and redo work one stroke or erasure at a time.

Open **Highlights** in the bottom panel to browse passages by color. Choose
**Current scene** or **Project**. Click a passage or select it and press
`Enter` to jump to it. Right-click a passage and choose **Change highlight color…**
and click **Apply**, or choose **Remove highlight**. Use **View › Marks › Highlights** to show or hide
highlights in the text.

With text selected, **Story › Highlight** ({scene_editor::ToggleHighlight})
adds a highlight or removes one covering exactly those words. In the
draft, you can also right-click inside a highlight and choose
**Highlight color…** or **Remove highlight**. **Clear formatting** leaves
highlights alone.

Highlights travel with the project. Reading mode, manuscript exports and
agent annotation lists omit them.

## Comments and suggestions
<!-- keywords: notes, margin notes, track changes, tracked changes, edits -->

### Adding a comment
<!-- keywords: note, annotate, remark, margin note -->

Select a passage or place the cursor on a word in the active scene, then click **Comment…** on the
editorial toolbar or choose **Story › Add Comment…**
({scene_editor::AddComment}). You can also right-click the word or selection
and choose **Add comment…**.
Type the comment and press
Ctrl+Enter, or click **Comment**. In this box Enter starts a new line, so a
comment can run to several paragraphs; Escape cancels.

The commented text gets a faint background, and an icon appears in the
gutter to the left of the line. Hover over the icon to preview the comment.

### Suggesting while typing

Choose **Story › Suggesting** or click the **Editing** switch in
the editorial toolbar. The choice belongs to the current editor. You can
use it in a scene, the active scene in Draft or an entry’s
editable **Notes**. Each new editor opens in **Editing**.

In **Suggesting**, the editorial toolbar shows **Suggest change…**,
**Report issue…** and **Add to issue…** directly. Right-click a selection
in one scene for all four feedback commands. At the cursor, choose
**Suggest change…** to insert text or **Add comment…** on a word.
In **Editing**, use **More** on the editorial toolbar for suggestions and
issues. Click **Suggesting**
to return to **Editing** and see the formatting toolbar, **TODO…** and
**Provisional…** again.

Select **ran quickly** and type **sprinted**. The proposed text opens
beside the passage. Type at the cursor to suggest an insertion. Use
Backspace, Delete or Cut to suggest a removal. Choose **More** to add a
reason. Undo and redo inside the proposed text work on that text.

Longhand saves the suggestion after a pause, when you leave the input,
when you save or when you switch back to **Editing**. Press Escape to
discard changes since the last save. Returning to the original wording
withdraws the suggestion. To remove a saved suggestion, reject it in
**Review** or **Issues**.

If saving fails, use **Copy text** to keep the proposed wording or
**Review again** to retry. Switch to **Editing** for formatting and images.
The original wording appears in the draft and exports until you accept
the suggestion.

### Suggesting a replacement
<!-- keywords: track changes, tracked change, propose edit, redline -->

Select the text in the active scene and choose **Story › Suggest Change…**
({scene_editor::AddSuggestion}). The box starts with the text as it is;
change it to what you'd write instead, and press Ctrl+Enter. The text is
underlined until the suggestion is applied or rejected.

For a comment, select at least one character. To suggest an insertion,
place the cursor where the new text belongs. To suggest a deletion, clear
the proposed text. Add a reason or choose a related issue if useful.
In Draft, keep the selection in one scene.
In Helix or Vim, press `v` to select the character under the cursor.
The dialog quotes the passage as it appears in your current view. The
replacement field includes any Markdown formatting in the selection.

### Reading, replying and resolving
<!-- keywords: done, close comment, mark resolved -->

Rest the mouse on annotated text to see its card:

- A **comment** shows the thread, who wrote each note and when, with
  **Reply**, **Resolve** and **Delete**.
- A **suggestion** shows the original struck through beside the
  replacement, with **Accept** and **Reject**.

The same actions are commands, which act on the annotation whose card is
showing, or else the one under the cursor:

| Command | Keys |
|---|---|
| **Reply to comment…** | {scene_editor::ReplyToComment} |
| **Resolve comment** (resolves the whole thread) | {scene_editor::ResolveComment} |
| **Accept suggestion** | {workspace::AcceptSuggestion} |
| **Reject suggestion** | {workspace::RejectSuggestion} |
| **Delete comment or suggestion** | {scene_editor::DeleteAnnotation} |
| **Next comment or suggestion** | {scene_editor::NextAnnotation} |
| **Previous comment or suggestion** | {scene_editor::PreviousAnnotation} |

Open a suggestion in **Review** or **Issues** to compare the original
wording under **Before** with the proposed wording under **After**.
Choose **Accept** to apply the change or **Reject** to keep your draft.
The suggestion underline briefly fades on the replacement or the wording
you kept. With reduced motion it clears immediately.

Applying a suggestion replaces the text. If the passage changed, Longhand
shows the original, current and suggested wording. The suggestion stays
pending. Check the text and make any changes yourself. The same rule applies
to passages and insertion points in a [returned draft](export.md#comparing-a-returned-draft).

Applying, rejecting and resolving can be undone like typing: undo puts the
text and the annotation back as they were, and redo does it again. Adding
and deleting annotations aren't undo steps.

Deleting asks first when a comment has replies, or when someone else wrote
it (a reader, an agent or the checker). Your own notes go at once.

Resolving a comment, or applying or rejecting a suggestion, doesn't delete
it: it is kept in the file and listed under **Resolved** in the inspector.

### Finding annotations
<!-- keywords: jump to comment, next comment, list comments, scrollbar, ticks, pips, marks -->

- **The gutter** shows one icon per line with marks. Hover over the icon
  to see the annotation and highlight its passage. If several marks of
  the icon's kind start on that line, the tooltip lists marks in text order
  and Longhand highlights all the marks on the line. Click to put the
  cursor at the start of the first highlighted passage and open its
  details in **Review**. Longhand keeps an existing selection.
- **The overview ruler** is the thin line on the scrollbar. Its ticks
  show where marks fall in the whole scene. Comments, suggestions and issues
  sit on the left. Spelling and grammar issues sit on the right.
  Point at a tick to preview the passage. Longhand highlights the passage
  and its gutter icon if they're in view. Point at a gutter icon to find
  its tick. When several marks share a tick, the preview counts them by
  kind and gives open comments priority. Click to jump to the passage shown.
- **Review** in the inspector lists **Comments**, **Suggestions** and
  **Issues** in passage order within each group. Click a heading to fold
  or unfold it. Longhand remembers your choices as you switch documents.
  A short line beside each quoted passage sits directly under the group
  icon and matches its color.
  Hover over an item or use Tab or Shift+Tab to preview its passage.
  A line connects the item to the highlighted text. An arrow points up or down
  when the passage is off screen. The page stays in place.
  Click the item or press Enter to jump to the passage and open the details.
  The line disappears. The passage stays highlighted while the item is
  selected in **Review**, even if you preview another item. Editing the
  text clears the highlight.
  A highlighted header and a line down the full row mark the open item. Choose
  **Jump to** to return to the passage or **Show in Issues** to open the item
  there. **Resolved** holds past
  decisions, including accepted and rejected suggestions.
- **Go to annotation…** ({picker::Annotations}) lists them all in a
  picker; pick one to go to it.
- All comments and suggestions across scenes appear in [Issues](story.md#issues).

### Orphaned annotations
<!-- keywords: lost comment, deleted text, detached -->

Deleting an entire passage leaves its annotations **orphaned**. Undo the
deletion to restore the text and its attached comments, suggestions and
issue locations. The inspector lists orphans under **Unplaced** with
the text they were on. To attach one again, select the right text in
the editor and click **Place at selection**.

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

Choose **TODO…** or **Provisional…** on the editorial toolbar. Select text
first to mark it with an optional note, or place the cursor where you want
to insert new text. In a narrow pane, open **Mark** to find both commands.

From the context menu or command palette, select text and choose **Mark as TODO…**
or **Mark as provisional…**. To insert new marked text at the cursor, choose
**Add TODO text…** or **Add provisional text…**.

To find a passage again, search the command palette for “TODO” or “flag”
and choose **Show draft marks…**. Type a few words of the passage and
press `Enter` to jump to it. These marks stay with the document and
appear under **Draft marks** in the inspector.

To unmark text while keeping the prose, right-click it and choose
**Clear TODO mark** or **Clear provisional mark**, hover the passage and
click **Clear mark**, click **Clear mark** on its row in
**Draft marks** in the inspector, or run **Clear mark**
({scene_editor::ClearDraftMark}) from the command palette. Hover a marked
passage to switch between **TODO** and **Provisional**.

When you collate or export a draft containing TODO or provisional text,
Longhand shows a warning listing how many passages are included.

## Link overrides
<!-- keywords: unlink, wrong link, not a name, ignore name, disambiguate -->

Longhand links the names of Codex entries in your prose automatically (see
[Links in the manuscript](codex.md#links-in-the-manuscript)). When it gets
one wrong, override it at that place:

- **Link to entry…** ({scene_editor::LinkSelectionToEntity}) links the
  selection, or the name under the cursor, to an entry you pick—either to the
  **Whole entry** or to a specific field on that entry (such as **First name**,
  **Last name**, an **Alias**, or **Born**). Entries and fields whose values
  match your selection appear first. Adjacent links to the same entry
  consolidate into a single hover card. If a linked field later changes in the
  Codex, hitting **Save** offers to update every linked occurrence, and any
  skipped link shows an **Update** option on hover. Use a general entry link
  for a nickname or description that should link only here, or to settle an
  ambiguous name ("Hale" here means the admiral).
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

Use [History](files.md#history) to compare a scene with an earlier draft.

## Spelling and grammar
<!-- keywords: spell check, spellcheck, proofreading, typos, red underline, grammar check -->

Longhand checks spelling and grammar as you write, in scenes and Codex
entries, with the Harper checker built in. Nothing is sent anywhere. The
check runs a moment after you stop typing.

Spelling has a wavy underline. Grammar and
punctuation have a straight underline. The card names
the kind, so color is never the only sign.

### Fixing a problem
<!-- keywords: correct spelling, quick fix, fix typo, context menu, right click -->

Rest the mouse on an underline to see what's wrong and up to four fixes;
click one to apply it. A misspelling also has **Add to dictionary**; a
grammar, punctuation or style issue has **Ignore in this project**, which silences that
exact phrasing for that rule in the project. Right-click an issue for the
same choices.

From the keyboard:

| Command | Keys |
|---|---|
| **Next spelling or grammar issue** | {scene_editor::NextDiagnostic} |
| **Previous spelling or grammar issue** | {scene_editor::PreviousDiagnostic} |
| **Fix spelling or grammar issue…** | {scene_editor::FixDiagnostic} |
| **Add word to dictionary** | {scene_editor::AddWordToDictionary} |
| **Ignore here** | {scene_editor::IgnoreHere} |
| **Ignore in this project** | {scene_editor::IgnoreDiagnostic} |

**Fix spelling or grammar issue…** works on the problem at the cursor: it
lists the fixes and **Ignore here**. Choose **Ignore here** to hide one issue
until you change or remove the marked text. Longhand remembers your choice
when you reopen the project. Use **Undo** in the status bar or open **Review**,
check **Show ignored issues** near the bottom and select **Stop ignoring**.

**Add word to dictionary** takes the misspelled word
at the cursor, or the word under it.

Click **Spelling and grammar** in the status bar or press
{workspace::ShowDiagnostics} to open **Issues** for the current scene or
entry. Select a result to see the passage, rule and available fixes.
In **Review**, open **Spelling** or **Grammar** and select a result.
In **Issues** or **Review**, choose a named fix to edit the text directly,
even in Suggesting mode. Use **Undo** to reverse the edit.
Use Back to return to your list.

### Checking the project

Choose **Story › Issues**, then choose a scope. Longhand checks scenes, including
unplaced scenes in **Whole project**, and Codex **Notes**, summaries and
long text fields. Each scene uses its manuscript’s style. Entries use the
project defaults. **Spelling** lists misspellings. **Grammar** includes
punctuation and style. Choose **Automatic checks** under Author to see
both groups and **Stale records**.

You can review results while Longhand checks the remaining documents.
**Stop checking** keeps the results so far. **Resume** continues from
there. If a check fails, use **Retry**. Closing the last view that needs
the results stops the scan. Longhand reuses current results when you
return. Checks stay in memory for this session.

### Saved suggestions from Harper

Earlier versions could save Harper’s fixes as suggestions. When an open suggestion
already proposes the same change, **Review** lists it once under **Suggestions** with the check’s message.
Filter by **Spelling** or **Grammar** and choose **Review suggestion**
to see the proposed change. Rejecting it leaves the check available
while the wording still triggers the rule.

### The dictionary
<!-- keywords: custom dictionary, ignore word, learn spelling, british spelling, american spelling, language lexicon, conlang -->

Names and aliases of your entries are never flagged: the Codex is part of
the dictionary. Words and alternate forms stored in a **Language** entry's
**Lexicon** field (under **Codex › Languages**) are also accepted by the
spell checker without auto-linking in prose. Right-click a misspelled word
and choose **Add to language lexicon…** to open **New Language**. Enter a
name, edit the word in **Lexicon** and save. To see this action when Languages
is empty, turn on **Show empty types** or show the type in the Codex settings.

For one-off real-world foreign words, uncommon surnames and house spellings,
words you add with **Add to dictionary** go into the project's `longhand.toml`:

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
  flagged `text`. **Ignore in this project** adds an entry here.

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

Turn on **Check scene while typing** for a count in the status bar after
you pause. Click the count to see the matches. This uses saved rules
and checks only the current scene.
Longhand remembers this choice on this device. The count disappears
in Hide all marks and when you hide spelling and grammar marks.
