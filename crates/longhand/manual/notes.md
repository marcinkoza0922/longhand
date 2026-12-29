# Notes
<!-- keywords: ideas, scratch, brainstorm, outline, jot, memo, research, folders -->

Notes are for whatever fits nowhere else: ideas, outlines, cut passages, questions for later. You organise them as you like, in folders to any depth. Nothing in the story depends on them: they aren't linked, counted or exported, and agents are told that they aren't canon.

Notes and Research both hold pages, folders and files. Use **New research page…** to start Research, or choose **+** on either section and select **New page…**. Select **Research** under **Search in** to find pages there. To replace text in Research, select it again after opening Replace. Moving a page to Notes makes it available to agent search.

On a Markdown page, you can write a web address like `https://example.test/harbor` or give it a label with `[Harbor map](https://example.test/harbor)`. To reuse the address, write `[Harbor map][map]` and put `[map]: https://example.test/harbor` on its own line. On a plain text page, the brackets stay visible.

## Web reference pages
<!-- keywords: bookmark, source, URL, observations, offline -->

Choose **File › Add web page…** or open **Command palette** ({picker::Commands}), type “bookmark” and press Enter on **Add web page…**. The picker starts at your current folder, or Notes outside Notes and Research. Type “Research” and press Enter to save there even when Research is hidden. You can also pick a nested folder with the arrow keys.

In the binder, choose **+** or right-click a Notes or Research root or folder and choose **Add web page…** beside **New page…**. Right-click a page or reference file to start in its parent folder. Press Enter to accept the suggested folder or pick another. The new page opens in the pane that led when you started.

Type `https://example.test/harbor` in **Web address**, press Tab and enter `Harbor map` in **Title**. Under **Source details**, you can leave **Author**, **Publication** and **Access date** blank. Enter a date as `2024-02-29`. Press Enter or choose **Create** to start writing observations. Escape or **Cancel** closes the form.

Copy one plain-text web address. Right-click a Notes or Research folder or section heading and choose **Paste web address…**, or select it in the binder tree and press {workspace::PasteWebAddress}. Check **Web address**, type a **Title** and choose **Create**. If the clipboard contains anything else, enter the address yourself. Longhand reads the clipboard for this shortcut only when you ask to paste. Check for private information in the query string before saving.

If the name is reserved or already taken, even with different capital letters, change **Title** and try again. To choose another folder, copy your entries before cancelling and reopen **Add web page…**. If the filter hides the saved page, choose **Reveal** to clear the filter and select it. If the page failed to open, find the saved path in the binder and press Enter on the page.

The address you type and the browser URL after encoding must each fit in 8,192 UTF-8 bytes. A character like “é” takes two bytes in the address and six in the browser URL. Use **Rename…** to change the title later.

A bookmark in Notes or Research is a local Markdown page. Its filename gives it its title. You can keep several pages with different titles for the same address.

Click the page in the binder or press Enter on its name to write observations. Above the editor, choose **Open in browser…** or click the host in a narrow pane. Check the host and scroll through the selectable **Browser address** and **Original address** when the spelling differs. Choose **Open in browser** or press Enter to send the reviewed address to the default handler. Longhand gets no confirmation of delivery or page load. Press Escape or choose **Cancel** to close the review.

