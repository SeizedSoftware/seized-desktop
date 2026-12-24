# 21. Tools without Rust

## Context

People want tools Seized Desktop will never have, and most of them are one command away.

## Decision

Own tools are TOML files in `~/.config/seized-desktop/tools/`: a name, a command run with `sh -c`, what goes to its
standard input (nothing, the clipboard, a dragged region or the screen as PNG) and where its output goes (a notice, the
clipboard, nowhere). The menu lists them with programs, under an id that starts with `seized-desktop-tool:`, and
`seized-desktop tool <name>` starts one.

## Consequences

There is no plugin interface to keep stable: the contract is standard input and output. A tool runs with all the rights
of the user, so only files the user put there are read.
