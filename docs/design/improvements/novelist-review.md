# A novelist’s first week with Longhand

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

A product review from the perspective of a writer deciding whether to
entrust a novel to Longhand, 16 December 2026. These are proposals to test.
They come from trying a new project and [Harbour](../sample-novel.md).
The first-person questions below describe situations a writer might face.

**Start with the first page, the second morning and the first handoff.**
Those are the points where a writer can lose confidence before discovering
what makes Longhand useful for a long book.

## The first page

### Can I just start writing?

On a blank page I see a chapter, an untitled scene, a second title field,
status, POV, synopsis, mentions and comments. There’s more to fill in than
there is to read. I might reasonably think I have to plan the scene before
I can write it.

- Start a blank novel with the cursor in the prose and the inspector
  collapsed. Keep a visible way to open scene details. Remember my choice.
- Let me leave a scene unnamed. Show a few opening words in the binder so I
  can tell three unnamed scenes apart. Keep the ID stable.
- Offer **Start writing**, **Plan on cards** and **Import a manuscript**
  at the same starting point. Importing a draft currently involves creating
  a project and cleaning up the empty first chapter.

### Can the page stay quiet?

In *Arrival*, the opening lines compete with colored underlines, margin
icons, ticks on the right and two sidebars. Clean Page, focus mode and
hiding individual panels already help. Finding the right combination takes
work, and sometimes I still want the binder while writing.

Offer a writing layout and a reviewing layout. Let each remember panels,
visible marks, text width and spacing. Switching should keep the same
sentence under my eyes. Keep spelling, links and comments available on
demand. A comment I hide while drafting must still be there at review.

### Will the words on the page be the words I send?

Two useful regression cases came out of the review. Two lines of dialogue
separated by Enter could become one paragraph in Word. Deleting the
italicized word in “A *quiet* day” could leave a stray asterisk in Vim or
Helix. Both shake confidence in every page that follows.

The [HTML scene work](../file-formats/scenes.md) addresses these examples.
Keep testing the experience end to end. Paste prose from Writer, split a
paragraph inside italics, delete across a style boundary, undo, reopen and
export. Compare the paragraphs and emphasis in all three keymaps. A writer
should be able to finish this exercise without opening Source.

## Coming back tomorrow

### Where was I going with this?

Reopening at the cursor finds my last sentence. It doesn’t tell me that
tomorrow I meant to give Mara a reason to open the letter.

Let me leave a one-line **Next time** note at the cursor. On return, show
it beside the last few lines, with a way to dismiss it or jump to its
passage. Build on Quick note and the existing Inbox. Keep it out of the
word count and exports.

### Can I fix the transition while I’m reading?

[Read](../ui/views/manuscript.md#reading) lets me hear the rhythm of a
chapter. A double-click opens one scene and Back returns to the reading
position. Fixing the last line of one scene and the first of the next
means leaving that context twice.

First try an inline edit of one scene with the adjoining paragraphs still
visible. Keep undo and comments attached to that scene. A good test is to
cut a repeated sentence at a scene boundary, change the reply, and carry
on reading without finding my place again.

### Can I put this scene aside without throwing it away?

I might have two good versions of a confrontation. History can recover an
older one, and Send selection to notes can save a passage. Neither tells me
which alternate ending belongs to the scene I’m revising.

Give scenes a **Cuts** area with a link back to their former place. Let me
compare a cut with the current draft, restore it or copy just one passage.
Make its exclusion from export and word counts obvious. Preserve comments
and explain what happens to story references when I move a scene there.

## Seeing the whole book

### Where did the subplot go?

Five cards fit comfortably on the sample corkboard. Even there, a POV name
is clipped and small colored dots carry a lot of meaning. At 120 scenes I
want to find the thirty pages where a promise to the reader goes missing.

- Give the corkboard and outline shared filters for POV, thread, status
  and missing synopsis. Let me see matching scenes in manuscript order
  with gaps shown in chapters or words.
- Offer compact cards, a readable color legend and optional chapter
  synopses. Let me choose which columns to keep on a laptop.
- Show the likely effect of a move before I drop a scene. Moving the
  letter before the audience might reveal Hale’s identity a chapter early.

### Does Mara know this yet?

The timeline, knowledge matrix, thread graph and findings can answer
different parts of that question. A badge saying “2 stale” still leaves me
to work out what changed and whether it matters to this sentence.

From a scene, show what the POV character knows at that point, what the
reader has seen in manuscript order and which passages support each claim.
Distinguish an unknown answer from a contradiction. For an outdated entry,
show the changed passage and offer **Still correct** or **Review**.
Make this useful with a handful of manually entered facts. Keep agent
setup optional and suggestions subject to the writer’s approval.

### Was today’s rewrite a good day?

Cutting 800 words and fixing a plot hole can look like a bad day on a
net-word graph. Let me switch [Progress](../editor/writing-aids.md) to a
revision goal, such as scenes reviewed in a named pass, time spent or
findings resolved. Show words cut separately. Let me hide streaks and
projections while I’m revising.

## Trust and handoff

### Can I get back to the draft I sent?

Automatic Git history is valuable. A long list of commits is a hard place
to find “the draft I sent Jo in April”. A local copy also goes away with
the laptop.

Offer named manuscript snapshots, ideally when exporting, with a comparison
and **Open as a copy**. Separate **Saved on this device** from the date and
location of the last successful backup. Walk a new user through making an
archive and opening it somewhere else. Keep the technical details available
for anyone who wants them.

### What happens when my editor sends the file back?

[DOCX and ODT](../import-export/import.md) can bring a manuscript into
Longhand. Import appends chapters. An editor sending back a marked-up copy
of an existing draft is a different job.

- Before sending, let me choose three chapters or a word limit, preview
  the first and last pages, and see which scenes, contact details and
  comments will go out. Remember separate submission and beta reader
  settings.
- Before importing, flag comments, tracked changes and unsupported objects
  that would be lost. Keep the original file.
- Explore **Compare returned draft** against a named snapshot. Match scenes,
  flag uncertain matches and offer changes as suggestions. Start with one
  edited chapter and a comment anchored to a sentence I’ve since rewritten.

## How to decide what to build

Watch a new writer start with a blank page and another bring a half-written
book. Ask each to draft dialogue, come back the next day, rearrange a
flashback, recover a cut and send a sample. Repeat the planning tasks on a
full-length novel. Record where they leave the page, reach for the manual,
lose their place or hesitate to trust a save. Use those observations to
choose the next milestone.
