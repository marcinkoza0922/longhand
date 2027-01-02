# Notes
<!-- keywords: ideas, scratch, brainstorm, outline, jot, memo, research, folders -->

Notes are for whatever fits nowhere else: ideas, outlines, cut passages, questions for later. You organise them as you like, in folders to any depth. Nothing in the story depends on them: they stay out of manuscript word counts and exports, and agents are told that they aren't canon.

Notes and Research both hold pages, folders and files. Choose **File › New Document…** or **File › New Folder…** with a folder or page focused to create a Markdown page or folder there. Use **File › Import › Web Bookmark…** to save a web address with notes. Select **Research** under **Search in** to find pages there. To replace text in Research, select it again after opening Replace. Moving a page to Notes makes it available to agent search.

## Related items
<!-- keywords: Relate, connections, map, interview, references -->

Choose **Edit → Link Note or Research…** from a scene or Codex entry, then search for a page or file in Notes or Research. You can also start from the page or file and choose a scene or entry. The link applies to the entire scene or entry, even when you select a passage.

When the two items are open side by side, press Enter to choose **Other pane** at the top of the list. If the file has saved details, choose **Whole item** or pick an image observation, PDF annotation, named view or recording observation. The selected detail appears first. Bookmarks and transcript cues link as whole items.

The first link upgrades the project to format 16. Older versions cannot open it. If you're upgrading from before format 14, back up reference files first. New snapshots and pushes leave out the original files. A project archive can include them.

In a scene, open **Details → Related Material** in the inspector. For a Codex entry, open **Related Material** above **Mentioned in**. Click a link to open it in the other pane. If it opens a saved detail, its caption briefly highlights. To disconnect the two, right-click the link and choose **Remove link**. Both items stay in the project.

In a note or research item, open **Related** to see the scenes and Codex entries that link to it. On either side, choose **Edit → Related notes or research…** to open or remove a link with the keyboard. Select a row and press Enter. After opening a link, press F6 to return.

Splitting keeps links on the first scene. Merging brings both sets together. If an item or detail goes missing, restore it with the same ID or link a replacement and remove the old link. A different edition can show the saved text without jumping to a position.


## Web links
<!-- keywords: URL, browser, hyperlink, Markdown -->

In Notes or Research, hold Ctrl (Command on Mac) and click an underlined web address or Markdown link to open it in your default browser. A normal click places the cursor.

Use a complete HTTP or HTTPS address without a username or password. Longhand leaves malformed addresses, including incomplete percent escapes, as ordinary text. Both the address and its browser-encoded form must fit in 8,192 bytes.

Right-click the link or place the cursor in it and press Shift+F10. Choose **Open in browser**, **Copy link address** or **Edit link address**. Edit selects the address so you can type over it. For a Markdown reference, changing the definition updates every link that uses it.

## Bookmarks and saved excerpts
<!-- keywords: Add web page, quotation, source, observations -->

In Notes or Research, choose **+** beside a folder or section, then **Add web page…**. Enter the web address and title. You can add the author, publication and date you visited, and paste a passage into **Saved excerpt**. Choose **Save**. Longhand keeps the excerpt in the project without downloading the site.

Write under **Notes**. The bookmark card grows as you type. When it fills the pane, scroll within your notes.

**Open in browser** returns to the source. **Copy address** keeps the spelling you entered. Use **Edit source…** to change the address, details or quotation. Longhand saves the previous version in History first. If that fails, your changes stay in the dialog for you to retry. Rename the page in the binder to change its title.

Project search and replacement cover the title and observations. The source and excerpt live in a comment on the first line of the Markdown file. If that line is damaged, edit the raw text or open a previous version in History and copy the intact line. Project search skips the body until you repair and reopen the page.

## YouTube moments
<!-- keywords: timestamps, share links, video, YouTube -->

Choose **Add web page…** and save a YouTube video or share link. On the page choose **Edit moments…**. Enter one time per line, with a space before an optional label.

```text
0:12 First bell
1:04:20 Boat leaves the harbour
```

You can also enter seconds or paste a timed link to the same video at the start of a line. Longhand keeps the time and label. It can't read the playhead in your browser.

