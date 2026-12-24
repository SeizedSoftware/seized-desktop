# ADR 0001: Capture through Wayland directly

**Status:** proposed, for stills. Recording gets its own spike.

## Context

A program can get pixels on Wayland through the desktop portal, or from the compositor with
`ext-image-copy-capture-v1`. On the target (Pop!_OS 24.04, cosmic-comp at commit aef7e8b) both are available.

## Decision

Use `ext-image-copy-capture-v1` with shared memory.

- The portal is made to ask the user; a screenshot key should not.
- It returns raw pixels per monitor at physical resolution, which is what mixed scaling needs.
- It is fast. Capturing one monitor and writing the PNG took about 0.03 s for the whole command (2560×1600, release
  build).

## Consequences

- It works only on compositors with this protocol. Others get a clear error; a portal backend can be added behind
  `Capturer` if they come into scope.
- Not tested on real hardware: turned monitors and fractional scaling. Both monitors here run at 100%. The turning and
  scaling code has unit tests only.
