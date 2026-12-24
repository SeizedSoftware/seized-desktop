# 16. Heavy work goes to programs that are there already

## Context

Trimming a video, reading a graphics card and talking to a phone over HTTPS each need a lot of code that others keep
safe and up to date. As libraries they would make Seized Desktop much larger and slower to build.

## Decision

Seized Desktop starts a separate program for such work, as it did for recording and reading text: GStreamer for videos,
`webpenc` for WebP, `nvidia-smi` for NVIDIA cards and `curl` for HTTPS. Small things are written here: the few D-Bus
messages that keep the screen on (`bus.rs`), and reading `/proc` and `/sys` (`meters.rs`).

The windows know none of this. Each takes a trait, such as `Courier` or `Meter`, that the command implements.

## Consequences

- When a program is missing, only that part does not work, and the message names it.
- A crash in one of them does not take Seized Desktop along, and stopping the work is ending that program.
