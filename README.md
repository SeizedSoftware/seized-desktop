# Seized Desktop

An all-in-one desktop toolbox for Linux on Wayland, in one Rust binary. It replaces everyday utilities one tool at a
time, and on COSMIC it can be the desktop itself: the bar, the home, the notifications and the lock screen. Part of [Seized Software](https://seized.software).

![The Seized Desktop home: large covers of the tools, open windows and programs, with the sections along the top](docs/images/menu.png)

## Status

Early. What works today:

| Tool | Command | Status |
|---|---|---|
| Menu | `seized-desktop` | Works |
| Capture screen | `seized-desktop shot screen` | Works |
| Capture region | `seized-desktop shot region` | Works |
| Capture window | `seized-desktop shot window` | Works |
| Capture in 3 seconds | `seized-desktop shot region --delay 3` | Works |
| Capture scrolling page | `seized-desktop shot scroll` | Works |
| Copy text | `seized-desktop text` | Works |
| Clipboard history | `seized-desktop clipboard` | Works |
| Pick color | `seized-desktop color` | Works |
| Screen ruler | `seized-desktop ruler` | Works |
| Read QR code | `seized-desktop qr` | Works |
| Edit picture | `seized-desktop edit` | Works |
| Screenshot catalogue | `seized-desktop catalogue` | Works |
| Record region | `seized-desktop record` | Works |
| Video editor | `seized-desktop video` | Works |
| Convert pictures | `seized-desktop convert` | Works |
| Send files | `seized-desktop send` | Works |
| System monitor | `seized-desktop monitor` | Works |
| Disk space | `seized-desktop space` | Works |
| Quick notes | `seized-desktop note` | Works |
| Text snippets | `seized-desktop snippet` | Works |
| Emoji and symbols | `seized-desktop emoji` | Works |
| Timer | `seized-desktop timer` | Works |
| Laser pointer | `seized-desktop laser` | Works |
| Your desktop | `seized-desktop desktop` | Works on COSMIC |
| Settings | `seized-desktop settings` | Works |

### Works on

| Desktop | Works | Why |
|---|---|---|
| COSMIC (Pop!_OS 24.04 and later) | Everything | Built and tested here |
| Sway, Hyprland, niri | Probably, on recent versions | They offer the two Wayland protocols Seized Desktop needs; not tried |
| KDE Plasma | Windows open; screenshots likely fail | KDE does not offer `ext-image-copy-capture-v1` |
| GNOME (Ubuntu, Fedora) | No | GNOME offers neither `wlr-layer-shell` nor `ext-image-copy-capture-v1` |
| X11, Windows, macOS | No | Out of scope |

Hotkeys are set up for you on COSMIC. Elsewhere, bind `seized-desktop` (or any command below) in your desktop's own shortcut
settings. The release binary needs glibc 2.39 or newer (Ubuntu 24.04, Fedora 40, Debian 13) on x86_64; on anything
older, build it yourself.

The first time you start Seized Desktop, a welcome screen shows what is installed and what each missing piece adds.

## Use

```bash
seized-desktop                              # open the menu
seized-desktop shot region                  # drag a box around a part of the screen
seized-desktop shot screen                  # every monitor, to the clipboard and a file
seized-desktop shot screen --output eDP-1   # one monitor
seized-desktop shot window                  # one window, chosen from pictures of them
seized-desktop shot region --delay 3        # wait 3 seconds, to open a menu first
seized-desktop shot scroll                  # a page that is longer than the screen
seized-desktop text                         # copy the text in a part of the screen
seized-desktop color                        # copy the color of a pixel
seized-desktop ruler                        # measure something on the screen
seized-desktop record                       # record a part of the screen; again to stop
seized-desktop video clip.mp4               # split, leave parts out, crop, mute
seized-desktop clipboard                    # find back what you copied
seized-desktop qr                           # copy what a QR code says
seized-desktop edit photo.jpg               # draw on a picture you have
seized-desktop catalogue                    # find back a screenshot
seized-desktop note                         # write something down
seized-desktop snippet                      # copy a text you need often
seized-desktop timer 10m tea                # ring in ten minutes
seized-desktop shell on                     # replace COSMIC's panel, now and at each login
seized-desktop desktop                      # arrange the bar, the look and the widgets
seized-desktop settings                     # folders, sound, languages, hotkeys
seized-desktop monitors                     # list the monitors
```

### Menu

Super+D opens the menu over the whole screen. Every tool has a cover, and the background takes the colors of the selected
one. The first page has your pinned tools, open windows, usual programs and tools. Each section has a page of its own after
it: Screenshots, Read the screen, Video, Files, Notes and text, and This computer, and then all your programs.

The arrow keys go to the cover beside, above or below, and on to the next page. Page Up, Page Down, the mouse wheel and the
names along the top turn a whole page. Typing searches everything at once. The best result is the large cover, and Enter
opens it. The bottom line says what the selected tool does, and sets its hotkey.

The menu finds more than tools. Type the first letters of an installed program and press Enter to open it. Type a sum, such
as `18% of 250`, `(3+4)*12` or `sqrt(2)`, or a conversion, such as `12 km in miles` or `70 f in c`, and Enter copies the
answer. Units of length, weight, volume, time, speed, data and temperature work; currencies do not.

Lock, sleep, log out, restart and power off are at the bottom. Typing `sleep`, `poweroff`, `shutdown`, `reboot` or `lock`
finds them too, and so do the Dutch words. What closes your programs asks for a second Enter or click.

### Editor

After you drag a box, you can still change it: drag an edge or corner to resize it, drag the inside to move it, or use the
arrow keys (with Shift to resize, with Ctrl for bigger steps). Then press Enter for the preview, or Ctrl+C or Ctrl+S to
copy or save right away.

In the preview you can draw on the screenshot: arrows, boxes, pen, lines, text, marker, numbers, ovals, redaction and
cropping, with undo. The number keys pick a tool, Q the next colour and W the next thickness. E switches between whole,
dashed and dotted lines, and R gives boxes and ovals a see-through inside. Hold Shift to keep lines straight.

- **Mark text** (T): drag along or across text, and whole words are marked, line by line.
- **Spotlight** (F): drag around what matters, and everything else is dimmed. You can have more than one.
- **Hide private** (A): finds mail addresses, phone numbers, bank and card numbers, keys and network addresses, and
  erases them. It needs Tesseract, like copying text. It can miss some, so look before you share.
- **Zoom** (G): drag around a detail, and it is shown larger beside it. What you redact stays black there too.
- **Background** (B): puts a colored background with a shadow around the screenshot. Press it again for the next color.
  Seized Desktop offers the one you used last first.
- **Add picture** (Ctrl+V): puts the picture on your clipboard into the screenshot.
- **Select** (V): click something you drew. Drag to move it, drag a corner to resize it, copy it with Ctrl+D, change it
  with Q, W, E and R, or press Delete.

Enter copies, Ctrl+S saves to a file, Ctrl+Enter does both, and Esc discards.

Ctrl+P pins the screenshot on top of your windows. Drag it to move it, turn the wheel to resize it, and close it with the
button in its corner or a middle click.

### Catalogue

![The catalogue: a sidebar with all screenshots, and the chosen one large beside it](docs/images/catalogue.png)

`seized-desktop catalogue` shows every picture in your screenshots folder in a sidebar, with the chosen one large beside
it. Go through them with the arrow keys, or with the wheel over the large picture. The wheel over the sidebar only
scrolls. Type to search for the text in a picture, a label or a date. Enter opens it in the editor, Ctrl+C copies it,
Ctrl+S gives it a star and Ctrl+L sets its labels. Choose more than one with Shift and the arrow keys, or with Ctrl and
a click. Shift+Delete moves them to the trash, and Ctrl+Z brings them back.

The pictures stay where they are. Seized Desktop keeps the labels, and the text it reads while the window is open, in
`~/.local/share/seized-desktop/catalogue.toml`, which only you can read.

Redacted pixels are overwritten, and nothing is saved or copied before you finish. To skip the editor, use
`seized-desktop shot region --no-edit`.

![The editor](docs/images/editor.png)

### The same region again

`seized-desktop shot region` starts with the region of your last screenshot already selected. Press Enter to take it
again, drag its edges or use the arrow keys to adjust it, or drag anywhere else, also inside it, to select a new one. It
is remembered in `~/.local/state/seized-desktop/region.toml`.

### Capturing a page that scrolls

`seized-desktop shot scroll` makes one tall picture of a page or chat. Drag around the part that scrolls, press Enter,
and scroll down. A bar that stands still at the top or bottom ends up in the picture once. When it says "scroll back a
bit", you went too fast for two pictures to overlap: scroll up until the height shows again. Press Done or run the
command again to finish, and the picture opens in the editor. The most is 20,000 pixels high.

### Editing a picture

`seized-desktop edit photo.jpg` opens a PNG, JPEG, WebP, BMP or GIF file in the same editor. Without a file it takes
what is on the clipboard: a picture, or a picture file you copied in the file manager. Saving makes a new file next to
the original, such as `photo edited.png`, and never changes the original.

### Copying text

`seized-desktop text` copies the text in the region you select, also from pictures and videos. It uses Tesseract on your
own computer, so nothing is sent anywhere. The installer offers it with English. Each other language is a package of its own,
such as `tesseract-ocr-nld` for Dutch on Ubuntu and Pop!_OS.

### Picking a color

`seized-desktop color` magnifies the frozen screen around the pointer. Click or press Enter to copy the color. The arrow
keys move one pixel, and Tab switches between HEX, RGB and HSL.

### Measuring

`seized-desktop ruler` freezes the screen and measures from the pointer to the nearest edge in each direction: the
inside of a button, or the space between two things. Drag a rough box around something and it closes around it. Click or
press Enter to copy the size.

### Reading a QR code

`seized-desktop qr` copies what a QR code on your screen says. Drag around the whole code. It shows the link, and never
opens it.

### Quick notes

`seized-desktop note` opens an empty note. Just type; it saves by itself, also when you press Esc. The × behind a note
or Ctrl+D deletes it without asking, and Ctrl+Z brings it back. Tab goes to the search field, and Ctrl+P pins the note
on top of your windows.

Notes are plain text files in `~/.local/share/seized-desktop/notes`. Deleted ones stay in the folder `deleted` there for
a week.

### Text snippets

`seized-desktop snippet` keeps texts you type often, such as an address or a standard reply. Search, press Enter, and
the text is on your clipboard. `{date}` and `{time}` in a snippet become the date and time of that moment. Press Tab or
Ctrl+N to write one; the rest works as in quick notes. Snippets are plain text files in
`~/.local/share/seized-desktop/snippets`.

### Timer

`seized-desktop timer` opens the list of timers; `seized-desktop timer 10m tea` starts one directly. Write `45s`, `10m`,
`1h30` or a time of day such as `14:30`, and then what it is for. When it ends, a message rings for up to a minute, and
stays until you press Stop or ask for five more minutes. Timers are gone when you log out.

### Recording

`seized-desktop record` selects a region in the same way. Enter records an MP4, G records a GIF. Press Stop or run
`seized-desktop record` again to finish; with a hotkey, the same keys start and stop. The file goes to
`Videos/Recordings` and onto the clipboard, ready to paste into a chat or a folder.

An MP4 has the sound of your computer, not your microphone, unless you choose otherwise: before you start, S turns the
computer's sound on or off and M the microphone. What is on is shown next to the time. A GIF has no sound.

To get ready first, press W before you start: it counts down 3, 5 or 10 seconds. Pause and Continue are next to Stop,
and `seized-desktop record --pause` does the same for a recording of the whole screen. Nothing of a pause is in the
recording.

MP4 needs GStreamer, which the installer offers on Ubuntu, Pop!_OS, Fedora and Arch. Without it you can record GIFs.

The video card encodes when it can: NVENC on an NVIDIA card, VA-API on Intel and AMD. Recordings are then 60 frames a
second, at the full resolution of the screen, and the video editor decodes on the card too. Without one, x264 or OpenH264
encode 30 frames a second on the processor. The recording bar shows which: `60 fps · GPU`.

### Video editor

![The video editor: a large picture with a crop, the parts on the right and a timeline with one part left out](docs/images/video.png)

`seized-desktop video` opens a recording, or any video GStreamer can read (MP4, MKV, WebM, MOV). `seized-desktop trim`
still works.

- Click or drag on the timeline to go to a moment, and press Space to play. The arrow keys move a tenth of a second, with
  Shift a whole second; comma and period move one picture. The large picture is up to 1920 pixels wide.
- S splits the video where you are. Delete leaves the part you are in out, or keeps it again; clicking a part on the right
  does the same. What is left out is striped and skipped while playing. The kept parts are joined in the new file.
- C, then drag over the picture, keeps only that part of it. X removes the crop.
- M leaves the sound out. Ctrl+Z undoes the last change.
- Save it in the same quality, small enough for a chat (under 10 MB), or as a GIF. The new file comes beside the old one,
  with "edited" in its name, and onto the clipboard. The original is never changed.

### Converting pictures

`seized-desktop convert` makes pictures smaller or turns them into JPG, PNG or WebP, many at once. The originals stay.
Only the picture and its colors go into the new file, not where and when a photo was taken. A small WebP needs
GStreamer; without it the WebP is lossless, so larger.

Tools that work on files take the ones you give them (`seized-desktop convert *.jpg`), or the ones you copied in your
file manager. Otherwise you choose them in a window.

### Disk space

`seized-desktop space` measures your home folder, or the folder you give it, and shows what is large. There are three
lists: every folder, the largest files, and what a program can make again, such as Rust builds and `node_modules`. What
you remove goes to the trash, and Ctrl+Z brings it back. The space is free once you empty the trash. Seized Desktop
refuses to remove folders that your desktop needs.

### System monitor

`seized-desktop monitor` shows how busy the processor, the memory, the graphics card and the network are, and which
programs use them. All processes of a program count together. Enter stops the selected one after a question; if it is
still there, the second time ends it at once. What belongs to your desktop cannot be stopped. Graphics works with NVIDIA
and AMD.

Ctrl+K, or `seized-desktop awake`, keeps the screen on for an hour. The same again lets it go off. `seized-desktop awake
90` is for 90 minutes.

### Send files to your phone

`seized-desktop send photo.jpg` sends files over your own network. Without names it takes the files you copied, or asks.
There are two ways:

- **With [LocalSend](https://localsend.org)**, a free app for iPhone and Android. Open it on the phone, choose the phone
  with the arrow keys, press Enter, and accept the files there.
- **Without an app**: scan the QR code with the camera of the phone. This link is not encrypted, so use the app for private
  files on a network you share with others. The link stops working when you close the window.

With a firewall, open its port: `sudo ufw allow 53317`.

### Clipboard history

`seized-desktop clipboard` finds back text and pictures you copied. Type to search, Enter copies it again, and
Shift+Delete forgets it. It is off until you turn it on, because it needs a small helper in the background:

```bash
seized-desktop clipboard on       # start it now and at every login
seized-desktop clipboard off      # stop it and forget everything
seized-desktop clipboard clear    # only forget everything
```

The clips stay in memory on your computer, and are gone when you log out. What a password manager marks as secret is
skipped. A password you copy from a web page or a note has no such mark, so it is kept.

### Hotkeys

In the menu, click the box after "Open Seized Desktop with" and press the combination you want. Ctrl+H does the same for
the selected tool, and Ctrl+Shift+H for the menu itself. Or use the command line:

```bash
seized-desktop hotkey                             # show the hotkeys
seized-desktop hotkey set Super+Shift+I           # open the menu
seized-desktop hotkey set Super+Shift+X region    # start a tool directly
seized-desktop hotkey clear region
seized-desktop hotkey set Ctrl+Alt+S region --replace    # take it from another shortcut
```

This works on COSMIC, where the hotkeys also appear in the keyboard settings under custom shortcuts. Seized Desktop does
not take over a combination that is already in use, unless you add `--replace`. A hotkey starts the `seized-desktop` you
set it with. With two copies on one computer, the one that shows the bar takes over the hotkeys, the clipboard history
and the start at login. Without the bar, the one that you install does.

### Settings

`seized-desktop settings`, or Ctrl+, in the menu, shows every setting and hotkey in one window. Changes are saved at
once.

![The settings window](docs/images/settings.png)

It changes `~/.config/seized-desktop/config.toml`, which you can also edit yourself; your comments stay. Every setting
is optional; these are the defaults:

```toml
[screenshot]
# directory = "/home/you/Pictures/Screenshots"
copy = true
save = true
edit = true    # open the editor after selecting a region

[text]
languages = []    # such as ["eng", "nld"]; empty reads every installed language

[recording]
# directory = "/home/you/Videos/Recordings"
countdown = 0    # seconds before a recording starts

[recording.sound]
computer = true
microphone = false

[sync]
# directory = "/home/you/Sync/Seized Desktop"
```

## Your desktop

![The bar with open windows and widgets on a COSMIC desktop](docs/images/shell.png)

`seized-desktop shell on` puts Seized Desktop in the place of COSMIC's panel, dock and launcher, now and at each login.
`seized-desktop shell off` brings COSMIC's back, as you had them. If our bar stops twice in a row, they come back by
themselves.

- **The bar** has your workspaces, pinned programs, open windows, tray icons, timers, sound, network, battery, clock and
  notifications. Right-click a window to close, move or pin it. Click the sound or the network for the volume, Wi-Fi, the
  brightness and the power buttons.
- **The home** is the menu, already open behind everything. Ctrl+E arranges it: pin up to four tools, which come first, move tools
  and sections, and hide what you do not use. Search still finds what is hidden, and your open windows too. The Super key
  opens it while our bar is on. "Super opens the home" on the page below gives that key back to COSMIC's launcher.
- **Notifications** show in the corner and wait in the list behind the bell. Quiet shows only urgent ones.

### Arranging it

![The page to arrange your desktop, with a preview](docs/images/desktop.png)

`seized-desktop desktop` opens the page for the look, the bar, the widgets and whole setups. Everything you change works at
once, and Ctrl+Z takes it back. The wallpaper, the theme, the accent, tiling and the lock screen are settings of COSMIC
itself. Seized Desktop keeps what you had, and "Put back" on the last tab brings all of it back.

A setup is the whole arrangement under a name, such as "Work". `seized-desktop setup use Work` switches to it, so a hotkey or
your own script can do it too. Everything is in `~/.config/seized-desktop/shell.toml`.

### On more than one computer

Pick a folder under Sync in the settings, and notes, snippets, your own tools and setups go to every computer with the same
folder. Use one that Syncthing, Nextcloud or something like it keeps the same. There is no account. If you change a note in
two places at once, you keep both. The files in that folder are not encrypted.

### Lock screen

![The lock screen](docs/images/lock.png)

`seized-desktop lock` locks the screen. Turn on "Our lock screen" on the page for your desktop, and the Lock button and
COSMIC's shortcut (Super+Esc) use it too. It takes the password of your account. After sleep, and when COSMIC locks by itself
because you were away, you still see COSMIC's own lock screen.

### On the login screen

This adds "Seized Desktop" to the list of desktops on the login screen, so the bar is there from the first moment:

```bash
~/.local/bin/seized-desktop session --entry | sudo tee /usr/share/wayland-sessions/seized-desktop.desktop
```

COSMIC stays in the list as it was. To undo it, remove that file.

## Your own tools

Any command can become a tool: put a small file in `~/.config/seized-desktop/tools/`, and it shows in the menu when you search
for it. `seized-desktop tool <name>` starts it, so a hotkey can too. `seized-desktop tool --example` writes one to start from:

```toml
name = "Shout"
summary = "Makes the copied text upper case"
command = "tr '[:lower:]' '[:upper:]'"
input = "clipboard"   # nothing, clipboard, region or screen (a PNG on standard input)
output = "clipboard"  # notice, clipboard or nothing; a PNG on standard output becomes a copied picture
keywords = ["upper", "case"]
```

More in [docs/adding-a-tool.md](docs/adding-a-tool.md).

## Install

Download the `.run` file from [Releases](https://github.com/SeizedSoftware/seized-desktop/releases), then start it in a
terminal:

```bash
sh seized-desktop-*-linux-x86_64.run
```

It puts everything in your own folders, so it needs no password. It offers the packages that recording and copying text
need, and on COSMIC it asks whether our bar takes the place of COSMIC's. On a desktop where Seized Desktop cannot work, it
says so and how to get COSMIC. A newer file installs over an older one. The same file works for everybody, so you can send it
to somebody else.

`~/.local/bin/seized-desktop uninstall` takes it off again and gives COSMIC back what was changed. Your notes and settings
stay.

The `.tar.gz` has the same program to unpack yourself; `./seized-desktop install` in that folder does the rest. A build of
your own installs in the same way.

## Build

Needs [Rust](https://rustup.rs) and two system packages:

```bash
sudo apt install libxkbcommon-dev libpam0g-dev
cargo build --release --locked
```

The checks that CI runs:

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

How the code is organised: [docs/architecture.md](docs/architecture.md). How to add a tool:
[docs/adding-a-tool.md](docs/adding-a-tool.md). How to publish a version: [docs/releasing.md](docs/releasing.md). How to
help: [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Seized Desktop is free software under the GNU Affero General Public License, version 3 or (at your option) any later
version: see [LICENSE](LICENSE). The bundled icons are from Lucide, under the
[ISC licence](assets/icons/LICENSE), the IBM Plex fonts are under the
[SIL Open Font License 1.1](assets/fonts/OFL.txt), and the emoji names are from emojibase-data under the
[MIT License](assets/emoji/LICENSE-emojibase). Each release archive has the licences of the libraries it contains in
`THIRD-PARTY.txt`.

The names Seized Desktop and Seized Software are not covered by the licence. A fork that changes Seized Desktop should
use a different name, so nobody mistakes it for this one.
