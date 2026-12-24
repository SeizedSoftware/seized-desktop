# ADR 0004: Select a region on a frozen screen

**Status:** proposed

## Decision

`seized-desktop shot region` captures every monitor first, covers each with that still, and cuts the selected part out
of it.

- What you see while aiming is exactly what you get. Open menus, tooltips and video hold still.
- The selector returns a box and nothing else, so recording can use it too.

## Consequences

- A selection stays on the monitor where the drag began. Spanning monitors would need a rule for mixed scales.
- How the still gets on screen changed later: see [ADR 0007](0007-freezing-the-screen.md).
