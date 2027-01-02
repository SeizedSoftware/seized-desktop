# 22. A shell for COSMIC

## Context

The tools should be the desktop itself: a bar, a home, notifications and widgets that the user arranges. COSMIC already
has a good compositor, and programs to set up screens, keyboards and sound.

## Decision

Seized Desktop takes the place of COSMIC's panel, dock, launcher and notifications, and leaves the rest to COSMIC. It
talks to the compositor through its public protocols, and to sound, network and power through the programs that every
Linux desktop has.

**Processes.** The bar, the home, the notifications and the widgets are one program that stays (`serve-shell`), so the
home opens at once. Each tool is still a program of its own. A tool that crashes takes nothing with it, and gives its
memory back when it closes. The shell keeps its home ready behind a tool, so going back shows no empty desktop.

**Somebody who watches.** A second, small program (`watch-shell`) starts the shell and starts it again when it ends. COSMIC's
panel goes only when our bar is on the screen. After two crashes in a row, COSMIC's panel comes back.

**COSMIC's settings.** The wallpaper, the theme, the accent, tiling and two shortcuts can follow the user's setup. Before
the first change of a setting, what the user had is kept in `~/.local/state/seized-desktop/cosmic`. What a setup no longer
says is put back from there. In the file with shortcuts only our own lines change. The Super key goes together with the
panel: it opens the home while our bar is there, and COSMIC's launcher when COSMIC's panel is.

**Arranging.** All of it is in one file, `~/.config/seized-desktop/shell.toml`, so a setup can be kept under a name or go
to another computer.

## Consequences

- The shell needs COSMIC. On other desktops with layer shell the bar shows, without workspaces and windows.
- COSMIC can change its files and its protocols. They are in `desktop-shell/src/cosmic` and `desktop-shell/src/desk.rs`.
- A computer that loses its power leaves COSMIC's panel away. A small entry in `~/.config/autostart` gives it back at the
  next login, and is removed when the panel comes back by itself.
- COSMIC decides who has the keyboard when a window appears. So the home asks for the keyboard as soon as it is there, also
  behind a tool.
