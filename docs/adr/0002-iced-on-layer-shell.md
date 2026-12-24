# ADR 0002: iced on layer-shell for the interface

**Status:** proposed

## Context

The menu and the region selector must cover the whole screen, above panels, with transparency and the keyboard. On
Wayland that takes `wlr-layer-shell`, which COSMIC offers. The candidates were libcosmic, plain iced, GTK 4 and egui.

## Decision

iced 0.14 with `iced_layershell`, drawn by the GPU through wgpu.

- It is Rust throughout, and COSMIC's own toolkit is built on iced.
- State, update and view are separate, so the menu's behaviour is tested without a screen.
- libcosmic is not on crates.io and follows COSMIC's look; Seized Desktop has its own.

iced's software renderer was tried first. It used most of a CPU core for the moving drawings and lost the overlay's
transparency, so it stays only as iced's fallback.

## Consequences

- The menu uses about 330 MB of memory while open, mostly graphics driver, and takes about 0.3 s to appear. It is not
  resident: it exits when closed.
- `iced_layershell` 0.19.1 does not compile with the newest `winit-core` beta. `Cargo.lock` holds `winit-core` and
  `winit-common` at 0.31.0-beta.2. Build with `--locked`, and check this after a `cargo update`.
- Building needs `libxkbcommon-dev`.
