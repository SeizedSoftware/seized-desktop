# Changelog

What changed in each version. Versions before 0.21.0 were not public.

## Unreleased

- A shell for COSMIC: `seized-desktop shell on` replaces its panel, dock and launcher with a bar, a home, notifications and
  widgets. COSMIC's come back when you turn it off, or when ours fails.
- Your desktop: one page to arrange the bar, the wallpaper, the theme, the accent and the widgets, with a preview and undo.
  Keep an arrangement as a setup and switch between them.
- The Super key opens the home while the bar is on, and its search finds your open windows. COSMIC's launcher can keep the
  key.
- Two copies on one computer no longer mix: the one that shows the bar, or that you install, takes over your hotkeys,
  the clipboard history and the start at login, and says so.
- A new home: large covers for tools, open windows and programs, in several sizes, with a page for every section and the
  background in the colors of the selected cover. Arrow keys, mouse wheel and touchpad move through it.
- Friendlier windows: a normal typeface, round corners, and larger words on a large screen.
- Lock, sleep, log out, restart and power off from the home: at the bottom, or by typing `sleep` or `poweroff`.
- The home also opens where screenshots do not work.
- Arrange the home: pin, move and hide tools with Ctrl+E.
- Sync notes, snippets, your own tools and setups through a folder of your choice.
- A lock screen, `seized-desktop lock`, and "Seized Desktop" as a choice on the login screen.
- One file to install with, for every Linux: `sh seized-desktop-*.run`. `seized-desktop uninstall` takes it off again.
- Settings that another version wrote no longer stop a tool.
- Recordings have sound on Fedora and Arch too, and the welcome screen names the packages of your own Linux.
- Building needs `libpam0g-dev`.
- Laser pointer: a bright dot with a short fading trail follows your pointer over every window, for presenting.
  Clicks still reach the window under it. On the main screen or every screen, in four colours and three sizes, set in
  Settings; give it a hotkey there too. `seized-desktop laser` turns it on, and again turns it off.

## 0.22.0

- Capture window: choose a window from pictures of the open windows; only that window is taken, also when covered.
- Capture in 3 seconds, and `--delay` for every screenshot.
- Emoji and symbols: find one by its name and copy it; recently used ones come first.
- Your own tools, made from a small file and any command.
- A welcome screen on first start, and an icon.
- Every window opened from the menu has a way back to it, and Esc goes back.
- Every window covers the whole screen, and shows the normal arrow instead of a busy cursor.
- Windows open at once. The menu's highlight glides between tools, rows stay still on hover, descriptions fit in two
  lines, and the preview fades between tools.
- Research is taken out, to come back in a later version.

## 0.21.0

- The first public release. Impound is now called Seized Desktop.
- Licensed under AGPL-3.0-or-later. Each release has the licences of the libraries it contains.

## 0.20.0

- Recordings and exports use the video card (NVENC, then VA-API), at 60 frames a second.
- Sharp pictures in the video editor, and every window fills the screen.

## 0.19.0

- A video editor, a full-screen menu in six sections, and an opening movement on every window.

## 0.18.0 and earlier

Region screenshots that remember the last region, annotation, recording, the screenshot catalogue, clipboard history,
quick notes, snippets, timers, colour picker, ruler, QR codes, text from pictures, converting pictures, disk space,
system monitor, sending files and research.
