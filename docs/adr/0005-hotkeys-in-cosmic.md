# ADR 0005: Hotkeys live in COSMIC's shortcuts

**Status:** proposed

## Context

A Wayland program cannot see keys that are pressed while another window has focus. The portal made for this,
`GlobalShortcuts`, is not offered by COSMIC 1.0. COSMIC does let the user bind a key to a command, and keeps those in
`~/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom`.

## Decision

Seized Desktop adds its own entries to that file, from the menu or with `seized-desktop hotkey`.

- No background process is needed: COSMIC starts `seized-desktop` when the key is pressed.
- COSMIC Settings shows the same hotkeys.
- The file is edited as text. Only Seized Desktop's entries change; everything else stays byte for byte, including
  actions Seized Desktop does not know. A file it cannot follow is left alone.
- A combination that something else uses, in this file or among COSMIC's defaults, is refused, unless the user asks to replace it with `--replace`.
- The file is replaced in one step, so a crash cannot leave half a file.

## Consequences

- The file's format is COSMIC's own and may change. COSMIC ignores the whole file if one entry is wrong, so Seized
  Desktop only writes keys from a fixed list.
- While recording in the menu, COSMIC still handles combinations it knows. Pressing one that is taken runs that
  shortcut instead of showing a message. The command line does show the message.
- Only one menu or region selector opens at a time, so pressing the hotkey twice does not stack them.
