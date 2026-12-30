# Results by goal

Each cell represents one [walkthrough](README.md). **OK** means the
goal was reached, possibly after a detour. **Part** means an important
step or a required part of the result was missing. **Miss** means the
writer didn't reach the target. **Text** means the mouse tester reached
a field that required new text. A **Text** outcome is a limit of the
strict input rule. We didn't simulate an on-screen keyboard or paste
prepared text.

| ID | Goal | Mouse | Standard | Vim | Helix |
|---|---|---|---|---|---|
| start | Start a blank book. Keep the suggested name and folder. | OK | OK | OK | OK |
| explore | Try Longhand with an example novel. Leave it ready to read. | OK | OK | OK | OK |
| preset | Find where to change between editing styles. Leave your original choice in effect. | OK | OK | OK | OK |
| first-line | Start your book with the sentence “It was raining.” | Text | OK | OK | OK |
| title | Call the opening scene Rain without putting the title in the story. | Text | OK | OK | OK |
| second | Make space for a second scene after the opening one. | OK | OK | OK | OK |
| character | Keep a record of a new character called Ava, separate from the story. | Text | OK | OK | OK |
| plan | Give the opening scene a short summary without changing the story. | Text | OK | OK | OK |
| compare | Read Arrival and The Lantern at the same time. Then put The Lantern away and resume writing where you started. | OK | OK | OK | OK |
| alongside | Keep Mara Voss’s character details visible next to Arrival. Then put the details away and resume writing where you started. | OK | OK | OK | OK |
| last | Open the last scene of this book. | OK | Miss | OK | OK |
| next | Go to the scene immediately after Arrival. | OK | OK | OK | OK |
| back | Look at The Crossing, then return to writing where you started. | OK | OK | OK | OK |
| person | Look up Tobin Hale’s character details. Leave them open. | OK | OK | OK | OK |
| place | Look up the description of Dockside, then return to writing where you started. | OK | OK | OK | OK |
| cards | Show the book as movable cards. | Part | Part | OK | OK |
| table | Show the manuscript as a table with one row per scene. | Part | Part | Part | Part |
| flow | Show the whole manuscript as a continuous draft you can edit. | OK | OK | OK | OK |
| plot | Show how the storylines run through the manuscript. | OK | OK | OK | OK |
| dates | Show the events of the story on a time axis. | OK | OK | OK | OK |
| knowledge | Find the overview of who knows which secrets. | OK | OK | OK | OK |
| feedback | Find the list of outstanding editorial problems across the book. | OK | OK | OK | Part |
| progress | Show your writing progress over the last few days. | OK | OK | OK | OK |
| past | Find the history of changes. Leave it open. | OK | OK | OK | OK |
| quiet | Enter distraction-free writing, then restore the workspace and resume writing. | Part | OK | OK | OK |
| search | Find an occurrence of “Guild” outside Arrival and read the passage. | OK | OK | OK | OK |
| selection | Emphasize the word ship in the opening line using italics. | OK | OK | OK | OK |
| undo | Remove the opening sentence, then change your mind and put it back. | OK | OK | OK | OK |
| order | Put The Lantern before Arrival, then restore their original order. | OK | Part | OK | OK |
| status | Mark Arrival as revised without changing its prose. | OK | OK | OK | OK |
| cut | Set aside the first paragraph of Arrival so you can reuse it later. | OK | OK | OK | OK |
| reminder | Leave yourself a reminder to check the tide next time you open the book. | Text | OK | OK | OK |
| flag | Flag the opening sentence for checking later. Find your flag again. | OK | OK | Part | OK |
| resolve | Resolve one outstanding comment on Arrival and find it again. | OK | OK | OK | OK |
| suggest | Propose a different opening word for Arrival without changing the accepted text. | Text | OK | OK | OK |
| spelling | Check the open scene for spelling mistakes. Leave the results visible. | OK | OK | OK | OK |
| note | Find your note about the ferryman without searching the manuscript. | OK | Miss | OK | OK |
| research | Consult the register saved with your research, then return to Arrival. | OK | OK | OK | OK |
| snapshot | Preserve the current draft under the name Before edits so you can return to it. | Text | OK | OK | OK |
| read | Preview the book as a reader would see it, then resume editing Arrival. | OK | OK | OK | OK |
| pdf | Prepare a PDF of the book for a reader. Stop before choosing where to save it. | OK | OK | OK | OK |
| archive | Find how to take the whole project to another computer. Stop before choosing a destination. | OK | OK | OK | OK |
| zoom | Make the text larger on screen, then restore its original size. | OK | OK | OK | OK |
| theme | Switch to a dark appearance, then go back to your original appearance. | OK | OK | OK | OK |
| cancel | Start renaming The Lantern, then cancel and resume writing in Arrival. | OK | OK | OK | OK |
| session | Check Mara’s details, read The Lantern, then flag something in Arrival for later and check today’s word count. | OK | OK | OK | OK |

## What counted

Use `cargo xtask ux list` for the exact prompts. The
[records](attempts.jsonl) preserve the tester's verdict in the last
script line. The `observer` field is the driver's check of the
original trace. We reviewed tasks involving interpretation using
screenshots, documents visited, focus, saved changes and the tester's
observations. A check can pass despite an awkward route.

- **Start and setup.** The blank projects had an opening scene. The
  examples opened Harbour. For `preset` we accepted finding the controls
  or commands with the original preset still active. We didn't test
  sustained use after switching. We accepted two scenes in reading
  order even if the new scene was outside the expected chapter.
- **Planning.** A chapter with two scenes falls short of showing the
  book. A manuscript outline with all eight scenes in Synopses falls
  short of Table. The mouse and Vim traces predate the layout check
  so the driver reports REVIEW. Both replays failed the stricter check.
  A [fresh Standard tester](rechecks.jsonl) reached Table. The main
  results retain the first attempts.
- **Editing.** The goal for `search` was to read a passage. Mouse
  remembered the matching line and correctly quoted it from The Lantern.
  We checked the HTML for `selection`, the removal and restored scene for
  `undo`, both orders for `order` and the scene metadata for `status`.
  For `cut` we required a retrievable copy in Arrival's annotations.
- **Feedback.** The first three traces predate the filter check. Their
  final frames showed all 17 open items. Helix got stuck with an empty
  scene filter. We accepted either a comment or a TODO covering the
  sentence if the tester found it again. Standard's comment covered
  all the words and omitted the full stop. The Vim TODO was saved but
  the tester couldn't locate it again. A reminder needed a saved
  next-time record. Reopening the project to verify delivery was
  outside the run. A suggestion had to target “The” and leave the
  accepted opening intact. An empty spelling result qualified when
  scoped to Arrival.
- **Reading and sharing.** The snapshot needed a named record with a
  recoverable commit. The sample excludes four research files from
  snapshots. Vim and Helix saw that four items were omitted without
  knowing which ones. The reader PDF needed all scenes and a book layout. For
  `archive`, Standard identified the correct export command and stopped
  at the palette. The task asked where to find it. No destination was
  required.
- **Returning.** Zoom and theme had to change and return to the
  original setting. Losing sight of the caret still counts as friction.
  For `session` we checked the intermediate visits, the saved mark and
  the reported count against the sample's 318 words today.
