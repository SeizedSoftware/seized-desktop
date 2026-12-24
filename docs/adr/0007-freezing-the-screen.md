# ADR 0007: Freeze the screen without a window toolkit

**Status:** proposed

## Context

Selecting a region only works well when the screen stands still from the moment the user asks for it. The selection
window used to show the picture itself. It first had to start the GPU and upload the picture, so on the first test
machine the screen kept moving for 360 ms after it had been captured.

## Decision

`desktop-capture` shows the picture itself, with a plain `wlr-layer-shell` surface per monitor. The compositor gets back
the same shared memory it copied the screen into, so nothing is converted or uploaded. The selection window opens on top
and is see-through.

## Consequences

- The freeze follows 30 ms after the start, and 85 ms after choosing the tool in the menu.
- The selection window still takes about 300 ms to appear. Until then the frozen picture catches clicks, so they do not
  reach the programs under it.
- The protocol does not say which of two surfaces in one layer is on top. COSMIC puts the newest on top, which this
  relies on.
