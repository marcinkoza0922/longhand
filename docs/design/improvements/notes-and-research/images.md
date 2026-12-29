# Phase 3 · Visual references

Read a street name on a map beside the draft, record why it matters and
return to it by name. Keep ordinary pages, exports, agents and non-image
files unchanged. Both roots use the existing file pane.

## Investigation and implementation decisions

The old preview resamples to 2048 pixels before GPUI receives it. Scaling
that preview loses street names. The existing image decoder already applies
EXIF orientation. Decode the first frame off the UI thread, limit input to
128 MiB and 40 million pixels and split into 1024-pixel tiles to avoid
oversized textures. Paint visible tiles only. Release textures on close.
Cancel stale loads between stages. A running codec call can finish. Keep
file details on failure. Bound folder work by paging and serial thumbnails.

## Interaction and storage

- Fit initially. Drag to pan, zoom at the pointer, rotate by quarter turns,
  use fullscreen and keep the last camera in device UI state. Support keys
  for zoom, fit, actual size, rotation, fullscreen and directional movement.
- Use a local More picker for less frequent commands. Place pins or define
  two corners or endpoints with clicks or keyboard. A selected observation
  shows its text. Search observations and named views in a picker, jump to
  the detail, edit or remove it. Hide marks without changing source bytes.
- Save normalized points in EXIF-corrected source space with stable UUIDs,
  a source digest and optional camera in the file record under image.
  Keep mismatched observations readable and suppress their geometry, even
  after same-size replacements. Reject malformed data and concurrent edits.
  Preserve unrelated record fields. Reuse the format 14 upgrade with consent.
- Save a rectangle as a separate lossless PNG beside the source. Record
  source UUID, digest, path and region. Keep the original unchanged. Use
  ordinary reference backup rules. Browse sibling thumbnails from the
  folder command and open in the active pane.
- Check transformations, limits, record conflicts, replacement, crop bytes,
  keyboard navigation, both roots and existing split-pane behavior. Document
  controls and recovery in the Files manual.

## Design review

The item record already follows moves and is covered by History. Using it
avoids a second path index. A digest per detail allows observations on
multiple versions without silently retargeting any of them. Named views
and temporary positions need distinct lifetimes. Sharing only the camera
representation keeps ordinary navigation out of commits. Freehand drawing,
a canvas document and scene relationships stay outside this phase.
