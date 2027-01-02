# Contributing

Thank you for helping. Seized Desktop is a toolbox that anyone may copy, change and share under the
[AGPL-3.0-or-later](LICENSE), so every change you send is under that licence too.

## Before you start

- For a bug, open an issue with what you did, what happened, your desktop (COSMIC, Sway, Hyprland…) and the output of
  `seized-desktop --version`.
- For a new tool or a large change, open an issue first, so we can agree on the shape before you write it.
- A small tool that runs a command does not need Rust at all: see [your own tools](README.md#your-own-tools).

## Building

```bash
sudo apt install libxkbcommon-dev libpam0g-dev
cargo build --release --locked
```

The toolchain version comes from `rust-toolchain.toml`. How the code is organised is in
[docs/architecture.md](docs/architecture.md), and why it is that way in [docs/adr](docs/adr). Adding a tool is described
step by step in [docs/adding-a-tool.md](docs/adding-a-tool.md).

## The rules CI checks

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

- No `unsafe` code; it is denied in every crate.
- No `unwrap` or `expect` outside tests. Libraries return typed errors (`thiserror`); the binary turns them into messages.
- Each window keeps its logic in `state.rs` (inputs in, effects out), tested without a screen, and its drawing in
  `view.rs`.
- New dependencies need a reason in the pull request, and a licence that `about.toml` accepts.

## Pull requests

Keep one change per pull request, say what you tested on a real desktop, and add a screenshot for anything visible. Use
made-up content in screenshots, never your own screen.

## Writing

Texts in the program and in the documentation are short, plain sentences. Name things by what they do for the person
using them.
