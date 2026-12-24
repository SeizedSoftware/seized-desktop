# ADR 0010: A clipboard history that forgets

**Status:** proposed

## Context

Wayland tells a program about the clipboard only while it runs, so a history needs a process in the background. Until
now Seized Desktop had none. People copy passwords and private messages, so what the history keeps matters as much as
how it looks.

## Decision

The history is off until the user turns it on, in the tool itself or with `seized-desktop clipboard on`. That starts a
helper, `seized-desktop clipboard watch`, and puts a file in `~/.config/autostart` so it starts at login.
`seized-desktop clipboard off` stops it, removes the file and deletes every clip.

A new crate, `desktop-history`, follows the clipboard through the data-control protocol and keeps each clip as a file in
`XDG_RUNTIME_DIR`. That folder is in memory, belongs to the user alone and is emptied at logout. The name of a file is
the moment of copying, so there is no index that can be damaged. The helper also empties the folder when it starts and
stops.

Whatever a program marks with `x-kde-passwordManagerHint` is never read.

## Consequences

- A password copied from a web page or a note is not marked, so it is kept until logout. The tool says so before it is
  turned on, and Shift+Delete forgets one clip.
- It keeps 200 clips and at most 100 MB, and skips text over 1 MB and pictures over 32 MB.
- Only plain text and PNG are kept. A copied file comes back as its address, and formatted text without its formatting.
- Picking a clip puts it on the clipboard. Pasting is still up to the user.
- An unusual setup that keeps `XDG_RUNTIME_DIR` after logout keeps the clips until the next login, when the helper
  empties the folder.
