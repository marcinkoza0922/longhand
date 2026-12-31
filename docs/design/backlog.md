# Post-release ideas

These ideas still need design. They can wait until after the
[first desktop release](roadmap.md). Move agreed work into the
[milestone plan](README.md#planned-milestones) when scheduled.

## Make more use of the Codex

**Indexes and glossaries.** Start with a glossary the writer can preview
and edit before export. Let them choose entries and public descriptions
without exposing private notes or spoilers. Build an occurrence index
from confirmed links, including aliases. Jump to the passage in Longhand,
link to sections in digital editions and resolve print page numbers against
the final layout. Distinguish mentions from appearances.

**Maps.** Add Map as a top-level Codex type. A map would place Locations
in space as a Calendar places Events in time. Start with an imported image,
pins linked to Locations and routes between them. Keep those links when a
Location changes name. Explore drawing cities, mountains and streets only
after trying the annotation workflow.

## Connect Notes and Research

Build on [Notes and Research](improvements/notes-and-research/README.md)
and its [related items](improvements/notes-and-research/related.md).

- **Diagrams and flowcharts.** Offer simple shapes, labels and connectors
  with SVG output in either section. Let a shape open an actual chapter,
  Codex entry or fact. Keep a readable label if the target disappears.
  Try the same linking and selection controls for map pins.
- **Notebooks.** Arrange a recording, a photograph, a diagram and text
  as one document while keeping the original files independently usable.
  Decide how edits, reordering, missing files and sharing a notebook work.
- **Wikipedia and news articles.** When adding a page, offer a preview of
  structured text with headings, quotations, source URL and attribution.
  Preserve [Wikipedia revisions](improvements/notes-and-research/wikipedia.md)
  and section links. Start with pasted content so saving an article can
  work independently of an embedded browser.
- **Web view.** Explore opening a live page in a pane using the operating
  system's web view. Keep the external browser option. Decide how to
  handle cookies, permissions and downloads, and isolate web content from
  project files and agent tools.

## Ask questions about the draft

**Reports.** Give Reports its own section in the Notes tab alongside
Notes and Research. A writer might ask, “In chapters where Bob and Alice
both appear, how many times does Bob explain how Mana Stars work to Alice?”

Start with a Markdown report that states what counted, groups the answers
by chapter and links each result to the supporting passage. Include the
draft version so the writer knows when to rerun it. An agent can interpret
the prose while Longhand supplies project data through MCP and displays
the result. Try the existing [datasets](improvements/datasets.md) and
[composable graphics](improvements/composable-graphics.md) for charts.
Allow other graphs as static images with the underlying data alongside.
Keep reports readable without the agent or executable code.

**In-app agent chat.** Keep launching external harnesses in the project
folder. Explore a chat pane where writers bring their own API key. Show
which material will leave the device, keep keys out of the project and
use the existing [agent review rules](agents/README.md). Reports can
start with an external agent before this pane exists.

## Reach more writers

- **Localization.** Separate interface and manual translation from spelling
  and grammar support. Try one additional language across a complete
  workflow, including shortcuts, plural forms and longer labels.
- **Illustrated manual.** Add screenshots for orientation and short WebM
  clips for interactions that are hard to describe. Keep written steps
  available offline. Check the effect on download size before bundling clips.
- **Website.** Refresh the visual design around real examples from
  *Harbour*. Reuse the manual's images and clips to show a writing session
  and make tested downloads easy to find.

## Revisit only if there is demand

Paid features are outside the current plan. If Longhand attracts a regular
audience, ask whether writers would pay for cloud backups, low-cost hosted
agents or access to a community forum. Assess ongoing storage, inference,
privacy, support and moderation costs before committing to any service.
