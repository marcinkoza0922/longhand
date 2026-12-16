# Aesthetics (milestone 22, planned)

The prose should be what stands out. Each of these is checked with `cargo
xtask shot --theme`, in light, dark and high-contrast themes.

## A calmer binder

**Today.** The Manuscript's blue and the Codex's reddish purple are on their
rows and on everything that structures them: parts, chapters, types, groups.
In a real novel most of the binder is colored, and the scenes, in the
ordinary color, stand out least.

**Plan.** The color stays on the two section rows and on icons. Parts,
chapters, types and groups take the ordinary text color, with weight to tell
the levels apart. The theme keys `manuscript` and `codex` stay. This changes
what milestone 15 [decided](../sections/README.md#the-binder), which wanted
the sections to stand apart from Notes: the row, its icon and the line above
Notes still do that.

## A clean page

**Today.** A scene in revision can have linked names, comments, suggestions,
findings, revision marks and spelling underlined or highlighted at once,
with a gutter of icons and ticks on the ruler. Revision marks and findings
can be hidden, one by one; the rest can't.

**Plan.**

- **Clean page**, one command with a key, hides them all, with the gutter's
  icons and the ruler's ticks, and shows them again.
- **View › Marks ▸** has it, and a switch for each kind.
- While it is on, the status bar says **Marks hidden**, and a click shows
  them, so nobody thinks their comments are lost. Hidden marks go on
  following the text, and a revision pass goes on marking.

**To settle.** Whether focus mode turns it on (proposed: yes, with a setting
under `[focus]`).

## The scene's title on the page

**Today.** The page starts with the first line of prose. The title is in the
binder, the inspector and the status bar, and a new scene is a blank sheet.

**Plan.** The title stands at the top of the sheet, with the chapter's above
it in small type, and scrolls away with the text. It can be edited there;
Enter goes to the prose. An "Untitled scene" shows **Title** as a
placeholder, and an empty scene **Start writing…**. It isn't part of the
text or of exports, and its muted color says so. The editor does its own
scrolling, so the title needs space reserved above the first line, from the
hook that makes [spacing](../editor/README.md#gutter-overview-ruler-and-spacing).

**To settle.** Whether focus mode shows it (proposed: no).

## A typeface of its own

**Today.** Prose is set in the first serif found from a short list, so
Longhand looks different on every machine, and can end up in a fallback
nobody chose.

**Plan.** One book typeface comes with the app, in regular, italic, bold and
bold italic, and is the default. Settings lists it first, then **The
system's serif** and every installed font. `[prose] font` still wins. Its
license (it must allow bundling, as the SIL Open Font License does) is kept
beside the files, as for Courier Prime in `crates/longhand-pdf/fonts/`, and
named in About.

**To settle.** Which: Literata, Source Serif 4 and EB Garamond are compared
in the app at the default size, in light and dark. Whether the PDF's book
layout uses it too.

## Tidier headers

**Today.** Rendered's toolbar is four words: "Italic Bold Scene break
Quote". At the default window size the timeline's header cuts its summary to
"8 events ·…".

**Plan.** The toolbar gets icons, with tooltips that name the command and its
key. In the story views' headers the controls give way first (the key hints
go, then the labels), and a summary that still doesn't fit moves to a
tooltip instead of being cut. At the default size, with both side panels
open, nothing in any header is cut off.
