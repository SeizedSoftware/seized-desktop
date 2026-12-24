# ADR 0008: Record with GStreamer, and GIF in Rust

**Status:** proposed

## Context

Recording needs an H.264 encoder that keeps up with the screen. On the first test machine ffmpeg was missing, while
GStreamer, which Pop!_OS uses for video playback, was there. Building an encoder into the binary needs a C compiler
setup and brings patent questions along.

## Decision

A new crate, `desktop-record`, runs `gst-launch-1.0` as a separate process and writes raw frames to it. It encodes with
`openh264enc`, in software: the NVIDIA encoder did not start on the test machine, and 150 frames of 2560x1600 took
2.5 seconds without it. GIF is written in Rust, with only the part of the picture that changed.

The compositor sends a frame only when something changes. The recorder repeats the last one on a steady clock, 30 times
a second for MP4 and 12.5 for GIF, so a recording lasts as long as it took.

One command starts and stops, so one hotkey does both: a second `seized-desktop record` finds the first through a socket
in `XDG_RUNTIME_DIR`. There is no background service.

## Consequences

- MP4 needs the packages `gstreamer1.0-tools` and `gstreamer1.0-plugins-bad`. Without them only GIF is offered.
- If Seized Desktop is killed, GStreamer still completes the file.
- The frame around the region and the Stop button are drawn outside the region, so they are never recorded. A region
  that leaves no room for the button can only be stopped with the command or its hotkey.
- `openh264enc` prints `cmInitParaError` when it ends. The file is complete and plays; Seized Desktop hides the message.
- A pause moves the clocks of picture and sound along. The screen is still followed meanwhile, so the recording goes on
  with what is there after the pause, and never with a picture from during it. A countdown is a recording that starts
  paused.
- Clicks are not shown. Wayland tells no program about clicks in another one, and reading the mouse itself needs access
  to every input device, the keyboard included. Seized Desktop does not ask for that.
