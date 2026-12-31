# The Crossing

These synthetic, hand-written examples reconstruct formats 4 through 16
from the specification at cbe82aef. No released build produced them.
Formats 4, 5, 13 and 16 are complete trees. Formats 6–12 and 15 overlay
their files on format 4. Format 14 uses format 16 without `related.toml`.
Each project includes a hand-edited scene with a YAML comment and an
unknown mood field. The project UUID ends in its two-digit format.

- All copies open with the chapter The Pier (`pier`) and scenes Tide
  (`tide`, “Blue water.”) and Return (`return`, “Home.”) in that order.
- Format 5 places the chapter in North (`north`), a manuscript.
- Format 6 defines the italic Memory style. Format 7 defines a Flashback
  scene template. Format 8 stores the legacy Weather field and Fog value.
- Format 9 records the reader learning the tide is turning in Tide.
- Format 10 marks the chapter by role. Format 11 gives it a chapter hint
  and excludes it from the draft. Format 12 gives it a Plate hint.
- Format 13 includes suggestion `a1` to change Blue to Grey at bytes 0–4.
- Format 14 stores the map and missing attachment identities.
- Format 15 records a transcript for a missing recording with a bell cue.
- Format 16 links Tide to `notes/map.md`, which has a missing attachment
  at `research/missing.pdf`.

Opening and refreshing may generate client files. Every input file must
keep its bytes. Saving prose may rewrite Tide's HTML wrapper and body,
preserving the YAML exactly. Excluding the chapter may rewrite the
structure and raise formats 4–10 to 11. Higher versions stay put.