Choose **Copy web address** in the review or under **More** to copy the supplied address as plain text, even offline. **More** also offers **Open in browser…**. If nothing opens, paste the address into your browser later. These actions use the bookmark source even when the cursor is on a different [web address](#web-addresses) in your observations.

Choose **More › Edit source…** or **Edit › Edit source…**. From the keyboard, press {picker::Commands}, type “edit source” and press Enter. Replace the address or press Tab to reach **Author**, **Publication** and **Access date**. Clear any optional field to remove it. Saved excerpts keep their original addresses and source details.

Press Enter or choose **Save**. Longhand saves pending observations and saves the previous page in [History](files.md#history) before changing the source. If History fails, the original source stays in place. Check History and choose **Save** again with your entries still in the dialog. Escape cancels. Saving unchanged details creates no revision.

To keep your draft in view, select the bookmark in **Go to anything…** and press {picker::PickToSide}. Click either pane to work there. Each keeps its own cursor and navigation history. [Focus mode](appearance.md#focus-mode) hides the source row while you write.

Use **Find** on this page or **Find in Project** to search the title,
observations, current source, and each excerpt’s text, web address, author,
publication and access date. Choose a match to see the saved details in
the inspector. Even identical quotations have separate results. Replace
can rename the page and edit observations. To change the current source,
use **Edit source…**. Saved excerpts keep their original details.

Try this offline with a bookmark for `https://example.test/harbor#map`.
Press {picker::Commands}, type “add excerpt” and press Enter. Type
“High tide at noon” and press Ctrl+Enter. Press Escape twice and repeat
to save the same passage again. Choose **Edit › Edit source…**, replace
the address with `https://example.test/port` and save. Add a third excerpt.

Press {workspace::FindInProject}. Under **Search in**, select the section
where you saved the bookmark. Press {search::CycleScope} to cycle through
the sections until **Notes** or **Research** is selected. Type “High tide”
and press Enter.
Use Down to reach **Excerpt 2** and press Enter to read the passage.
On the page, use **Edit › Find** to search for “harbor#map”. Choose
**Excerpt 2 · Web address** to highlight the earlier address. Escape
returns to your observations.

Format, search and edit observations as on any Markdown page. Undo applies to your writing. The saved source and excerpts stay outside the editor. You can read and edit the local text offline. Longhand saves the address without visiting the site, looking up a title or downloading a copy.

Press {picker::Commands}, type “add excerpt” and press Enter. You can also choose **More › Add excerpt…** or **Edit › Add excerpt…**. Check the source and type or paste plain text into **Excerpt \***. Press Enter for a new line. Choose **Save** or press Ctrl+Enter to open the new quotation in the inspector. Escape cancels.

Each save keeps a local snapshot of the passage and its source details, even offline. To correct a quotation, capture it again. Each capture gets its own entry, even for identical text. Edit your observations separately in the page.

Keep the passage within 64 KiB of UTF-8 text. The source and all excerpts together must fit in 1 MiB after escaping quotes, line breaks and other special characters. If you reach a limit, shorten the passage or copy it to another bookmark. If a save fails, check the file and retry with the text still in the dialog. If Longhand could not verify a save, copy your text, reopen the page and check **Show excerpts** before adding it again.

Choose **More › Show excerpts**, **Edit › Show excerpts** or search for “quote” in the command palette. The inspector lists saved passages in capture order with the host of each source. Click a quotation or select it with Up or Down and press Enter.

Scroll through the full passage and select text in the quotation or the saved address. Links and Markdown in a quotation appear as plain text. The address and any author, publication and access date come from the time you saved that passage, even if you later changed the page source.

From the passage, press Tab twice to reach **Copy excerpt**. Press Enter to copy the full passage as plain text. Tab again for **Copy web address** and once more for **Open in browser…**. These use the excerpt’s saved address. The page controls use the current source. For a link in your observations, use the link’s own menu.

Press Tab once more for **Delete excerpt…**, or choose it from **Edit** with the passage open. Check the preview and saved address. **Cancel** has focus. Press Escape or Enter to keep the excerpt. Press Tab then Enter to choose **Delete excerpt** and remove just that capture, even if another passage has identical wording. The inspector selects the next excerpt, or the previous one if you deleted the last. With none left, focus returns to your observations.

Longhand saves your observations and checks the complete previous page in [History](files.md#history) first. If the checkpoint fails, fix the problem and retry in the dialog. If the page changed or Longhand couldn’t verify the save, copy any unsaved observations, reload and check **Show excerpts** before trying again.

Check the host and address before choosing **Open in browser**. The address includes any timestamp and fragment such as `#map`. A changed site may show a different passage. Longhand sends the address to the default handler and receives no confirmation. If nothing opens, copy the address and paste it into a browser later. If copying fails, select the text and press Ctrl+C. Clipboard history may retain private passages and addresses.

Choose **More** beside the page title for **Attach file…**, **Show in folder** and the file path and size. When the page has attachments, **Show attachments** opens the inspector. You can keep the inspector hidden while writing.

Move a bookmark or its folder between Notes and Research to keep the page and attachments together. To recover earlier source details or excerpts, use [History](files.md#history). Restoring also replaces your observations and keeps the attachments you have now.

To use a template, move observations to the Codex or combine them with another page, copy the observations into a **New page…** first. If the web reference block is damaged, copy only the text below its closing fence. Repair the block by hand, save and reopen the page.

Longhand disables **Choose note template…**, **Move to Codex…**, **Prepend**, **Append** and **Consolidate folder…** for bookmarks and pages with a damaged web reference block. To group pages, drop one on the middle of the other and choose **Create folder**. Each page keeps its own text and attachments.

## Attachments
<!-- keywords: reference, recording, linked files -->

Open a page and choose **Attach file…** from the command palette. Choose **Choose from project…** to use a file already in either section, or **Add files…** to bring in files from disk. A file can belong to several pages.

Bookmarks can hold attachments in either section. Choose a reference file to attach. To keep two pages together, put them in the same folder.

Choose **Show attachments** to reopen the inspector. Select a file to open it beside the page, or choose **Open here**. **Remove attachment** removes the association from this page. The file stays in the binder. If a file is unavailable, **Locate…** reconnects it for every page that uses it.

Before moving a page to the Codex, remove its attachments. Moving a page between folders keeps its attachments in their own locations.

## Quick notes
<!-- keywords: inbox, capture, save selection, cut passage, ideas -->

Choose **Edit › Quick Note…** ({workspace::QuickNote}) to jot something down without leaving the page, even in focus mode. Enter starts a new line. Press `Ctrl+Enter` to save or Escape to leave the draft for the next time you open Quick note in this project. Save the draft before closing the project.

Each entry goes at the end of **Inbox** (`notes/Inbox.md`), under the date and the open scene's title. Longhand creates the note the first time you save. If Inbox is a bookmark, **Quick Note…**, **Send selection to notes** and **Next time…** append to its observations and preserve the source details and saved excerpts.

To keep a passage, select it and choose **Send selection to notes** in the right-click menu or **Edit**. This copies it straight to Inbox. The original stays selected, so you can delete it if you want to cut it.

## Reminder
<!-- keywords: next time, tomorrow, return, bookmark, where I left off -->

Before you stop writing, put the cursor where you want to pick up. Choose **Edit › Reminder › Leave a Reminder…** ({workspace::NextTime}). Write a line such as “Give Mara a reason to open the letter” and press Enter.

A reminder marker stays at that point in the scene until you dismiss it, and a colored **Reminder** badge stays visible in the bottom bar. When you reopen the project, Longhand opens straight to the reminder and shows it in a read-only window: **Close** hides the window while keeping the reminder active, and **Dismiss** clears it from the scene. **Jump to** returns to the passage, and clicking the reminder lets you edit it or save it at a new position. Each time you save a reminder, a copy goes to the Inbox. Editing the Inbox leaves the reminder alone.

If the passage disappears, save the reminder again at the right place. For discarded prose you might want back, see [Scene cuts](revision.md#scene-cuts).

## Making and arranging notes
<!-- keywords: new note, new folder, create, move, rename, organize, delete -->

| To | Do |
|---|---|
| Make a note | **New note…**, and type its name. It opens, ready to write in |
| Make a folder | **New folder…** in the binder menu or **New Notes or Research folder…** in the command palette |
| Rename a note or folder | **Rename…** ({workspace::RenameItem}) |
| Move a note or folder | [Drag it](structure.md#dragging) onto a folder, or **Move to folder…** ({workspace::MoveTo}), which can also make the folder |
| Delete a note or folder | **Delete…** ({workspace::DeleteItem}) |

**New note…** always starts at the top of Notes. **New page…** and **New folder…** use the selected folder or the parent of the selected file in Notes or Research. Elsewhere they default to Notes. Folders are listed first, then notes, both by name.

Drop a note on the middle of another note to preview **Prepend** and **Append**, or choose **Create folder** to keep both notes separate. Right-click a folder containing only notes and choose **Consolidate folder…** to combine them in binder order into one Markdown note. Longhand includes the full text of each note, including any fields. Press **Ctrl+Z** in the binder to undo the entire change.

The commands are in the menu you get by right-clicking a row of Notes, and in the [command palette](keyboard.md#the-command-palette).

Each web excerpt is a local copy of the passage and the source details
at the time you saved it. Changing the page’s address or attribution
leaves earlier excerpts with their original details. Use **Undo** for
observations. To recover a previous source or a deleted excerpt, use
[History](files.md#history) to recover the whole page, including the
observations from that version.

**Deleting** asks first and commits a snapshot, so you can get the note back from the [history](files.md#history). Deleting a folder deletes everything in it; the question says how much that is, files the binder doesn't list included. Longhand lists project references that History cannot recover and asks before deleting them. Linked originals stay in place. Other ignored or oversized files block deletion.

## Writing in a note

**Previous document** and **Next document** open notes at the top in
binder order, including notes inside collapsed folders. Open a note from
the binder to resume where you left off. On a note with fields, use the
buttons in the header to scroll the whole note, even while editing a field.
In a narrow pane, open **Document navigation** in the header.

A note opens in the same editor as a scene, with [spelling and grammar](annotations.md#spelling-and-grammar), find and history. Names of Codex entries are linked, so you can open them from the note. That doesn't count as a mention: an entry's "Mentioned in" lists only scenes.

[Find in Project](writing.md#find-and-replace-in-the-project) searches notes when its scope is **Everything**, and **Go to anything…** ({picker::Everything}) lists them with their folder.

## Web addresses
<!-- keywords: edit URL, change destination, hyperlink, web link, HTTP, HTTPS -->

In Notes and Research, Longhand underlines web addresses in editable page
bodies, including the body of a note with fields. Edit the text as usual.
Fields, filenames and reference files have no web underlines.

Use a full HTTP or HTTPS address like `https://example.org/port` or
`<https://example.org/port>`. In `[Harbor](https://example.org/port)`
the underline goes under Harbor. With an empty label it goes under the
address. Markdown references such as `[Harbor][map]`, `[map][]` and
`[map]` need a matching definition like `[map]: https://example.org/port`.
Unresolved labels stay plain text even when they contain a URL.
After a word and a colon, leave a space or use parentheses, as in
`See: (https://example.org/port)`. Addresses inside another address,
such as `view-source:https://example.org/port`, stay plain text.

Text pages (`.txt`) recognize the same forms and keep every character
visible. In Markdown, bare addresses in code and HTML are skipped.
The address you write and the browser URL after percent encoding must
each fit within 8,192 UTF-8 bytes.

Use **View › Marks › Entry Links** to show or hide these underlines
alongside Codex links. **Hide All Marks** hides both.

Put the cursor in a link, even on its label or just after the link.
You can also select text entirely inside one link. Right-click the link
or press **Show context menu** ({scene_editor::ShowContextMenu}) and choose
**Open in browser…**, **Copy web address** or **Edit web address…**. Find all three under
**Edit › Web Links** or search for “URL” in the command palette.
All three work with marks hidden.

Check the host and the full **Browser address** before choosing
**Open in browser**. International hostnames appear in ASCII. You can
select text in the address and scroll through long paths. If the spelling
differs, the dialog also shows **Original address**.

Longhand sends the reviewed address to your system’s default handler
only when you confirm. It never fetches page titles. The system gives
Longhand no confirmation that the browser received the address or loaded
the page. If you’re offline or nothing opens, choose **Copy web address**
in the dialog or on the link and paste it into a browser later.

The clipboard gets just the address in its original spelling, including
any private query parameters. Use **Copy** to copy selected text instead.

## Change one web address
<!-- keywords: edit link, change URL, Markdown reference, destination -->

Write `[Map][port] and [Tides][port]`, leave a blank line and add
`[port]: https://example.test/harbor "Port guide"`. Put the cursor in
“Map”, press Menu or Shift+F10 and choose **Edit web address…**.
Replace the address in **Web address** with `https://example.test/map`
and press Enter to save. The first link becomes
`[Map](https://example.test/map "Port guide")`. Tides still uses the
original definition. The cursor moves past the edited link.

**Undo** restores the reference in one step. Try again with another
address. **Cancel** or Escape leaves the page alone. If the address
would be ambiguous in the surrounding text, copy it from the field,
cancel and edit the text directly. For a bare address ending in a
period, use angle brackets to include the period in the link.

## Notes with fields
<!-- keywords: template, character note, form, draft character -->

**New note from template…** makes a note with the fields of one of the Codex's [types](codex.md#types), such as a character's, in a form above the text. Use it for someone who may never make it into the book.

It looks like a Codex entry but isn't one: the header says "Note · Character fields", its name and aliases aren't linked in the manuscript, and nothing can refer to it.

**Choose note template…** (**Template…** in the binder's menu) gives a note a template, changes it, or takes it away with **No template**. The fields you filled in — including any [time-spanned changes](codex.md#values-that-change-over-story-time) — stay in the file either way and move with the note if you move it to or from the Codex.

## To the Codex and back
<!-- keywords: promote, demote, convert note, make character from note -->

**Move to Codex…** makes a note an entry of the Codex. If the note has a template, it becomes an entry of that type; otherwise you pick one. The note's name becomes the entry's name, and its fields and text are kept.

**Move to Notes…**, on an entry, does the reverse. If scenes or other entries refer to it, Longhand says how many and asks first: those references stay where they are, but point nowhere. Moving the note back to the Codex restores them, as long as no other entry has taken its ID.

Each move is a commit of its own, after a snapshot of what was there.

## Notes on disk
<!-- keywords: files, markdown, txt, obsidian, file manager -->

Pages are Markdown (`.md`) and text (`.txt`) files under `notes/` or `research/`. Save pages as UTF-8 text without NUL characters. Longhand skips hidden files and symbolic links. Use the binder to move files with attachments so their identities follow them. Longhand [picks up changes](agents.md#when-files-change-outside-longhand) made in other editors.

A note's name is its file's name, so it can't contain characters that some systems refuse in one, such as `/`, `?` or `:`. If the name is taken, the new file gets a number. `.txt` files show punctuation literally.

A note needs nothing but its text. One with a template says so at the top:

```markdown
---
template: character
aliases: [the ferryman]
---

Maybe Tobin's father? Decide before Part Two.
```

Front matter without a `template`, from another program for example, is shown as part of the text, and Longhand never rewrites it. If `template` names a type that doesn't exist, the fields are shown but can't be edited.

### Web references on disk
<!-- keywords: bookmark, source, excerpt, observations, repair -->

A Markdown page in Notes or Research can start with a `longhand-web-v1`
fence. The first line inside holds the source. Each later line holds a
quotation and the source saved with it. Write your observations below
the closing fence. Editing those observations leaves the block intact.

````markdown
```longhand-web-v1
{"url":"https://example.test/harbor","publication":"Port News"}
{"id":"12345678-abcd-4abc-8def-123456789abc","text":"The tide turns at noon.","url":"https://example.test/harbor","publication":"Port News"}
```
Could the ferry leave before lunch?
````

Each JSON object needs a URL. You can add a single-line `author` or
`publication` and an access date like `"accessed":"2024-02-29"`. Leave
unused fields out. Give each quotation its own lowercase UUID v4 and
write line breaks as `\n`. End the closing fence with a newline.

Keep each quotation within 64 KiB and the whole block within 1 MiB,
including fences and newlines. Each address must fit in 8,192 UTF-8 bytes
both as written and after browser encoding.

Longhand shows only your observations in the editor. If the block is
damaged, you’ll see a file problem and the whole page, including the
fences. Edit the block by hand. Web actions are unavailable during
repair. Save, then reopen the page or choose **Reload from disk** if
offered. A successful repair brings back the observations editor.

You can find words in the damaged block, including quotations and source
details. **Replace** and **Replace all** skip the block through the newline
after the closing fence. If Longhand can’t find that line within 1 MiB,
it skips the rest of the page too. You can still replace words in the
filename and in observations below a complete closing fence.

If the block changed on disk while you were writing, **Keep mine** can’t
overwrite it. Copy your unsaved observations into a separate file outside
Longhand first. Choose **Reload from disk** to discard the local edits
and load the changed page. Check the source before pasting your work back.

Use updated clients. Older versions may expose the block to editing,
replacement and Notes search or treat Research pages as files.
