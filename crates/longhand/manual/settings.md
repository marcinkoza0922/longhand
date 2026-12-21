# Settings

**Settings** ({workspace::OpenSettings}, or **Open settings** in the
command palette) are your own settings: how Longhand looks and behaves for
you, in every novel. They open as a page in the editor area, like this
manual, and reopen at the page you left them on. On the welcome screen they
take the place of the welcome screen until you press **Back** or Escape.

A novel's own settings, which travel with it (its title, dictionary,
goals), are kept apart from yours, in the novel's `longhand.toml`: see
[Project settings](#project-settings).

## The page

The search field is on top, the pages on the left (Appearance, Editor,
Keyboard, Key bindings, Startup, [Agents](agents.md#tools-and-settings), Export, Images), and the selected page's
settings on the right, in groups. **Key bindings** is a page of its own:
every command and its keys, to change; see
[Changing keys](keyboard.md#changing-keys). Each setting is a row: its name, what it does, a link to
the section of this manual that explains it, and its control: a switch, a
choice, a number, a line of text, a list (one item per line), or a key.

Changes apply at once and are saved at once; there is no Save button. A
number is saved when you press Enter or leave its field, and one out of
range is refused, with the range. A choice, a theme or a font is a
drop-down list. The theme and font lists have a search field at the top, so
you can type to narrow them; moving through them with the arrow keys shows
each theme or font as you go, and Escape puts back the one you had.

A setting you've changed from its default is marked **Changed**, with a
**Reset** button that puts the default back. Hovering over a setting's name
shows where it is kept: the file and the key, such as `config.toml:
prose.size`.

## Searching settings

Type in the search field and the page gives way to the matching settings
from every page, best first, each with its page. You can search by a
setting's name, its page or group, its key, or by words that mean the
same: *leading* finds Line height, *smart quotes* finds Autocorrect,
*typeface* finds Prose font. Clearing the field brings the page back.

A search also says how many commands it matches on the Key bindings page
("2 commands in Key bindings: Checkpoint…, …"); click that line to see them
there, with their keys.

When nothing matches, Enter (or the button under the field) searches this
manual for what you typed instead. On the welcome screen, the manual (from
a search or a setting's link) shows in place of Settings, and its **Back to
Settings** button or Escape brings them back.

## Keys in Settings

The search field has the keyboard when Settings open. Down moves into the
results; Up and Down move from setting to setting; Tab moves through a
setting's controls. Enter on a setting works its control: it flips a
switch, opens a drop-down list, or goes into a field. In a field, Escape
goes back to the setting; in a drop-down list, Enter chooses and Escape
closes it, and either way the keyboard goes back to the setting. Escape clears the search, and pressed again goes back to
what you had open before.

The **Leader key** waits for a key: Enter on it (or a click) and press the
key you want, with any modifiers. Escape leaves it as it was.

## Startup

Choose **Startup › Startup view** to set how projects open. **Resume**
reopens your last document with the cursor where you left it. This is
the default. You can also choose **Progress**, **Timeline**, **Findings**,
[**Corkboard**](planning.md#the-corkboard), [**Outline**](planning.md#the-outline)
or **Nothing**.

To override the default for one project, open **Project settings › Novel ›
Startup view**. Choose **My default** to follow your setting again.
If a project has its own view, click the message in Settings, such as
“This novel uses Progress”, to change it.

When you create a novel with **Start writing…**, Longhand opens the first
document for that visit. Your Startup setting applies when you open the novel
again.

Under **Startup › When Longhand starts**, choose **Welcome screen** (the
default) or **Last project**. This applies when you start Longhand
without opening a specific project.

## When the settings file has a mistake

Your settings are kept in `~/.config/longhand/config.toml`, which you can
also edit in a text editor: Longhand notices when it changes and follows
it. If the file has a mistake (a misspelled key, a value it doesn't take),
the top of Settings says what and where, and the settings can't be changed
until it's fixed, so nothing you typed in the file is lost. Longhand keeps
using what it had before.

Fix the file in your text editor, or press **Start over**: the file is
renamed `config.toml.broken`, for you to look at later, and Longhand starts
again from the defaults.

Every key and where it is in Settings is listed in
[Configuration](configuration.md#configtoml).

## Project settings
<!-- keywords: novel settings, book settings, longhand.toml, title, author -->

**Project settings** ({workspace::OpenNovelSettings}, **File › Project Settings…**, or the gear beside the novel's title, at the top of the
binder; clicking the title opens them too) are this novel's own
settings. Longhand keeps Codex schemas in `codex/types/` and other project
settings in `longhand.toml`. They travel with the book, are committed
with it, and apply whoever opens it.
**Version control settings…** opens them at the Version control page.

They open in a dialog over the window, laid out as Settings are: the
search field on top, the pages on the left, the rows on the right, with
the same controls, **Reset** buttons, manual links and keys. A search that
also matches your own settings says so under the results ("2 matches in
Settings"); click it to search there instead, and Settings do the same the
other way. Escape clears the search, then closes the dialog; so does
**Close**.

In a [series](structure.md#writing-a-series), use the selector beside **Byline, cover, goals and templates** to edit project defaults or just one book. When a book is selected, blank fields inherit project values. Reset a value to restore that default. The other settings still apply to the whole project.

The pages:

- **Novel** sets the title, author and startup view.
- **Structure** covers the levels above the scene, such as parts and chapters:
  their names, which are required, which are in the book, and presets. A
  change that moves or removes something asks first. See
  [Levels](structure.md#levels).
- [Schemas](structure.md#planning-fields) defines fields on scenes, manuscript
  levels and [Codex types](codex.md#the-type-editor). Choose a type to edit
  its details and groups or create a new type.
- [Templates](structure.md#templates) sets chapter headings and breaks
  between scenes. Each book can offer its own choices.
- **Language**: the dialect, the dictionary (the words **Add word to
  dictionary** adds), and the grammar rules: every rule the checker knows,
  with a switch, what it looks for, and whether it is on by default (some
  are off because they misfire on fiction). See
  [Spelling and grammar](annotations.md#spelling-and-grammar).
- **Goals** sets the same four values as [Progress](goals.md#project-goals).
  **Manuscript target**, **Deadline**, **Daily goal** and **Session goal**
  are all optional. Leave a book’s goal blank to use the project default.
- **Export** sets the byline, scene break, minimum scene status and EPUB
  cover. See [Export settings](export.md#export-settings).
- **Version control** sets the remote, automatic pushes, size limits
  and file size exceptions. See
  [Remotes and pushing](files.md#remotes-and-pushing).
- **Images** controls how research images are saved. **My default** uses
  your setting. **Ask me** prompts you each time. Choose **Original** to
  keep the format or **Full size** to keep the dimensions.
  See [Adding research](files.md#adding-research).
- **Timeline**: the default calendar. See
  [The default calendar](story.md#the-default-calendar).

Fields, type details and templates have their own save and cancel buttons.
Other settings apply at once. **Reset** and [History](files.md#history)
undo a change. If an agent or a text editor changes `longhand.toml` while
the dialog is open, the dialog shows the new values.

If `longhand.toml` has a mistake, the top of the dialog says what, and the
settings can't be changed until it is fixed. There is no Start over: the
file holds the novel's id and title. Fix it in a text editor, or press
**Restore from History**, which brings back the last committed version
that reads.