Choose **Save** or press Ctrl+Enter to replace the list. Escape cancels. Keep up to 100 different times. Choose a time to open it in your browser. **Open in browser** always opens the original address. Clear the list and save before changing to a different video.

## Wikipedia revisions
<!-- keywords: permanent link, oldid, attribution, section -->

Save the article with **Add web page…**. Include the section in the address to return to it. Choose **Set revision…** and paste a permanent link from Wikipedia with the article title and `oldid`. Choose **Save**, then **Open revision** to check it in the browser. Longhand checks the title and language edition locally. Only Wikipedia can confirm the revision. A section on the permanent link takes precedence.

Before changing articles, choose **Set revision…**, clear the permanent link and save. If you filed a permanent link as the original address, use **Open in browser** to revisit that revision and **Edit source…** to change it.

List contributors under **Author**, the edition and license under **Publication**, and when you read it under **Date accessed**. Keep quoted text in **Saved excerpt** and describe your changes in **Notes**.

Both kinds of bookmark keep their details and your text offline. Longhand sends a link to your browser only when you open it. It doesn't download articles or videos. Older versions of Longhand may show the raw bookmark comment when you save moments or a revision.

## Attachments
<!-- keywords: reference, recording, linked files -->

Open a page and choose **Attach file…** from the command palette. Choose **Choose from project…** to use a file already in either section, or **Add files…** to bring in files from disk. A file can belong to several pages.

Choose **Show attachments** to reopen the inspector. Select a file to open it beside the page, or choose **Open here**. **Remove attachment** removes the association from this page. The file stays in the binder. If a file is unavailable, **Locate…** reconnects it for every page that uses it.

If a different file takes a missing attachment’s place, the attachment stays unavailable.
Press **Ctrl+Z** in the binder to undo **Remove attachment**, even for a missing file.

Before moving a page to the Codex, remove its attachments. Moving a page between folders keeps its attachments in their own locations.

## Quick notes
<!-- keywords: inbox, capture, save selection, cut passage, ideas -->

Choose **Edit › Quick Note…** ({workspace::QuickNote}) to jot something down without leaving the page, even in focus mode. Enter starts a new line. Press `Ctrl+Enter` to save or Escape to leave the draft for the next time you open Quick note in this project. Save the draft before closing the project.

Each entry goes at the end of **Inbox** (`notes/Inbox.md`), under the date and the open scene's title. Longhand creates the note the first time you save. You can edit it like any other note.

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

**New note…** always starts at the top of Notes. **New page…** and **New folder…** use the selected folder or the parent of the selected file in Notes or Research. The File menu asks for a destination when the current item cannot receive the new page or folder. Folders are listed first, then notes, both by name.

Drop a note on the middle of another note to preview **Prepend** and **Append**, or choose **Create folder** to keep both notes separate. Right-click a folder containing only notes and choose **Consolidate folder…** to combine them in binder order into one Markdown note. Longhand includes the full text of each note, including any fields. Press **Ctrl+Z** in the binder to undo the entire change.

The commands are in the menu you get by right-clicking a row of Notes, and in the [command palette](keyboard.md#the-command-palette).

**Deleting** asks first and commits a snapshot, so you can get the note back from the [history](files.md#history). Deleting a folder deletes everything in it; the question says how much that is, files the binder doesn't list included. Longhand lists project references that History cannot recover and asks before deleting them. Linked originals stay in place. Other ignored or oversized files block deletion.

## Writing in a note

**Previous document** and **Next document** open notes at the top in
binder order, including notes inside collapsed folders. Open a note from
the binder to resume where you left off. On a note with fields, use the
buttons in the header to scroll the whole note, even while editing a field.
In a narrow pane, open **Document navigation** in the header.

A note opens in the same editor as a scene, with [spelling and grammar](annotations.md#spelling-and-grammar), find and history. Names of Codex entries are linked, so you can open them from the note. That doesn't count as a mention: an entry's "Mentioned in" lists only scenes.

[Find in Project](writing.md#find-and-replace-in-the-project) searches notes when its scope is **Everything**, and **Go to anything…** ({picker::Everything}) lists them with their folder.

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
