# ADR 0020: Impound is now Seized Desktop

**Status:** accepted

## Context

The products of Seized Software are named "Seized <Name>". Impound was the exception, and its name did not say what it
is.

## Decision

The program is called Seized Desktop. Everything follows: the command is `seized-desktop`, the crates are `desktop-*`,
and settings, notes and other files are in folders called `seized-desktop`. Older decisions use the new name too.

## Consequences

- There is no `impound` command any more, and the program does not look in the old folders. Nobody else used Impound yet,
  so the program carries no code for the move.
- The pictures in the README still show the old name until they are taken again.
