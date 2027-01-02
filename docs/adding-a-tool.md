# Adding a tool

There are two ways: a small file for your own use, or Rust code for a tool that everyone gets.

## Your own tool, without Rust

Put a TOML file in `~/.config/seized-desktop/tools/`. Its name does not matter; the `name` inside does.

```toml
name = "Shout"
summary = "Makes the copied text upper case"
command = "tr '[:lower:]' '[:upper:]'"
input = "clipboard"
output = "clipboard"
keywords = ["upper", "case"]
```

| Field | What it does |
| --- | --- |
| `name` | Shown in the menu. `seized-desktop tool shout` starts it: lower case, with dashes for spaces. |
| `summary` | One line under the name. |
| `command` | Run with `sh -c`, in your home folder. Pipes and quotes work. |
| `input` | What the command gets on standard input: `nothing` (the default), `clipboard` (the copied text), `region` (you drag a box; it gets a PNG) or `screen` (every monitor as a PNG). |
| `output` | Where standard output goes: `notice` (the default; its first lines on screen), `clipboard` (a PNG becomes a copied picture, anything else copied text) or `nothing`. |
| `keywords` | More words the menu search finds it by. |

When the command fails, Seized Desktop shows what it wrote to standard error. A misspelt field is refused, with the file named,
when you run `seized-desktop tool`.

Some ideas:

```toml
# Copy a region as a picture with a white border
name = "Framed"
command = "convert png:- -bordercolor white -border 24 png:-"
input = "region"
output = "clipboard"
```

```toml
# What's my IP?
name = "My IP"
command = "curl -s https://ifconfig.me"
```

To give it a hotkey, bind `seized-desktop tool <name>` in your desktop's keyboard settings.

## A tool in Seized Desktop itself

A tool everyone gets is Rust code in this repository. In order:

1. **Name it.** Add a `ToolId` with its icon in `crates/desktop-ui/src/icons.rs`, and an entry in `ALL` in `crates/desktop-core/src/tools.rs`: the section (`Module`), the
   name, a hint of a few words, a summary of one sentence, the command (`seized-desktop <word>`), search keywords and `Status::Ready`.
2. **Give it a command.** Add a variant to `Command` in `crates/seized-desktop/src/cli.rs` and a file in
   `crates/seized-desktop/src/commands/` with a `run` function. Wire it in `commands/mod.rs`, and in `commands/menu.rs` so the
   menu starts it. If it opens a window, add it to the commands that take the overlay lock in `commands/mod.rs`.
3. **Draw its window**, if it has one, in `crates/desktop-ui/src/<tool>/`: `state.rs` with an `Input` and `Effect` and
   tests, `view.rs` with the drawing, and `mod.rs` with `open`. Copy the shape of a small one, such as `timer`. Use
   `widgets::panel::framed` so it fills the screen and opens like the others, and the colours and sizes in `theme`.
4. **Let it have a hotkey.** Add it to `HotkeyTarget` in `cli.rs` and to the test in
   `crates/desktop-core/src/hotkey.rs`.
5. **Draw its cover**: an SVG in `assets/covers/`, named like the command, and a line for it in `drawing` in
   `crates/desktop-ui/src/covers.rs`. Draw the object only, on nothing: the program adds the background in the color of the
   section, and the name. Use shapes, no text, as the computer may not have the font.
6. **Explain it** in the README, and add an ADR in `docs/adr/` when it decides something others should know.

Work that belongs to a system service (capture, recording, the clipboard) goes in its own crate; see
[architecture.md](architecture.md). Then run the checks in the README and open a pull request.
