# ADR 0011: Pin a picture in a window as large as the monitor

**Status:** proposed

## Context

A pinned screenshot stays above other windows while the user works. Ordinary Wayland windows cannot ask to stay on top or
choose their place, but `wlr-layer-shell` surfaces can. A surface only moves by changing its margins, and the pointer
position is measured from that same surface, so a picture that is dragged that way shakes.

## Decision

A pinned picture is drawn inside a see-through surface that covers the monitor. Only the picture is part of the
surface's input region, so clicks beside it reach the programs below. While dragging, only the picture moves. The
surface is on the `top` layer, above windows and below Seized Desktop's own overlays.

Each pin is the `seized-desktop shot region` process that made it, which lives until the pin is closed. It releases the
lock on overlays first, so the menu and new screenshots keep working.

## Consequences

- Dragging is smooth, and several pictures can be pinned.
- A pin stays on its monitor, and is gone after logging out.
- Every pin is a process of its own with its own graphics memory.
- The keyboard always stays with the program the user works in, so a pin is closed with its button or a middle click.
