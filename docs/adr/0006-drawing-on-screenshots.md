# ADR 0006: One set of outlines for the editor and the file

**Status:** proposed

## Context

The editor draws on the GPU through iced. The saved file needs the screenshot's own pixels, at full resolution and
whatever the zoom on screen. Two separate drawing routines would slowly drift apart.

## Decision

`desktop-annotate` turns every shape, text included, into plain outlines. The editor paints those with iced, and
`render` paints the same ones into the file with `tiny-skia`.

- The screenshot itself never changes. A drawing is a list of shapes plus a crop, which makes undo simple.
- Redaction overwrites whole pixels with black instead of painting over them. There is no blur, because blurred text
  can be recovered. A test proves that nothing of the original is left.
- Nothing is saved or copied until the user finishes, so a redacted secret never reaches the disk or the clipboard.

## Consequences

- Text uses the one font that comes with Seized Desktop. Characters it lacks, such as emoji, cannot be typed.
- A shape can be moved, restyled and deleted afterwards, because it stays a shape until the user finishes. (Added later.)
- Added pictures and magnified parts are layers between the lines, so `layers()` gives both the window and the file the
  order in which to paint. A magnified part is taken from the screenshot after everything that is redacted is made black,
  whichever was drawn first.
- Finding private details only proposes redactions, which stay shapes: the user sees them, and can remove one.
- Dashes are cut in `desktop-annotate` too, as the two drawing libraries place them differently.
- A text mark lies over the letters with a see-through color, so it works on light and dark pages, but dulls them a little.
