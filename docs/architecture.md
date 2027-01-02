# Architecture

One binary, `seized-desktop`, built from nine crates. Dependencies point one way: the binary knows all crates, the
other crates know only the core, and the core knows nothing about Wayland or windows. The one exception: `desktop-ui`
also uses `desktop-annotate`, to draw the same shapes.

```
seized-desktop ──┬── desktop-ui ───────┐
                 ├── desktop-capture ──┼── desktop-core
                 ├── desktop-history ──┤
                 ├── desktop-hotkeys ──┤
                 ├── desktop-annotate ─┤
                 ├── desktop-record ───┤
                 ├── desktop-shell ────┤
                 └─────────────────────┘
```

| Path | What |
|---|---|
| `crates/seized-desktop` | The command line, and what each command does |
| `crates/seized-desktop/src/commands` | One file per command |
| `crates/seized-desktop/src/output` | Where pictures go: PNG, files, the clipboard |
| `crates/seized-desktop/src/input.rs` | Opens pictures from files and the clipboard |
| `crates/seized-desktop/src/notes.rs`, `timers.rs` | Keep the notes, the snippets and the timers |
| `crates/seized-desktop/src/apps.rs` | Finds and starts installed programs |
| `crates/seized-desktop/src/packages.rs` | What comes from packages, and their names on each family of Linux |
| `crates/seized-desktop/src/stitch.rs` | Joins pictures of a scrolling page |
| `crates/seized-desktop/src/qr.rs` | Reads QR codes |
| `crates/seized-desktop/src/ocr.rs` | Reads the text in a picture, through Tesseract |
| `crates/seized-desktop/src/send` | Finds phones, brings files to them, and the web server for phones without the app |
| `crates/seized-desktop/src/meters.rs`, `awake.rs`, `bus.rs` | Read how busy the computer is, and keep the screen on |
| `crates/seized-desktop/src/disk.rs`, `scan.rs` | List folders, and measure them |
| `crates/seized-desktop/src/shell` | The shell: `watch.rs` keeps it running, `news.rs` brings what happens, `mod.rs` acts |
| `crates/seized-desktop/src/sync.rs` | Keeps the user's files the same as those in a shared folder |
| `crates/seized-desktop/src/lock.rs`, `session.rs` | Keep the screen locked, and start a session from the login screen |
| `crates/seized-desktop/src/convert.rs` | Makes pictures smaller or another kind |
| `crates/desktop-core` | Pixels, geometry, the tool registry, settings |
| `crates/desktop-core/src/mine.rs` | The user's own tools: TOML files that name a command |
| `crates/desktop-core/src/shell.rs`, `desk.rs` | How the desktop is arranged, and the windows, notices and networks on it |
| `crates/desktop-core/src/search.rs`, `calc.rs` | What the menu finds: tools, programs and answers |
| `crates/desktop-capture` | Reads the screen and freezes it; the only crate with Wayland capture code |
| `crates/desktop-annotate` | Shapes, undo, redaction and the finished picture. No window, so it can be tested |
| `crates/desktop-record` | Turns frames and sound into MP4 or GIF. No window and no Wayland |
| `crates/desktop-history` | Follows the clipboard and keeps the clips. No window |
| `crates/desktop-hotkeys` | Registers hotkeys with COSMIC; the only crate that knows its shortcuts file |
| `crates/desktop-shell` | What the shell needs from the system: windows, workspaces, the tray, notifications, sound, network, power and the login. No window |
| `crates/desktop-shell/src/cosmic` | COSMIC's settings: changes them, and puts back what the user had |
| `crates/desktop-ui` | Everything that is drawn |
| `crates/desktop-ui/src/shell` | The bar, its panels, notices and widgets: `state.rs` decides, `surface.rs` says which windows there are, `view` draws |
| `crates/desktop-ui/src/desktop` | The page to arrange the desktop, in the same way; `preview.rs` draws the small desktop |
| `crates/desktop-ui/src/lock` | The lock screen, in the same way |
| `crates/desktop-ui/src/menu` | The home: `state.rs` decides, `pages.rs` places the tiles, `wall.rs` draws them and `view.rs` everything around them |
| `crates/desktop-ui/src/covers.rs` | The covers on the tiles, made from `assets/covers` and the icons of programs |
| `crates/desktop-ui/src/video` | The video editor: parts, crop, mute; `timeline.rs` draws the timeline and the crop |
| `crates/desktop-ui/src/widgets/motion.rs` | How windows open: easing, the grid, the sweeping line, the curtain, the brackets |
| `crates/desktop-ui/src/history` | The clipboard history: `state.rs` decides, `view.rs` draws |
| `crates/desktop-ui/src/notes` | Quick notes and snippets: `state.rs` decides, `view.rs` draws |
| `crates/desktop-ui/src/timer` | The timers in the same way, and `ring.rs` for one that ends |
| `crates/desktop-ui/src/editor` | The editor: `state.rs` decides, `canvas.rs` and `toolbar.rs` draw |
| `crates/desktop-ui/src/region` | The region selector: `picker.rs` and `bar.rs` calculate, `overlay.rs` draws, `purpose.rs` lists what can be done with the selection |
| `crates/desktop-ui/src/eyedropper` | The color picker: `state.rs` and `format.rs` calculate, `loupe.rs` draws |
| `crates/desktop-ui/src/ruler` | The ruler: `measure.rs` finds edges, `state.rs` decides, `view.rs` draws |
| `crates/desktop-ui/src/welcome` | The first start: what this computer has |
| `crates/desktop-ui/src/settings` | The settings: `state.rs` decides, `view.rs` draws |
| `crates/desktop-ui/src/pinned` | A picture that stays on top |
| `crates/desktop-ui/src/recording` | The frame and the button around a region that is being recorded or scrolled |
| `crates/desktop-ui/src/toast` | The short message for tools without a window, and for errors |
| `crates/desktop-ui/src/theme` | Colours, type and widget styles |
| `crates/desktop-ui/src/icons.rs` | Every icon; the drawings from Lucide are in `assets/icons` |
| `crates/desktop-ui/src/widgets` | Drawings shared between windows |
| `assets` | Fonts, built into the binary |
| `packaging` | The desktop entry and the icon |
| `docs/adr` | Decisions and why they were made |

## Rules

- A window returns what the user chose. It never captures or saves anything itself. Changes made while
  it stays open, such as a hotkey or a deleted clip, go through a trait that the binary implements.
- Nothing outside `desktop-capture` sees a Wayland capture type; callers get an upright RGBA `Frame`.
- A tool is listed once, in `desktop-core/src/tools.rs`. The menu shows it from there, and a test checks that every
  finished tool's command really parses.
- The shell changes a setting of COSMIC only through `desktop-shell/src/cosmic`, which keeps what the user had.
- A new crate appears when a second tool needs the code, not before ([ADR 0003](adr/0003-crates.md)).
