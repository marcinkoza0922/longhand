# Longhand UX review

Reviewed 2026-12-30 at `e06163b3`. These are observations for triage.
Scores reflect the original impact. [Follow-up checks](checks.md#after-the-fixes)
cover the fixes for UX-01 through UX-22, UX-24 and UX-26.

| Severity | Findings | Meaning |
| --- | ---: | --- |
| [5](#5--clearly-wrong-result) | 7 | The app changes the wrong text, contradicts a promise or blocks a valid task. |
| [4](#4--substantial-obstacle) | 15 | A misleading cue or obstacle puts a task or unsaved choices at risk. |
| [3](#3--recoverable-confusion) | 17 | A misleading cue or extra detour interrupts a task. |
| [2](#2--minor-inconsistency) | 10 | A small mismatch in words, layout or behavior makes the app harder to read. |
| [1](#1--subjective-impression) | 4 | A reasonable reader could interpret the design differently. |

The walkthrough used the desktop app headlessly on Linux, mostly with
the Standard keymap and the *Harbour* sample at 1280 × 820. We also tried
new projects, a series, split panes, smaller windows and other themes.
[Reproduction notes](checks.md) cover setup, evidence and limits.
**Source** marks outcomes traced in code or documentation without completing
the action. All screenshots show sample data.

## 5 — Clearly wrong result

| ID | Where | What happened |
| --- | --- | --- |
| UX-01 | Draft | Replace `ship` with `boat` across the manuscript while the combined Draft is open. History records five replacements. Typing a prefix in *Arrival* and saving silently **reverts all three replacements in that scene**. The previous version survives in History. |
| UX-02 | Replace all | Find `the` in *Arrival*, then open *The Lantern*. [Results and confirmation](replace-document.png) still reflect 71 matches in *Arrival*. Confirming changes 15 matches in *The Lantern*, including its title. |
| UX-03 | Replace all | Enable **Entire project** and immediately press `Ctrl+Alt+Enter`. The [prompt says three matches in one scene](replace-scope.png). Confirming changes five matches in three scenes. |
| UX-04 | Find | Find `ship` and leave **Replace** unchecked. `Ctrl+Shift+Enter` deletes the first match without showing the replacement field. The scene drops from 524 to 523 words. Undo restores it. |
| UX-05 | Find | Click the first sentence in the combined Draft and find `ship`. Search reports no matches with the word in view. Opening *Arrival* alone gives three. |
| UX-06 | Undo | Replace all `arrival` with `Home` in the open scene. The prompt promises one-step undo in the open document. Undo in either the title or prose leaves the new title in the binder and editor. |
| UX-07 | Collation | In a series, export a collated **Whole manuscript**. Preview [asks for a manuscript](series.png) even after selecting the second book. Choosing a single book earlier in **Collate manuscript** works. |

## 4 — Substantial obstacle

| ID | Where | What happened |
| --- | --- | --- |
| UX-08 | PDF export | **Source.** Standard manuscript offers Times New Roman. The export record can say Times while the PDF renderer sets Courier Prime. |
| UX-09 | Word export | Put a TODO in paragraph three of *Arrival* and cap the export at 40 words. Preview stops after the 29-word first paragraph but warns that the TODO will appear in the file. |
| UX-10 | Markdown export | **Source.** The manual promises a separate **Embed images** switch and a media folder. Desktop export writes the Markdown alone. Moving it can break image links. |
| UX-11 | Collation | Uncheck both parts. The empty preview invites checking a folder or document. Clicking the enabled boxes for *Port Calder* or *Arrival* leaves zero documents until their parent part is included again. |
| UX-12 | Threads | [The Letter is selected](threads.png) in the grid, inspector and footer. `F2` and **Delete…** target its chapter, *The Return*, even after clicking the scene. The prompt names the chapter before committing. |
| UX-13 | Corkboard | **Display › Card details…** offers [a field search](card-details.png) with no fields. The only choice opens settings. The heading clips the word “removed” and the manual still directs writers to **Schemas › Scene**. |
| UX-14 | Knowledge Matrix | [Before the first scene](knowledge.png), the grid and history say Mara is unaware of her parentage. The inspector says “Mara Voss (knows)” without a time qualifier. She learns it at step eight. |
| UX-15 | Knowledge Matrix | **Select fact…** on Admiral Hale’s aliases immediately creates a saved fact. The count rises from two to three before adding a character. Other rows in the same picker simply select an existing fact. |
| UX-16 | Calendars | Tab to **Day length** in Calder Reckoning. The [required field looks empty](calendar.png) even in focus at 1280 × 820. The summary says 24 hours. At 900 × 640 the era value disappears too. |
| UX-17 | Datasets | In **New view…**, group Scenes by Chapter. Choose **Scenes** again. The four groups disappear and the eight original rows and default columns return without warning. |
| UX-18 | New project | In **Customize project**, Tab moves from title to folder to Dedication, skipping the structure choices including Series. The genre and world choices also lack a keyboard path through the cards. |
| UX-19 | New project | Uncheck **Main** on step three. Go back and change General fiction to Fantasy. Returning to step three silently restores the checkmark. |
| UX-20 | Settings | **Startup view** says projects can override it. The manual gives a path to a missing control. [UI-003](../../../spec/workspace.md#ui-003) and the settings tests make it a global preference. |
| UX-21 | Research | **Remove** on *Bells.mp3* asks to delete the file beyond History’s reach. **Remove attachment** on a note only detaches it. The deletion warning counts attachments but leaves out the related links from *The Crossing* and *Mara Voss*. |
| UX-22 | Manual | [Beside a scene at 1024 × 680](manual.png), the chapter list leaves about 64 pixels for the article. Even “Corkboard” breaks across lines. The same problem occurs in a single pane at 640 × 400. |

## 3 — Recoverable confusion

| ID | Where | What happened |
| --- | --- | --- |
| UX-23 | Key bindings | **Press keys** reports only **Insert scene break** for `Ctrl+Shift+Enter` and **Approve agent item** for `Ctrl+Alt+Enter`. Neither reveals the replacement actions in Search. Looking up “replace all” also finds nothing. |
| UX-24 | Suggesting | Search offers to replace all three matches in *Arrival*. Only after confirmation does the status tell the writer to switch to Editing. All three were ineligible. |
| UX-25 | Replace | With **Match case** on, click the dimmed **AB** or press `Alt+P`, then turn Match case off. The preserve-case setting has changed. Its tooltip also ends mid-sentence. |
| UX-26 | Find in Project | From manuscript-only search, the panel opens with Manuscript and Research selected. The manual describes a manuscript-only default and three scopes. The panel has [four independent areas](../../../spec/editor.md#observations). |
| UX-27 | Draft | Hover over the active **Draft** button in *Arrival*. Clicking it keeps the 524-word scene. Its advertised shortcut, `Ctrl+Alt+V R`, opens the 1,188-word combined Draft. |
| UX-28 | Word counts | Go from chapter Outline to Draft and click in *Arrival*. The heading pairs “Arrival” with 610 words while the status bar shows 524. Neither labels the chapter versus scene total. |
| UX-29 | Binder | Filter for `mara` and press Enter. The first fuzzy match, *Admiral Hale*, opens ahead of *Mara Voss*. The Manuscript tab can still look active while showing Codex results. |
| UX-30 | Commands | In Outline, the disabled **Select all visible cards** hint lists Outline as a valid place to use it. The command requires Corkboard. |
| UX-31 | Split panes | With *Bells.mp3* open beside active *Arrival*, **Play or pause recording** is disabled. The hint says “with a recording open” and omits that its pane must be active. |
| UX-32 | Progress | From **Review**, open **Daily goal**. Saving returns to Progress. Escape drops back to Draft. Following the dismissed issues link and going Back also returns to the scene. |
| UX-33 | Reading mode | **Margins › Wide** makes the margins narrower. The choice controls the text column. The “~46 characters wide” estimate yielded 96 characters on the first line of *Arrival*. |
| UX-34 | History | **Source.** Under **This document**, **Open as a copy…** sits beside **Restore this version**. It creates and opens a separate copy of the whole project. |
| UX-35 | New project | Clear the project title and press Enter. The error is below the visible part of the form at 1280 × 820. On step three it appears away from the field on step one. |
| UX-36 | Codex | On *Mara Voss*, **Review** beside “Generated, not reviewed” opens feedback saying “No open items”. **Approve agent item** is a separate command. |
| UX-37 | Codex manual | **Source.** One passage promises deletion of populated default types with choices for their entries. An earlier passage and the deletion checks rule this out. |
| UX-38 | Dataset manual | **Source.** **Project › New View…** points to a missing menu. The line chart example requires a custom Tension field that the current dataset rejects. |
| UX-39 | Charts | Choose **Start words** for X on a line chart. Type `words` for Y and press Enter. **Words** ranks third. The chart plots Start words against itself. |

## 2 — Minor inconsistency

| ID | Where | What happened |
| --- | --- | --- |
| UX-40 | Timeline | The empty view tells writers to set **Time** on a scene. The field reads **Place on timeline**. |
| UX-41 | Datasets | *Arrival* has Position 0 while Corkboard numbering starts at 1. The same row uses `mara-voss` and `chapter-1` where other views show names. |
| UX-42 | Knowledge Matrix | **Select fact…** includes “Captain Hale and Elin Voss's leads to is Mara is born.” The sentence obscures the relationship. |
| UX-43 | Review | In *Arrival*, a writer’s reply to an agent comment is attributed to “You”. A separate comment by the same writer says “Me”. |
| UX-44 | Issues | Press `Ctrl+Shift+D` and expand Filters. Two **Clear filters** actions with different styling appear together. |
| UX-45 | Export | At 1280 × 820 the options scrollbar cuts through the right-hand font name in the [Word dialog](series.png). |
| UX-46 | Writing manual | The image instructions point to **Insert › Image…**. The menu bar puts it under **Format**. |
| UX-47 | Counts | Progress shows “1 dismissed issues”. Removing *Bells.mp3* prompts “History cannot recover these 1 files” and “1 attachments”. |
| UX-48 | Progress | At 318 of 600 words, “today keeps it going” can suggest the streak already includes today. [The count](../../../../crates/longhand/src/progress/text.rs) excludes today. |
| UX-49 | Issues | With both sidebars and Highlights open at 900 × 640, [only the tops of the letters](issues.png) in “Checked 21 documents” show above the results. |

## 1 — Subjective impression

| ID | Where | What might give pause |
| --- | --- | --- |
| UX-50 | Editor | The off switch next to **Editing** can look as if editing is disabled. Hovering clarifies that Suggesting is off. |
| UX-51 | Outline | In *Port Calder*, the parent *Part One: The Harbour* recurs in the header, up control and breadcrumb. The repetition makes the current level less prominent. |
| UX-52 | Search | With no hits, “No matches” appears twice in the same panel. The second message can look like a separate status. |
| UX-53 | Binder | The blue dot beside *The Lantern* in the [split view](manual.png) marks the other pane’s document. It could pass for an unread indicator. |
