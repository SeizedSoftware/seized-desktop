# ADR 0003: Four crates

**Status:** proposed

## Context

Everything should have a clear place, but a crate per feature from day one means boundaries drawn before the code shows
where they belong.

## Decision

Split where the dependencies differ, and use folders inside a crate for the rest:

- `desktop-core` builds without Wayland or a GPU, so its tests run anywhere.
- `desktop-capture` hides the platform.
- `desktop-ui` hides the toolkit.
- `seized-desktop` joins them.

## Consequences

Features start as folders. One becomes a crate when a second tool needs it, or when it brings in heavy dependencies, as
recording will.
