# ADR 0012: Notes and timers are plain files

**Status:** proposed

## Context

Notes have to survive a crash and a new version. They should be quick to delete, without a question each time. A timer
has to ring after its window has closed, and other Seized Desktop windows have to be able to list and stop it.

## Decision

**A note is a text file** in `~/.local/share/seized-desktop/notes`. It is saved while the user types, through a file
that is renamed when it is complete. Deleting moves it to the folder `deleted`, so undo only has to move it back.
Opening the notes removes what was deleted more than a week ago.

**A timer is a file** in `$XDG_RUNTIME_DIR/seized-desktop-timers`, with a process of its own that waits for it. The
process looks at the clock and at the file twice a second. Removing the file stops the timer.

## Consequences

- Any program can read, search and back up the notes.
- A deleted note is still on the disk for at least a week. The README says so.
- There is no daemon. Each running timer costs one small sleeping process.
- The clock goes on while the computer is suspended, so a timer that ended then rings right after waking up.
- Timers are gone after logging out.
