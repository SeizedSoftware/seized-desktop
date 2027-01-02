# 25. Covers that the program draws itself

## Context

The home was a list with one preview. It is now a wall of large covers, as on a game console. That needs a picture for every
tool, in several sizes and sharp on every screen. Programs need one too, and have only an icon.

## Decision

**Drawings in the program.** Each tool has an SVG with one object in `assets/covers`. `covers.rs` puts it on a background
in the color of the section. A program gets its own icon on a background in the main color of that icon. All drawings are
our own work. Together they are about 100 KB, less than one photo.

**Drawn once.** `resvg` turns a cover into pixels at the exact size it shows at, and it stays in memory while the home is
open. The library that draws our windows uses the same version, so it adds no new code to the program.

**Never waiting.** A large cover takes a tenth of a second. So a small version shows at once, a little blurred, and threads
make the sharp ones: first what is in view, then the other pages.

**One widget for the wall.** `menu/wall.rs` draws all tiles and handles the pointer. With a widget for each tile, a tile
could not grow over the ones beside it, and the pages could not slide together.

## Consequences

- A new tool needs a drawing, and does not build without one.
- The home uses more memory while it is open, and gives it back when it closes.
