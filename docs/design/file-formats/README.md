# File formats

Format 14 adds [item records](../improvements/notes-and-research/storage.md#persistent-identity-and-attachments)
for references and ordered page attachments. Device grants live outside the project.

The files of a project, and what the app and agents do with them.

- [Scenes](scenes.md): HTML scene files, their metadata and the editor’s Markdown conventions.
- [Entity sheets](entity-sheets.md): user-defined entity types and the sheets made from them.
- [Timeline](timeline.md): the time model, calendars, events, story and reading order.
- [Knowledge](knowledge.md): one file per fact, each character's state over the story.
- [Threads](threads.md): plotlines and subplots, and the thread graph they make.
- [Story records in the app](story-records.md): events, threads, knowledge, staleness and ids as built (milestone 6).
- [Calendars and times in the app](calendars-and-times.md): calendar files, the tick line, the time format and how times display (milestone 6).
- [Structured world data](world-data.md): units and quantities, polities, geography, vehicles, species, inventories, routes and travel-time floors.
- [Review records](../improvements/unified-review/records.md) covers issues, entry feedback, suggestions and decisions.
- [Annotations](annotations.md): comments, suggestions and links stored beside a scene, and re-anchoring.
- [Provenance](provenance.md): who wrote a record, what agents may do with it, and staleness.

## Web references in pages

An editable Markdown page in Notes or Research can begin at byte zero with
the exact line ``` ```longhand-web-v1 ```. Write one JSON object per line,
then a line of exactly three backticks. Its terminating newline ends the
header. The remaining Markdown holds the writer’s observations. New pages
use LF. Readers also accept CRLF. The filename supplies the title.

The first record holds the current source. Each following record holds a
quotation and its source at capture time, in capture order. Every record
requires a string `url`. Optional strings `author` and `publication` occupy
one line each. Optional `accessed` is a Gregorian YYYY-MM-DD date. Omit
absent fields. Excerpts also require a unique lowercase canonical UUID v4
`id` and nonblank `text` without NUL. Escape line breaks, quotes and controls
as JSON. Preserve unknown values and the original bytes of unchanged records.

The entire encoded header, including fences and their newlines, fits in
1 MiB. Each decoded excerpt fits in 64 KiB. The supplied HTTP or HTTPS
address and its serialized browser URL each fit in 8,192 UTF-8 bytes.
Keep the supplied spelling. Reject duplicate keys and IDs.

Reserve the first-line prefix ``` ```longhand-web-v ``` for all versions.
Show damaged or unsupported blocks as repairable text with a file problem.
Protect through the closing newline, or through EOF if that newline falls
outside the limit or is missing. This convention needs no format upgrade.
Older clients may expose the block to editing, replacement and Notes search
or treat Research as files. Use updated clients to maintain these records.
