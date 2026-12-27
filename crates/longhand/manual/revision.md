# Revision
<!-- keywords: editing, rewrite, redraft, second draft, track changes -->

Longhand gives you several ways to revise without losing track of what changed.

<!-- m7: check against implementation -->
- **Comments**: margin notes on a stretch of prose, with replies, that you
  resolve when they're dealt with.
- **Suggestions**: a proposed replacement for a stretch of prose, from you,
  from the spelling and grammar checker or from an agent, that you apply or
  reject.
- **Scene reviews** identify the version you checked, even when you made no edits.
- **Snapshots**: every project is a git repository, and Longhand commits
  your work as you go, so an earlier version of any scene is always there.
- **Scene cuts** keep discarded passages and alternate versions with a scene.

Comments and suggestions are described in
[Annotations, spelling and grammar](annotations.md#comments-and-suggestions);
snapshots in [Version control](files.md#version-control).

## Scene cuts
<!-- keywords: alternative ending, outtakes, restore, compare, save version, discarded passages -->

Select a passage and choose **Move selection to cuts** from the right-click
menu or **Edit**. Undo brings the passage back. To try another ending,
run **Save scene version…** from the command palette and name the current version before
you start rewriting. This keeps a copy of the whole scene's prose.

Open the **Scene cuts** section under **Review** in the inspector (it appears whenever the scene has cuts) or choose **Edit › Scene Cuts…**
({workspace::ShowCuts}). Pick a passage or version to see the saved text
and what restoring it would change. Minus lines show the current draft
and plus lines show the result.

- **Jump to** takes you to the original position, if Longhand can find it.
- **Copy** copies the selected part of the saved text, or all of it if
  nothing is selected. If the location is lost, paste it where you want it.
- **Restore passage** puts the words back. **Restore version** first saves
  the current prose in Cuts, then replaces it. You can undo either edit.

Only the draft counts towards your word count and goes into manuscript
exports. Cuts stay with the project, including in a project archive.
Scene details and story references stay with the scene. Check events,
facts and threads after changing what happens. Comments stay in the scene too.
Those that lose their words appear under [Orphaned annotations](annotations.md)
until Longhand can place them again or you place them yourself.

<!-- m7: check against implementation -->
## Reviewing a scene
<!-- keywords: finish scene review, reopen, reviewed, next scene to review, changed -->

Choose **Story › Scene Review › Mark Scene Reviewed** ({workspace::FinishSceneReview}) or
use **Review** in the inspector. Longhand saves the scene first and stores
the date and a hash of the prose. In Continuous draft this applies to the
active scene. In Review mode it applies to the selection or the scene at
your reading position.

**Next scene to review** ({workspace::NextSceneReview}) starts after the
current scene and wraps once. It uses the scope in [Progress](goals.md#review-progress).
**Whole project** includes unplaced scenes last.

Editing the prose changes **Reviewed** to **Changed since review**. Undo
back to the reviewed text restores **Reviewed**. A new title, status,
comment or pending suggestion leaves the review intact. Mark the scene
reviewed again to save the new decision. **Reopen scene review**
({workspace::ReopenSceneReview}) returns it to **Pending** and removes
the day's credit.

## Previous edits
<!-- keywords: track changes, revision marks, accept, revert, original -->

Older projects may have changes already made to the prose. Open **Issues**
or the scene’s **Review** inspector and choose **Previous edits**. Compare
**Before** with **Current**. A deletion has an empty current passage.

- **Keep change** keeps the prose and removes the mark.
- **Revert change** restores the original words and removes the mark.

Both actions support Undo in the scene. For an unplaced edit, copy the
original words from **Before** or select the passage and use **Place at
selection** in the inspector. Check the location before reverting.

**View › Marks › Previous Edits** controls the underlines and deletion
markers. On a visible mark, the suggestion keys also work for keeping
({workspace::AcceptSuggestion}) and reverting ({workspace::RejectSuggestion}).
Use [History](files.md#version-control) to compare ordinary edits.
