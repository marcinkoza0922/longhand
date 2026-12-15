# Settings

**Settings** ({workspace::OpenSettings}, or **Open settings** in the
command palette) are your own settings: how Longhand looks and behaves for
you, in every novel. They open as a page in the editor area, like this
manual, and reopen at the page you left them on. On the welcome screen they
take the place of the welcome screen until you press **Back** or Escape.

A novel's own settings, which travel with it (its title, dictionary,
goals), are kept apart from yours, in the novel's `longhand.toml`.

## The page

The search field is on top, the pages on the left (Appearance, Editor,
Keyboard, Startup, Export, Images), and the selected page's settings on the
right, in groups. Each setting is a row: its name, what it does, a link to
the section of this manual that explains it, and its control: a switch, a
choice, a number, a line of text, a list (one item per line), or a key.

Changes apply at once and are saved at once; there is no Save button. A
number is saved when you press Enter or leave its field, and one out of
range is refused, with the range. A choice, a theme or a font opens a list
to pick from, which you can type in to narrow; moving through themes or
fonts shows each one as you go, and Escape puts back the one you had.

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

When nothing matches, Enter (or the button under the field) searches this
manual for what you typed instead. On the welcome screen, the manual (from
a search or a setting's link) shows in place of Settings, and its **Back to
Settings** button or Escape brings them back.

## Keys in Settings

The search field has the keyboard when Settings open. Down moves into the
results; Up and Down move from setting to setting; Tab moves through a
setting's controls. Enter on a setting works its control: it flips a
switch, opens a choice, or goes into a field. In a field, Escape goes back
to the setting. Escape clears the search, and pressed again goes back to
what you had open before.

The **Leader key** records a key: Enter on it (or a click) and press the
key you want, with any modifiers. Escape leaves it as it was.

## Startup

**Startup › What opens with a project** chooses what you see when a
project opens: **Where you left off** (the item you had open, with the
cursor where you left it; the default), **Progress**, **The timeline**, or
**Nothing**. A novel can choose its own in its `longhand.toml`
(`[startup] open`, see [Configuration](configuration.md#startup)), which
wins over yours.

**Startup › When Longhand starts** chooses what Longhand does when you
start it without a project to open: **Show the welcome screen**, with your
recent projects (the default), or **Open the last project**.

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
