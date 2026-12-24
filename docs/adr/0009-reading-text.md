# ADR 0009: Read text with Tesseract as a separate program

**Status:** proposed

## Context

Copying text from a region needs text recognition that works offline, in Dutch and English. Ubuntu packages Tesseract
with separate language files. The recognisers written in Rust need model files that Seized Desktop would have to ship or
download.

## Decision

`seized-desktop text` runs `tesseract` and sends it the region through a pipe, so nothing is written to disk. The
picture is made grey, doubled in size and given a margin, because Tesseract reads small letters and letters near the
edge badly. It runs on one thread, which was faster than its default: 0.8 instead of 1.3 seconds for a region of
800x500.

It reads every installed language, unless the settings name them.

The tool has no window of its own, so a short message at the bottom of the screen tells what was copied. Seized Desktop
now also uses that message for errors when it was not started from a terminal.

## Consequences

- The tool needs the packages `tesseract-ocr` and `tesseract-ocr-<language>`. It says so when they are missing.
- Icons next to text are sometimes read as letters.
- When nothing is found, the clipboard keeps what it had.
- The code lives in the binary, not in a crate, because no other tool needs it ([ADR 0003](0003-crates.md)).
