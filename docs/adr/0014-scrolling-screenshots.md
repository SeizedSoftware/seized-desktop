# ADR 0014: A scrolling page is joined from what is on the screen

**Status:** proposed

## Context

Wayland does not let one program scroll another, and no protocol gives the part of a page that is not visible.

## Decision

- The user scrolls, and Seized Desktop follows the region as a recording does, but without the pointer.
- Every row of pixels becomes 48 averages. The distance between two pictures is the one at which those rows match best. The
  two columns that differ most do not count, because a scroll bar does not move along with the page.
- Rows at the top or bottom that did not change between two pictures are a bar that stands still. They end up in the result
  once.
- Pictures without enough overlap are skipped, and the window asks to scroll back. Guessing would give a page with a hole
  that nobody notices.

## Consequences

- It works with every program, also with chats and terminals.
- Something that moves inside the page, such as a video, can make it lose its place.
- A page that repeats itself exactly, such as an empty table, can be joined too short.
- Parts of a scroll bar can show up at the edge.
