# First-use walkthroughs

The clearest risk was a familiar search changing the book. A tester who
had opened two panes by searching “split” repeated the sequence with
the caret inside a sentence. Enter divided the scene and the intended
search term became part of the story. We reproduced it after moving
just one character.

## Results

Review confirmed **165 of 184** attempts. Each profile tried 46 goals.
Seven of the 172 attempts marked done were only partly complete. All
four original testers missed the table layout, two missed the scope
of the corkboard and one left the scenes in reverse order.

| Profile | Reported done | Confirmed | Partial | Missed | Needed text |
|---|---:|---:|---:|---:|---:|
| Mouse only | 38 | 36 | 3 | 0 | 7 |
| Standard | 44 | 41 | 3 | 2 | 0 |
| Vim | 45 | 44 | 2 | 0 | 0 |
| Helix | 45 | 44 | 2 | 0 | 0 |
| Total | 172 | 165 | 10 | 2 | 7 |

The last four columns give the [reviewed outcomes](matrix.md).
The mouse tester found all seven fields that required typing. Testers
reported a missed search or detour in 39 attempts, including some they
eventually completed. All four managed the combined writing session,
from checking Mara's details to finding today's word count. The
two fresh rechecks are separate from these totals.

## Where to start

1. **Protect the manuscript.** Keep the default for “split” predictable
   and make a file split easy to undo. Check the last selected character
   when applying italics in Vim and Helix. Both presets saved only three
   of the four letters in “ship” in separate controls.
2. **Give the mouse an exit from focus mode.** One tester entered
   from View and another from Commands. Both got stuck. Retest using only
   the pointer with the word count turned off.
3. **Make scope obvious.** Two of eight scenes looked like the whole
   book. Even writers who expanded all chapters mistook Synopses for
   Table. Show which part of the manuscript is included and expose
   the choice of layout.
4. **Match the words writers tried.** Start with “new character”,
   “summary”, “status”, “preview” and “go to note”. Check the first
   enabled result with the caret both at the start and inside a scene.
   Show the working shortcut for opening a result beside the current
   scene in the picker.
5. **Preserve orientation.** Give the primary welcome action initial
   focus, keep the title and caret visible at first open and after zoom,
   and show complete choices in the status menu.

## Evidence

- [Results by goal](matrix.md) compares the four attempts at each task and explains the grading.
- [Navigation and discovery](navigation.md) covers first launch, planning, command search, panes and focus mode.
- [Editing and recovery](editing.md) gives short reproductions and saved-file checks for the highest risks.
- [Session records](attempts.jsonl) contain the actions, tester observations and final evidence for each attempt.
- [Fresh rechecks](rechecks.jsonl) record two single-goal attempts with new testers.
- [Entry picker](picker.png) shows the empty footer after searching for Mara in Vim.
- [Outline status](status.png) shows the open menu with truncated choices.

## How we ran it

We used the [walkthrough driver](../../usability.md) against the Linux
app based on `26c793e9`, at 1280 × 820 with Longhand Light. These were
disposable books. No user projects were opened. There were four
separate GPT-6.3 Astra testers at low reasoning effort. Mouse, Standard
and Vim ran together. Helix started once Vim finished. Each got the
same 46 goals in catalog order. The app reset for each task. The
tester could remember previous discoveries. Some independent windows
were started in advance, so timings overlap. Two additional fresh
testers with the same model and effort each repeated one task.

The agents used the terminal driver, saw the task identifiers and
were instructed to use only the task, rendered screenshots and familiar
conventions. Command search and shortcuts shown during ordinary use
were allowed. Source, manuals, shortcut references, trace files, other
runs and asking the observer for hints were out of bounds. The driver
enforced the device restriction. Knowledge restrictions relied on
instructions. No manual visit appeared in the observations. Some
testers batched actions without checking every intermediate frame.
Keyboard profiles started with their own preset, including on Welcome.

We asked testers to stop after three failed approaches or a loop. They
reported detours inconsistently. The input count includes characters
typed and the component events of a drag. It excludes thinking time.
Use these records to locate friction. Comparing raw step counts across
devices would be misleading. A completed task can include a difficult
recovery. Results from one model and one attempt per cell cannot
estimate success rates for people.

## Replay a record

Review the script first. For example, with jq installed, from the
checkout root run these commands to repeat the Standard note attempt
in a new disposable project.

~~~sh
jq -r 'select(.profile=="standard" and .goal=="note") | .script[]' \
  docs/spikes/usability/attempts.jsonl | cargo xtask ux run standard note
~~~

Use the printed directory with `cargo xtask ux report`. Each script
starts after frame 0000. Each input, wait and final report advances
the frame number by one. Notes have no frame. The records retain the
observer result, input count, visits to active documents, final writing
focus and caret. The [matrix](matrix.md) adds the reviewer's judgment.
Tests of a known route and independent reproductions are separate from
the four attempts. Screenshots and clocks can differ across machines.
The full scratch projects, caches, histories and frame sequences are
excluded from version control.

Next, try the highest-risk tasks with writers in a real window. Include
a narrow layout, custom bindings, multi-monitor scaling and project
reopening. Use different books and vary the order so a previous task
doesn't give away the next route. The PDF and archive tasks stopped
before choosing a destination. Native file dialogs, exported artifacts,
assistive technology and real desktop focus still need human checks.
